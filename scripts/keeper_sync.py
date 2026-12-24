#!/usr/bin/env python3
"""Rebuild keeper input files from AlertRegistry events.

Pages `getEvents` from Soroban RPC, starting after the last ledger recorded in
STATE_DIR/state.json, and applies the alert lifecycle events to three sets:

    alert IDs  alert.register adds, alert.remove and alert.pruned drop
    owners     alert.register, alert.transfer add the owner
    targets    alert.register, alert.retarget add the target contract

Outputs, all written into STATE_DIR (the keeper.sh input-file formats):

    state.json      last processed ledger and the sets above
    alert-ids.txt   input to `keeper.sh alerts --ids-file`
    owners.txt      input to `keeper.sh prune --owners-file`
    targets.txt     input to `keeper.sh prune-contracts --targets-file`

Gated deployments (a WatcherRegistry is configured) emit `alert.register` with
only the schema version and ID. Their owner and target are unknown from events,
so those alerts add an ID but no owner or target. The count is reported.

Stdlib only. Called by `keeper.sh sync`; see docs/keeper-guide.md.
"""

import argparse
import base64
import json
import os
import struct
import sys
import urllib.request

# ScVal discriminants (stellar-xdr Stellar-contract.x).
SCV_BOOL = 0
SCV_VOID = 1
SCV_U32 = 3
SCV_U64 = 5
SCV_BYTES = 13
SCV_STRING = 14
SCV_SYMBOL = 15
SCV_VEC = 16
SCV_ADDRESS = 18

# Gated (redacted) alert.register data is (version, id): two fields. The full
# payload has seven. See docs/events.md.
REDACTED_REGISTER_LEN = 2

# getEvents accepts at most 5 filters per request, one per action below.
ACTIONS = ("register", "remove", "pruned", "transfer", "retarget")
PAGE_LIMIT = 200
RPC_TIMEOUT_SECS = 60


class Reader:
    """Sequential reader for XDR-encoded bytes."""

    def __init__(self, data: bytes):
        self.data = data
        self.pos = 0

    def take(self, n: int) -> bytes:
        chunk = self.data[self.pos:self.pos + n]
        if len(chunk) != n:
            raise ValueError("truncated XDR value")
        self.pos += n
        return chunk

    def u32(self) -> int:
        return struct.unpack(">I", self.take(4))[0]

    def u64(self) -> int:
        return struct.unpack(">Q", self.take(8))[0]

    def opaque(self) -> bytes:
        n = self.u32()
        raw = self.take(n)
        self.take((4 - n % 4) % 4)  # XDR pads variable-length data to 4 bytes
        return raw


def crc16_xmodem(data: bytes) -> bytes:
    crc = 0
    for byte in data:
        crc ^= byte << 8
        for _ in range(8):
            crc = ((crc << 1) ^ 0x1021) if crc & 0x8000 else (crc << 1)
            crc &= 0xFFFF
    return struct.pack("<H", crc)


def strkey(version: int, payload: bytes) -> str:
    """Encode a 32-byte payload as a G... (account) or C... (contract) address."""
    body = bytes([version]) + payload
    return base64.b32encode(body + crc16_xmodem(body)).decode().rstrip("=")


def read_address(r: Reader) -> str:
    kind = r.u32()
    if kind == 0:  # SC_ADDRESS_TYPE_ACCOUNT, PublicKey arm PUBLIC_KEY_TYPE_ED25519
        if r.u32() != 0:
            raise ValueError("unsupported public key type")
        return strkey(6 << 3, r.take(32))
    if kind == 1:  # SC_ADDRESS_TYPE_CONTRACT
        return strkey(2 << 3, r.take(32))
    raise ValueError(f"unsupported address type {kind}")


def read_scval(r: Reader):
    kind = r.u32()
    if kind == SCV_BOOL:
        return bool(r.u32())
    if kind == SCV_VOID:
        return None
    if kind == SCV_U32:
        return r.u32()
    if kind == SCV_U64:
        return r.u64()
    if kind in (SCV_BYTES, SCV_STRING, SCV_SYMBOL):
        return r.opaque()
    if kind == SCV_VEC:
        if r.u32() == 0:  # optional<ScVal[]> absent
            return []
        return [read_scval(r) for _ in range(r.u32())]
    if kind == SCV_ADDRESS:
        return read_address(r)
    raise ValueError(f"unsupported ScVal type {kind}")


def decode_b64_scval(encoded: str):
    reader = Reader(base64.b64decode(encoded))
    value = read_scval(reader)
    if reader.pos != len(reader.data):
        raise ValueError("trailing bytes after ScVal")
    return value


def encode_symbol(name: str) -> str:
    """Base64 XDR of a Symbol ScVal, the form getEvents topic filters take."""
    raw = name.encode()
    pad = b"\0" * ((4 - len(raw) % 4) % 4)
    xdr = struct.pack(">II", SCV_SYMBOL, len(raw)) + raw + pad
    return base64.b64encode(xdr).decode()


