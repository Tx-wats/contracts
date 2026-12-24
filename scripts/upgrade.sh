#!/usr/bin/env bash
# scripts/upgrade.sh — Upgrade a deployed Stellar contract to a new WASM binary
# Usage: ./scripts/upgrade.sh --contract alert-registry|watcher-registry --contract-id <ID> [--network testnet|mainnet] [--yes]
# Usage:
#   Direct / Immediate upgrade (if timelock is disabled or alert-registry):
#     ./scripts/upgrade.sh --contract alert-registry|watcher-registry --contract-id <ID> [--network testnet|mainnet]
#   Timelocked upgrade - Step 1 (Propose):
#     ./scripts/upgrade.sh --contract watcher-registry --contract-id <ID> --propose [--network testnet|mainnet]
#   Timelocked upgrade - Step 2 (Execute after delay):
#     ./scripts/upgrade.sh --contract watcher-registry --contract-id <ID> --execute [--network testnet|mainnet]
set -euo pipefail

# shellcheck source=scripts/lib/common.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/common.sh"

PROPOSE=false
EXECUTE=false
NEW_WASM_HASH="${NEW_WASM_HASH:-}"

# Parse custom args before or along with common args
ARGS=()
while [[ $# -gt 0 ]]; do
  case "$1" in
    --propose)
      PROPOSE=true
      shift
      ;;
    --execute)
      EXECUTE=true
      shift
      ;;
    --wasm-hash)
      NEW_WASM_HASH="${2:?--wasm-hash needs a value}"
      shift 2
      ;;
    *)
      ARGS+=("$1")
      shift
      ;;
  esac
done

parse_args "${ARGS[@]}"
require_contract_args
WASM="$(wasm_path "$CONTRACT")"
resolve_network

# Refuse to act on a contract whose on-chain Name metadata differs from the
# target crate's. Without this, a swapped --contract-id could receive another
# contract's WASM (e.g. AlertRegistry code installed over WatcherRegistry).
EXPECTED_NAME=$(sed -n 's/^contractmeta!(key = "Name", val = "\([^"]*\)");/\1/p' "contracts/$CONTRACT/src/lib.rs")
if [[ -z "$EXPECTED_NAME" ]]; then
  echo "Error: could not read the Name contractmeta from contracts/$CONTRACT/src/lib.rs" >&2
  exit 1
fi
DEPLOYED_NAME=$(stellar contract info meta \
  --id "$CONTRACT_ID" \
  --network "$NETWORK" \
  --rpc-url "$RPC_URL" \
  --network-passphrase "$NETWORK_PASSPHRASE" \
  | grep -E '^"?Name"?' | head -n 1 | sed -E 's/^"?Name"?:?[[:space:]]*//; s/[",[:space:]]//g' || true)
if [[ "$DEPLOYED_NAME" != "$EXPECTED_NAME" ]]; then
  echo "Error: contract $CONTRACT_ID reports Name '${DEPLOYED_NAME:-<none>}', but --contract $CONTRACT expects '$EXPECTED_NAME'. Refusing to continue." >&2
  exit 1
fi

IDENTITY="${STELLAR_IDENTITY:-deployer}"
ADMIN="${ADMIN_ADDRESS:-$(stellar keys address "$IDENTITY")}"

echo "==> Network: $NETWORK"
echo "==> Upgrading contract: $CONTRACT ($CONTRACT_ID)"
echo "==> Identity: $IDENTITY ($ADMIN)"

# Run a contract function and strip quotes/whitespace from the result.
contract_invoke() {
  stellar contract invoke \
    --id "$CONTRACT_ID" \
    --source "$IDENTITY" \
    --network "$NETWORK" \
    --rpc-url "$RPC_URL" \
    --network-passphrase "$NETWORK_PASSPHRASE" \
    -- "$@" | tr -d '"[:space:]'
}

