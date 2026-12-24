#!/usr/bin/env python3
"""Check that testnet deployment contract instances and their WASM code are live in RPC state."""

import argparse
import base64
import binascii
import json
import os
import re
import struct
import sys
from pathlib import Path
from urllib.error import HTTPError, URLError
from urllib.request import Request, urlopen


DEFAULT_DEPLOYMENTS = Path(__file__).resolve().parent.parent / "DEPLOYMENTS.md"
CONTRACT_ID_RE = re.compile(r"^C[A-Z2-7]{55}$")
# Warn (without failing) when an entry has less than ~7 days of TTL left at 5 s/ledger.
LOW_TTL_WARNING_LEDGERS = 120_960


class LivenessError(Exception):
    """An RPC response or deployment entry could not be verified."""


def decode_contract_id(contract_id: str) -> bytes:
    if not CONTRACT_ID_RE.fullmatch(contract_id):
        raise LivenessError(f"Invalid Stellar contract ID: {contract_id}")

    try:
        decoded = base64.b32decode(contract_id)
    except binascii.Error as error:
        raise LivenessError(f"Invalid Stellar contract ID: {contract_id}") from error

    if (
        len(decoded) != 35
        or decoded[0] != 16
        or int.from_bytes(decoded[-2:], "little") != binascii.crc_hqx(decoded[:-2], 0)
    ):
        raise LivenessError(f"Invalid Stellar contract ID checksum: {contract_id}")
    return decoded[1:33]


def contract_instance_ledger_key(contract_id: str) -> str:
    contract_hash = decode_contract_id(contract_id)
    # LedgerKey.contractData(ScAddress.contract, SCV_LEDGER_KEY_CONTRACT_INSTANCE,
    # ContractDataDurability.persistent), encoded using XDR's big-endian integers.
    xdr = (
        struct.pack(">I", 6)
        + struct.pack(">I", 1)
        + contract_hash
        + struct.pack(">I", 20)
        + struct.pack(">I", 1)
    )
    return base64.b64encode(xdr).decode("ascii")


def contract_wasm_hash(entry_xdr: str) -> bytes:
    if not isinstance(entry_xdr, str):
        raise LivenessError("Contract instance entry has no XDR payload")
    try:
        data = base64.b64decode(entry_xdr, validate=True)
    except (binascii.Error, ValueError) as error:
        raise LivenessError("Invalid contract instance entry XDR") from error

    cursor = 0

    def read(size: int) -> bytes:
        nonlocal cursor
        if cursor + size > len(data):
            raise LivenessError("Truncated contract instance entry XDR")
        chunk = data[cursor : cursor + size]
        cursor += size
        return chunk

    def read_uint32() -> int:
        return int.from_bytes(read(4), "big")

    # LedgerEntryData(CONTRACT_DATA) -> ContractDataEntry for the persistent instance key
    # -> SCV_CONTRACT_INSTANCE -> ContractExecutable(WASM) -> Hash. Integers are big-endian.
    if (read_uint32(), read_uint32(), read_uint32()) != (6, 0, 1):
        raise LivenessError("Unexpected contract instance entry layout")
    read(32)  # contract address hash
    if (read_uint32(), read_uint32(), read_uint32(), read_uint32()) != (20, 1, 19, 0):
        raise LivenessError("Unexpected contract instance entry layout")
    return read(32)


def contract_code_ledger_key(wasm_hash: bytes) -> str:
    if len(wasm_hash) != 32:
        raise LivenessError("Contract WASM hash must be 32 bytes")
    # LedgerKey.contractCode(LedgerKeyContractCode { hash }), XDR big-endian.
    xdr = struct.pack(">I", 7) + wasm_hash
    return base64.b64encode(xdr).decode("ascii")


def load_testnet_contracts(path: Path) -> list[tuple[str, str]]:
    content = path.read_text(encoding="utf-8")
    section = re.search(
        r"^## Stellar Testnet\s*$([\s\S]*?)(?=^## |\Z)", content, re.MULTILINE
    )
    if section is None:
        raise LivenessError("No Stellar Testnet section found in deployments file")

    expected_names = {"Alert Registry", "Watcher Registry"}
    contracts = []
    for line in section.group(1).splitlines():
        row = re.match(r"^\|\s*([^|]+?)\s*\|\s*`([^`]+)`\s*\|", line)
        if row is None:
            continue
        name, contract_id = row.groups()
        name = name.strip()
        if name not in expected_names:
            continue
        if any(existing_name == name for existing_name, _ in contracts):
            raise LivenessError(f"Duplicate {name} row in testnet deployments")
        if "XXXX" in contract_id:
            continue
        decode_contract_id(contract_id)
        contracts.append((name, contract_id))
    missing_names = expected_names - {name for name, _ in contracts}
    if missing_names:
        raise LivenessError(
            "Missing valid testnet contract address(es): "
            + ", ".join(sorted(missing_names))
        )
    return contracts