def rpc(url: str, method: str, params: dict) -> dict:
    body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params})
    req = urllib.request.Request(
        url, data=body.encode(), headers={"Content-Type": "application/json"}
    )
    with urllib.request.urlopen(req, timeout=RPC_TIMEOUT_SECS) as resp:
        reply = json.load(resp)
    if "error" in reply:
        raise RuntimeError(f"{method} failed: {reply['error']}")
    return reply["result"]


def fetch_events(rpc_url: str, contract_id: str, start_ledger: int):
    """Return (events, latest_ledger) for all alert lifecycle events from start_ledger."""
    filters = [
        {
            "type": "contract",
            "contractIds": [contract_id],
            "topics": [[encode_symbol("alert")], [encode_symbol(a)]],
        }
        for a in ACTIONS
    ]
    events = []
    cursor = None
    while True:
        pagination = {"limit": PAGE_LIMIT}
        params = {"filters": filters, "pagination": pagination}
        if cursor is None:
            params["startLedger"] = start_ledger
        else:
            pagination["cursor"] = cursor
        result = rpc(rpc_url, "getEvents", params)
        page = result.get("events", [])
        if not page:
            return events, result["latestLedger"]
        events.extend(page)
        cursor = page[-1]["id"]


def load_state(path: str) -> dict:
    if not os.path.exists(path):
        return {"last_ledger": None, "alert_ids": [], "owners": [], "targets": [],
                "redacted_registers": 0}
    with open(path) as f:
        return json.load(f)


def apply_event(state: dict, ids: set, owners: set, targets: set, event: dict) -> None:
    """Update the sets for one event. Payload layouts follow docs/events.md."""
    action = decode_b64_scval(event["topic"][1]).decode()
    data = decode_b64_scval(event["value"])

    if action == "register":
        ids.add(data[1])
        # Both register shapes carry schema version 3, so the length tells them apart.
        if len(data) == REDACTED_REGISTER_LEN:
            state["redacted_registers"] += 1
        else:
            owners.add(data[2])
            targets.add(data[3])
    elif action == "remove":
        ids.discard(data[0])
    elif action == "pruned":
        for alert_id in data[2]:
            ids.discard(alert_id)
    elif action == "transfer":
        owners.add(data[3])
    elif action == "retarget":
        targets.add(data[2])


def write_list(path: str, header: str, values) -> None:
    tmp = path + ".tmp"
    with open(tmp, "w") as f:
        f.write(f"# {header}\n")
        for value in values:
            f.write(f"{value}\n")
    os.replace(tmp, path)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--rpc-url", required=True)
    parser.add_argument("--contract-id", required=True)
    parser.add_argument("--state-dir", required=True)
    parser.add_argument("--start-ledger", type=int,
                        help="override the resume point (default: after the saved ledger)")
    args = parser.parse_args()

    os.makedirs(args.state_dir, exist_ok=True)
    state_path = os.path.join(args.state_dir, "state.json")
    state = load_state(state_path)

    health = rpc(args.rpc_url, "getHealth", {})
    if args.start_ledger is not None:
        start = args.start_ledger
    elif state["last_ledger"] is not None:
        start = state["last_ledger"] + 1
    else:
        start = health["oldestLedger"]

    ids = set(state["alert_ids"])
    owners = set(state["owners"])
    targets = set(state["targets"])

    if start > health["latestLedger"]:
        latest = health["latestLedger"]
        events = []
    else:
        events, latest = fetch_events(args.rpc_url, args.contract_id, start)

    for event in events:
        apply_event(state, ids, owners, targets, event)

    state.update({
        "last_ledger": latest,
        "alert_ids": sorted(ids),
        "owners": sorted(owners),
        "targets": sorted(targets),
    })

    write_list(os.path.join(args.state_dir, "alert-ids.txt"),
               "Live alert IDs from keeper_sync.py. Regenerated; do not edit.",
               sorted(ids))
    write_list(os.path.join(args.state_dir, "owners.txt"),
               "Alert owners from keeper_sync.py. Regenerated; do not edit.",
               sorted(owners))
    write_list(os.path.join(args.state_dir, "targets.txt"),
               "Alert target contracts from keeper_sync.py. Regenerated; do not edit.",
               sorted(targets))

    tmp = state_path + ".tmp"
    with open(tmp, "w") as f:
        json.dump(state, f, indent=2)
        f.write("\n")
    os.replace(tmp, state_path)

    print(f"==> scanned ledgers {start}..{latest}: {len(events)} event(s)")
    print(f"==> {len(ids)} alert ID(s), {len(owners)} owner(s), {len(targets)} target(s)")
    if state["redacted_registers"]:
        print(f"WARNING: {state['redacted_registers']} alert(s) were registered on a gated "
              "deployment, so their owner and target are not in events. owners.txt and "
              "targets.txt are incomplete. See docs/keeper-guide.md.", file=sys.stderr)


if __name__ == "__main__":
    main()