# Migrate the stored schema from $1 up to the CURRENT_SCHEMA_VERSION in the
# source the contract was built from. No-op when the versions match.
migrate_schema() {
  local old_schema="$1" count_fn new_schema count cursor
  case "$CONTRACT" in
    alert-registry) count_fn=get_alert_count ;;
    watcher-registry) count_fn=get_watcher_count ;;
  esac
  # The new code's target version, read from the source it was built from.
  new_schema=$(sed -n 's/^pub const CURRENT_SCHEMA_VERSION: u32 = \([0-9]*\);/\1/p' "contracts/$CONTRACT/src/lib.rs")
  echo "==> Schema version: on-chain $old_schema, new code $new_schema"
  if [[ "$old_schema" -lt "$new_schema" ]]; then
    count=$(contract_invoke "$count_fn")
    cursor=0
    while [[ "$(contract_invoke get_schema_version)" -lt "$new_schema" ]]; do
      cursor=$(contract_invoke migrate --caller "$ADMIN" --from "$old_schema" --to "$new_schema" --cursor "$cursor")
      echo "==> migrate: cursor $cursor / $count"
    done
    echo "==> Migration complete: schema version $new_schema"
  fi
}

# Build only the target crate with -p and --locked via common build_contract helper
WASM="$(wasm_path "$CONTRACT")"
build_contract "$CONTRACT"

echo "==> Fetching current deployed WASM hash..."
CURRENT_WASM_HASH=$(deployed_wasm_hash "$CONTRACT_ID")

if [ "$EXECUTE" = true ]; then
  if [ "$CONTRACT" != "watcher-registry" ]; then
    echo "Error: --execute is only applicable to watcher-registry (which supports timelocked actions)" >&2
    exit 1
  fi
  # Execute only calls execute_admin_action: no build or upload, and the hash
  # that runs is the one that was proposed, not whatever --wasm-hash says.
  echo "==> Fetching pending timelocked action..."
  PENDING_ACTION=$(stellar contract invoke \
    --id "$CONTRACT_ID" \
    --source "$IDENTITY" \
    --network "$NETWORK" \
    --rpc-url "$RPC_URL" \
    --network-passphrase "$NETWORK_PASSPHRASE" \
    -- get_pending_action)
  NEW_WASM_HASH="$PENDING_ACTION"
  echo ""
  echo "==> Pending action to execute:"
  echo "    Contract ID:       $CONTRACT_ID"
  echo "    Current WASM Hash: $CURRENT_WASM_HASH"
  echo "    Pending action:    $PENDING_ACTION"
  echo ""
  confirm_mainnet "Contract: $CONTRACT ($CONTRACT_ID)" "Current WASM Hash: $CURRENT_WASM_HASH" "Pending action: $PENDING_ACTION"
  OLD_SCHEMA=$(contract_invoke get_schema_version)
  echo "==> Executing pending timelocked admin action on $CONTRACT_ID..."
  stellar contract invoke \
    --id "$CONTRACT_ID" \
    --source "$IDENTITY" \
    --network "$NETWORK" \
    --rpc-url "$RPC_URL" \
    --network-passphrase "$NETWORK_PASSPHRASE" \
    -- execute_admin_action \
    --caller "$ADMIN"
  echo "==> Timelocked admin action successfully executed on $CONTRACT_ID"
  migrate_schema "$OLD_SCHEMA"
  exit 0
fi

# Build and upload only when no --wasm-hash / NEW_WASM_HASH was supplied.
if [ -z "$NEW_WASM_HASH" ]; then
  # Build only the target crate with -p and --locked via common build_contract helper
  build_contract "$CONTRACT"

  echo "==> Uploading new WASM on-chain..."
  NEW_WASM_HASH=$(stellar contract upload \
    --wasm "$WASM" \
    --source "$IDENTITY" \
    --network "$NETWORK" \
    --rpc-url "$RPC_URL" \
    --network-passphrase "$NETWORK_PASSPHRASE")
else
  echo "==> Using provided WASM hash; skipping build and upload."
fi