def rpc_call(rpc_url: str, method: str, params: dict | None = None) -> dict:
    payload = {"jsonrpc": "2.0", "id": 1, "method": method}
    if params is not None:
        payload["params"] = params
    request = Request(
        rpc_url,
        data=json.dumps(payload).encode("utf-8"),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urlopen(request, timeout=30) as response:
        data = json.loads(response.read().decode("utf-8"))
    if not isinstance(data, dict):
        raise LivenessError(f"{method} returned an invalid JSON-RPC response")
    if "error" in data:
        error = data["error"]
        message = (
            error.get("message", str(error))
            if isinstance(error, dict)
            else str(error)
        )
        raise LivenessError(f"{method} RPC error: {message}")
    result = data.get("result")
    if not isinstance(result, dict):
        raise LivenessError(f"{method} returned no result")
    return result


def inactive_reason(
    entry: dict | None, current_ledger: int, label: str = "instance"
) -> str | None:
    if entry is None:
        return f"{label} entry is missing or archived"
    live_until = entry.get("liveUntilLedgerSeq")
    if live_until == 0:
        return f"{label} entry is no longer live"
    if isinstance(live_until, int) and live_until < current_ledger:
        return f"{label} entry expired at ledger {live_until}"
    return None


def low_ttl_reason(entry: dict, current_ledger: int) -> str | None:
    live_until = entry.get("liveUntilLedgerSeq")
    if not isinstance(live_until, int):
        return None
    remaining = live_until - current_ledger
    if remaining > LOW_TTL_WARNING_LEDGERS:
        return None
    return (
        f"remaining TTL is {remaining} ledgers (~{remaining * 5 / 86400:.1f} days), "
        f"at or below the {LOW_TTL_WARNING_LEDGERS}-ledger warning threshold"
    )


def get_ledger_entries(rpc_url: str, keys: list[str]) -> tuple[dict, int]:
    result = rpc_call(rpc_url, "getLedgerEntries", {"keys": keys})
    entries = result.get("entries")
    current_ledger = result.get("latestLedger")
    if not isinstance(entries, list) or not isinstance(current_ledger, int):
        raise LivenessError("getLedgerEntries returned an invalid result")
    entries_by_key = {
        entry.get("key"): entry for entry in entries if isinstance(entry, dict)
    }
    return entries_by_key, current_ledger


def report_entry(
    label: str,
    name: str,
    contract_id: str,
    entry: dict | None,
    current_ledger: int,
    failures: list,
    warnings: list,
) -> bool:
    reason = inactive_reason(entry, current_ledger, label)
    if reason is not None:
        print(f"    [STALE] {name} {label} ({contract_id}): {reason}")
        failures.append((name, contract_id, reason))
        return False
    low_ttl = low_ttl_reason(entry, current_ledger)
    if low_ttl is not None:
        print(f"    [WARN] {name} {label} ({contract_id}): {low_ttl}")
        warnings.append((name, contract_id, low_ttl))
    else:
        print(f"    [LIVE] {name} {label} ({contract_id})")
    return True


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "deployments_file", nargs="?", type=Path, default=DEFAULT_DEPLOYMENTS
    )
    args = parser.parse_args(argv)
    rpc_url = os.environ.get("RPC_URL", "https://soroban-testnet.stellar.org")

    print("=======================================================")
    print("TxWatch Testnet Deployment Liveness Check")
    print("=======================================================")
    print(f"RPC URL:          {rpc_url}")
    print(f"Deployments File: {args.deployments_file}")
    print()

    try:
        if not args.deployments_file.is_file():
            raise LivenessError(f"Deployments file not found: {args.deployments_file}")
        contracts = load_testnet_contracts(args.deployments_file)
        if not contracts:
            raise LivenessError(
                f"No valid testnet contract addresses found in {args.deployments_file}"
            )

        print("--> Checking Soroban Testnet RPC health...")
        health = rpc_call(rpc_url, "getHealth")
        if health.get("status") != "healthy":
            raise LivenessError(f"Soroban RPC is not healthy: {health.get('status')}")
        latest_ledger = health.get("latestLedger")
        if not isinstance(latest_ledger, int) or latest_ledger <= 0:
            raise LivenessError("Soroban RPC health response has no valid latest ledger")
        print(f"    RPC is healthy. Latest ledger: {latest_ledger}")

        keys = [
            contract_instance_ledger_key(contract_id)
            for _, contract_id in contracts
        ]
        print(f"--> Verifying {len(contracts)} contract instance(s)...")
        instance_entries, current_ledger = get_ledger_entries(rpc_url, keys)

        failures = []
        warnings = []
        code_targets = []
        for (name, contract_id), key in zip(contracts, keys):
            entry = instance_entries.get(key)
            if not report_entry(
                "instance", name, contract_id, entry, current_ledger, failures, warnings
            ):
                continue
            # An archived WASM entry makes the contract unusable even if its instance is live.
            wasm_hash = contract_wasm_hash(entry.get("xdr"))
            code_targets.append((name, contract_id, contract_code_ledger_key(wasm_hash)))

        if code_targets:
            print(f"--> Verifying {len(code_targets)} contract code entry(ies)...")
            code_entries, _ = get_ledger_entries(
                rpc_url, [code_key for _, _, code_key in code_targets]
            )
            for name, contract_id, code_key in code_targets:
                report_entry(
                    "code",
                    name,
                    contract_id,
                    code_entries.get(code_key),
                    current_ledger,
                    failures,
                    warnings,
                )

        if failures:
            print()
            print("LIVENESS CHECK FAILED: stale or missing contract instance or code entry(ies):")
            for name, contract_id, reason in failures:
                print(f"  - {name}: {contract_id} ({reason})")
            print("Redeploy the contracts and update DEPLOYMENTS.md.")
            return 1

        print()
        if warnings:
            print(f"LOW TTL WARNING: {len(warnings)} entry(ies) need a keeper bump soon:")
            for name, contract_id, reason in warnings:
                print(f"  - {name}: {contract_id} ({reason})")
            print()
        print("ALL TESTNET CONTRACT INSTANCES AND CODE ARE LIVE")
        return 0
    except (
        LivenessError,
        HTTPError,
        URLError,
        TimeoutError,
        OSError,
        json.JSONDecodeError,
    ) as error:
        print(f"Error: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