echo ""
echo "==> Contract WASM Hash Summary:"
echo "    Contract ID:       $CONTRACT_ID"
echo "    Current WASM Hash: $CURRENT_WASM_HASH"
echo "    New WASM Hash:     $NEW_WASM_HASH"
echo ""

confirm_mainnet "Contract: $CONTRACT ($CONTRACT_ID)" "Current WASM Hash: $CURRENT_WASM_HASH" "New WASM Hash: $NEW_WASM_HASH"

# For watcher-registry, check if timelock is enabled if --propose is not explicitly set
if [ "$PROPOSE" = false ] && [ "$CONTRACT" = "watcher-registry" ]; then
  echo "==> Checking timelock delay for watcher-registry..."
  # Do not fall back to 0 on failure: an unreadable delay could hide a timelock
  # and the direct upgrade would then revert. Surface the CLI/RPC error and stop.
  DELAY=$(stellar contract invoke \
    --id "$CONTRACT_ID" \
    --source "$IDENTITY" \
    --network "$NETWORK" \
    --rpc-url "$RPC_URL" \
    --network-passphrase "$NETWORK_PASSPHRASE" \
    -- get_timelock_delay) || {
    echo "Error: failed to read timelock delay for $CONTRACT_ID; aborting." >&2
    exit 1
  }
  # Strip any quotes or whitespace
  DELAY=$(echo "$DELAY" | tr -d '"[:space:]')
  if ! [[ "$DELAY" =~ ^[0-9]+$ ]]; then
    echo "Error: unexpected timelock delay response for $CONTRACT_ID: '$DELAY'" >&2
    exit 1
  fi
  if [ "$DELAY" -gt 0 ]; then
    echo "Notice: Contract $CONTRACT_ID has a configured timelock delay of $DELAY ledgers."
    echo "Direct upgrade will revert with TimelockRequired. Switching to --propose mode."
    PROPOSE=true
  fi
fi

if [ "$PROPOSE" = true ]; then
  if [ "$CONTRACT" != "watcher-registry" ]; then
    echo "Error: --propose is only applicable to watcher-registry" >&2
    exit 1
  fi
  echo "==> Proposing timelocked upgrade for $CONTRACT_ID with WASM hash $NEW_WASM_HASH..."
  READY_AT=$(stellar contract invoke \
    --id "$CONTRACT_ID" \
    --source "$IDENTITY" \
    --network "$NETWORK" \
    --rpc-url "$RPC_URL" \
    --network-passphrase "$NETWORK_PASSPHRASE" \
    -- propose_admin_action \
    --caller "$ADMIN" \
    --action "{\"Upgrade\":\"$NEW_WASM_HASH\"}")
  echo "==> Upgrade proposed! Action will be executable at ledger: $READY_AT"
  echo "Once that ledger has elapsed, execute the upgrade with:"
  echo "  $0 --contract watcher-registry --contract-id $CONTRACT_ID --network $NETWORK --execute"
  exit 0
fi

OLD_SCHEMA=$(contract_invoke get_schema_version)

echo "==> Upgrading contract $CONTRACT_ID directly..."
stellar contract invoke \
  --id "$CONTRACT_ID" \
  --source "$IDENTITY" \
  --network "$NETWORK" \
  --rpc-url "$RPC_URL" \
  --network-passphrase "$NETWORK_PASSPHRASE" \
  -- upgrade \
  --admin "$ADMIN" \
  --new_wasm_hash "$NEW_WASM_HASH"

echo "==> Verifying deployed WASM hash..."
DEPLOYED_HASH=$(deployed_wasm_hash "$CONTRACT_ID")
if [[ "$DEPLOYED_HASH" != "$NEW_WASM_HASH" ]]; then
  echo "Error: deployed WASM hash $DEPLOYED_HASH does not match expected $NEW_WASM_HASH" >&2
  exit 1
fi

migrate_schema "$OLD_SCHEMA"

echo "==> Upgrade complete. Contract $CONTRACT_ID now runs WASM $NEW_WASM_HASH"
