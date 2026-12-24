#!/usr/bin/env bash
# scripts/deploy.sh — Deploy both contracts to Stellar (testnet or mainnet)
# Usage: ./scripts/deploy.sh [--network testnet|mainnet] [--watcher <address>]... [--no-gating] [--yes] [--resume]
#          [--config <file>] [production setting flags]
#        NETWORK=mainnet ./scripts/deploy.sh --watcher G... --config scripts/production.env
# Gating (the default) needs at least one --watcher: set_watcher_registry
# rejects a registry with no watchers. Mainnet prompts unless --yes is given.
# Progress is saved to .deploy-state/<network>.env after each contract deploy
# and watcher registration. If a run fails partway, rerun with --resume to reuse
# the saved contract IDs and skip completed steps. Without --resume, a run is
# refused while an unfinished state file exists, so contracts are not
# deployed twice. Delete the state file to abandon it and start over.
#
# Production settings (applied after deploy, then read back and verified):
#   --per-owner-alert-limit <n>          AlertRegistry per-owner limit (0 = unlimited)
#   --per-contract-alert-limit <n>       AlertRegistry per-contract limit (0 = unlimited)
#   --global-alert-limit <n>             AlertRegistry registry-wide limit (0 = unlimited)
#   --guardian <G...>                    Guardian for both registries (may pause, never unpause)
#   --timelock-delay <ledgers>           WatcherRegistry admin-action timelock delay
#   --config <file>                      KEY=VALUE file (see scripts/production.env.example);
#                                        command-line flags override values in the file
#   --allow-missing-production-settings  Let a mainnet deploy proceed without the settings above
#
# Mainnet refuses to deploy unless every setting above is provided, with the
# limits and timelock delay greater than 0, unless --allow-missing-production-settings is given.
set -euo pipefail

# shellcheck source=scripts/lib/common.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/common.sh"

# WatcherRegistry's MAX_TIMELOCK_DELAY (contracts/watcher-registry/src/lib.rs).
MAX_TIMELOCK_DELAY_LEDGERS=518400

PER_OWNER_LIMIT=""
PER_CONTRACT_LIMIT=""
GLOBAL_LIMIT=""
GUARDIAN_ADDRESS=""
TIMELOCK_DELAY=""
CONFIG_FILE=""
ALLOW_MISSING_SETTINGS=false

# Pull out the deploy-only flags; the rest go to parse_args.
ARGS=()
while [[ $# -gt 0 ]]; do
  case "$1" in
    --per-owner-alert-limit)            PER_OWNER_LIMIT="${2:?--per-owner-alert-limit needs a value}";       shift 2 ;;
    --per-contract-alert-limit)         PER_CONTRACT_LIMIT="${2:?--per-contract-alert-limit needs a value}"; shift 2 ;;
    --global-alert-limit)               GLOBAL_LIMIT="${2:?--global-alert-limit needs a value}";             shift 2 ;;
    --guardian)                         GUARDIAN_ADDRESS="${2:?--guardian needs a value}";                   shift 2 ;;
    --timelock-delay)                   TIMELOCK_DELAY="${2:?--timelock-delay needs a value}";               shift 2 ;;
    --config)                           CONFIG_FILE="${2:?--config needs a value}";                          shift 2 ;;
    --allow-missing-production-settings) ALLOW_MISSING_SETTINGS=true;                                        shift 1 ;;
    *) ARGS+=("$1"); shift 1 ;;
  esac
done

parse_args ${ARGS[@]+"${ARGS[@]}"}
resolve_network

# Read KEY=VALUE lines from $CONFIG_FILE. Values already set by a flag are kept.
load_production_config() {
  local file="$1" line key value
  if [[ ! -f "$file" ]]; then
    echo "Error: config file not found: $file" >&2
    exit 1
  fi
  while IFS= read -r line || [[ -n "$line" ]]; do
    line="${line%%#*}"
    if [[ -z "${line//[[:space:]]/}" ]]; then
      continue
    fi
    if [[ "$line" != *=* ]]; then
      echo "Error: malformed line in $file (expected KEY=VALUE): $line" >&2
      exit 1
    fi
    key="${line%%=*}"
    key="${key//[[:space:]]/}"
    value="${line#*=}"
    value="${value//[[:space:]]/}"
    case "$key" in
      PER_OWNER_ALERT_LIMIT)    if [[ -z "$PER_OWNER_LIMIT" ]];    then PER_OWNER_LIMIT="$value"; fi ;;
      PER_CONTRACT_ALERT_LIMIT) if [[ -z "$PER_CONTRACT_LIMIT" ]]; then PER_CONTRACT_LIMIT="$value"; fi ;;
      GLOBAL_ALERT_LIMIT)       if [[ -z "$GLOBAL_LIMIT" ]];       then GLOBAL_LIMIT="$value"; fi ;;
      GUARDIAN)                 if [[ -z "$GUARDIAN_ADDRESS" ]];   then GUARDIAN_ADDRESS="$value"; fi ;;
      TIMELOCK_DELAY_LEDGERS)   if [[ -z "$TIMELOCK_DELAY" ]];     then TIMELOCK_DELAY="$value"; fi ;;
      *)
        echo "Error: unknown setting in $file: $key" >&2
        exit 1
        ;;
    esac
  done < "$file"
}

if [[ -n "$CONFIG_FILE" ]]; then
  load_production_config "$CONFIG_FILE"
fi

# Exit unless $1 (the flag name) is a u32-sized integer in $2 (value) and <= $3 (max).
check_uint() {
  if [[ "$2" =~ ^[0-9]+$ ]] && (( 10#$2 <= $3 )); then
    return 0
  fi
  echo "Error: $1 must be an integer from 0 to $3 (got '$2')" >&2
  exit 1
}

if [[ -n "$PER_OWNER_LIMIT" ]];    then check_uint "--per-owner-alert-limit" "$PER_OWNER_LIMIT" 4294967295; fi
if [[ -n "$PER_CONTRACT_LIMIT" ]]; then check_uint "--per-contract-alert-limit" "$PER_CONTRACT_LIMIT" 4294967295; fi
if [[ -n "$GLOBAL_LIMIT" ]];       then check_uint "--global-alert-limit" "$GLOBAL_LIMIT" 4294967295; fi
if [[ -n "$TIMELOCK_DELAY" ]];     then check_uint "--timelock-delay" "$TIMELOCK_DELAY" "$MAX_TIMELOCK_DELAY_LEDGERS"; fi
if [[ -n "$GUARDIAN_ADDRESS" ]] && ! [[ "$GUARDIAN_ADDRESS" =~ ^G[A-Z2-7]{55}$ ]]; then
  echo "Error: --guardian must be a Stellar account address (G...)" >&2
  exit 1
fi

if [[ "$NETWORK" == "mainnet" ]]; then
  missing=()
  if [[ -z "$PER_OWNER_LIMIT" ]] || (( 10#${PER_OWNER_LIMIT:-0} == 0 )); then
    missing+=("--per-owner-alert-limit")
  fi
  if [[ -z "$PER_CONTRACT_LIMIT" ]] || (( 10#${PER_CONTRACT_LIMIT:-0} == 0 )); then
    missing+=("--per-contract-alert-limit")
  fi
  if [[ -z "$GLOBAL_LIMIT" ]] || (( 10#${GLOBAL_LIMIT:-0} == 0 )); then
    missing+=("--global-alert-limit")
  fi
  if [[ -z "$GUARDIAN_ADDRESS" ]]; then
    missing+=("--guardian")
  fi
  if [[ -z "$TIMELOCK_DELAY" ]] || (( 10#${TIMELOCK_DELAY:-0} == 0 )); then
    missing+=("--timelock-delay")
  fi
  if (( ${#missing[@]} > 0 )); then
    if [[ "$ALLOW_MISSING_SETTINGS" != true ]]; then
      echo "Error: mainnet deploy needs production settings: ${missing[*]} (or pass --allow-missing-production-settings)" >&2
      exit 1
    fi
    echo "WARNING: mainnet deploy without production settings: ${missing[*]}" >&2
  fi
fi

if [ "$NO_GATING" != true ] && [ ${#WATCHERS[@]} -eq 0 ]; then
  echo "Error: watcher gating needs at least one --watcher <address> (or pass --no-gating)" >&2
  exit 1
fi

IDENTITY="${STELLAR_IDENTITY:-deployer}"
STATE_FILE=".deploy-state/$NETWORK.env"

if [[ -f "$STATE_FILE" && "$RESUME" != true ]] && ! grep -qx 'STATE_COMPLETE=true' "$STATE_FILE"; then
  echo "Error: an unfinished $NETWORK deployment is recorded in $STATE_FILE" >&2
  echo "       Rerun with --resume to continue it, or delete the file to abandon it and deploy fresh." >&2
  exit 1
fi

# Writes progress so a failed run can be continued with --resume.
save_state() {
  mkdir -p "$(dirname "$STATE_FILE")"
  {
    printf 'STATE_ADMIN_ADDRESS=%q\n' "$ADMIN_ADDRESS"
    printf 'ALERT_ID=%q\n' "$ALERT_ID"
    printf 'WATCHER_ID=%q\n' "$WATCHER_ID"
    printf 'REGISTERED_WATCHERS=%q\n' "$REGISTERED_WATCHERS"
    printf 'GATING_DONE=%q\n' "$GATING_DONE"
    printf 'STATE_COMPLETE=%q\n' "$STATE_COMPLETE"
  } > "$STATE_FILE.tmp"
  mv "$STATE_FILE.tmp" "$STATE_FILE"
}

# Run a contract function as the deployer: invoke_on <contract-id> <function> [args...]
invoke_on() {
  local id="$1"
  shift
  stellar contract invoke \
    --id "$id" \
    --source "$IDENTITY" \
    --network "$NETWORK" \
    --rpc-url "$RPC_URL" \
    --network-passphrase "$NETWORK_PASSPHRASE" \
    -- "$@"
}

echo "==> Network: $NETWORK"
confirm_mainnet "Deploying AlertRegistry and WatcherRegistry" "Identity: $IDENTITY" \
  "Production: per-owner=${PER_OWNER_LIMIT:-unset} per-contract=${PER_CONTRACT_LIMIT:-unset} global=${GLOBAL_LIMIT:-unset} timelock=${TIMELOCK_DELAY:-unset} guardian=${GUARDIAN_ADDRESS:-unset}"
echo "==> Checking Stellar CLI..."
stellar --version

if [[ "$NETWORK" == "testnet" ]]; then
  echo "==> Checking testnet key..."
  if ! stellar keys address "$IDENTITY" &>/dev/null; then
    echo "==> Generating missing identity $IDENTITY on testnet..."
    stellar keys generate "$IDENTITY" --network "$NETWORK"
  else
    echo "==> Using existing identity $IDENTITY"
  fi
  echo "==> Ensuring account is funded on testnet..."
  stellar keys fund "$IDENTITY" --network "$NETWORK" 2>/dev/null || true
fi

build_contract "${ALL_CONTRACTS[@]}"

ALERT_WASM="$(wasm_path alert-registry)"
WATCHER_WASM="$(wasm_path watcher-registry)"

ADMIN_ADDRESS=$(stellar keys address "$IDENTITY")

ALERT_ID=""
WATCHER_ID=""
REGISTERED_WATCHERS=""
GATING_DONE=false
STATE_COMPLETE=false

if [[ "$RESUME" == true && -f "$STATE_FILE" ]]; then
  source "$STATE_FILE"
  if [[ "$STATE_ADMIN_ADDRESS" != "$ADMIN_ADDRESS" ]]; then
    echo "Error: $STATE_FILE was written by admin $STATE_ADMIN_ADDRESS, but identity $IDENTITY is $ADMIN_ADDRESS" >&2
    exit 1
  fi
  echo "==> Resuming $NETWORK deployment from $STATE_FILE"
  [[ -n "$ALERT_ID" ]] && echo "    Alert Registry:   $ALERT_ID (saved)"
  [[ -n "$WATCHER_ID" ]] && echo "    Watcher Registry: $WATCHER_ID (saved)"
elif [[ "$RESUME" == true ]]; then
  echo "==> No saved deployment state found; deploying fresh."
fi

if [[ -n "$ALERT_ID" ]]; then
  echo "==> Skipping Alert Registry deploy (already deployed: $ALERT_ID)"
else
  echo "==> Deploying Alert Registry..."
  ALERT_ID=$(stellar contract deploy \
    --wasm "$ALERT_WASM" \
    --source "$IDENTITY" \
    --network "$NETWORK" \
    --rpc-url "$RPC_URL" \
    --network-passphrase "$NETWORK_PASSPHRASE" \
    -- --admin "$ADMIN_ADDRESS")
  echo "Alert Registry deployed: $ALERT_ID"
  save_state
fi

if [[ -n "$WATCHER_ID" ]]; then
  echo "==> Skipping Watcher Registry deploy (already deployed: $WATCHER_ID)"
else
  echo "==> Deploying Watcher Registry..."
  WATCHER_ID=$(stellar contract deploy \
    --wasm "$WATCHER_WASM" \
    --source "$IDENTITY" \
    --network "$NETWORK" \
    --rpc-url "$RPC_URL" \
    --network-passphrase "$NETWORK_PASSPHRASE" \
    -- --admin "$ADMIN_ADDRESS")
  echo "Watcher Registry deployed: $WATCHER_ID"
  save_state
fi

if [ "$NO_GATING" = true ]; then
  echo "==> Skipping WatcherRegistry gating (--no-gating specified)."
else
  for WATCHER in "${WATCHERS[@]}"; do
    if [[ " $REGISTERED_WATCHERS " == *" $WATCHER "* ]]; then
      echo "==> Watcher $WATCHER already registered, skipping."
      continue
    fi
    echo "==> Registering watcher $WATCHER..."
    stellar contract invoke \
      --id "$WATCHER_ID" \
      --source "$IDENTITY" \
      --network "$NETWORK" \
      --rpc-url "$RPC_URL" \
      --network-passphrase "$NETWORK_PASSPHRASE" \
      -- register_watcher \
      --admin "$ADMIN_ADDRESS" \
      --watcher "$WATCHER"
    REGISTERED_WATCHERS="${REGISTERED_WATCHERS:+$REGISTERED_WATCHERS }$WATCHER"
    save_state
  done

  if [[ "$GATING_DONE" == true ]]; then
    echo "==> Watcher Registry gating already configured, skipping."
  else
    echo "==> Configuring Watcher Registry gating on Alert Registry..."
    stellar contract invoke \
      --id "$ALERT_ID" \
      --source "$IDENTITY" \
      --network "$NETWORK" \
      --rpc-url "$RPC_URL" \
      --network-passphrase "$NETWORK_PASSPHRASE" \
      -- set_watcher_registry \
      --admin "$ADMIN_ADDRESS" \
      --watcher_registry "$WATCHER_ID"
    GATING_DONE=true
    save_state
  fi
fi

echo "==> Applying production settings..."
if [[ -n "$PER_OWNER_LIMIT" ]]; then
  invoke_on "$ALERT_ID" set_per_owner_alert_limit --admin "$ADMIN_ADDRESS" --limit "$PER_OWNER_LIMIT"
fi
if [[ -n "$PER_CONTRACT_LIMIT" ]]; then
  invoke_on "$ALERT_ID" set_per_contract_alert_limit --admin "$ADMIN_ADDRESS" --limit "$PER_CONTRACT_LIMIT"
fi
if [[ -n "$GLOBAL_LIMIT" ]]; then
  invoke_on "$ALERT_ID" set_global_alert_limit --admin "$ADMIN_ADDRESS" --limit "$GLOBAL_LIMIT"
fi
if [[ -n "$GUARDIAN_ADDRESS" ]]; then
  invoke_on "$ALERT_ID" set_guardian --admin "$ADMIN_ADDRESS" --guardian "$GUARDIAN_ADDRESS"
  invoke_on "$WATCHER_ID" set_guardian --admin "$ADMIN_ADDRESS" --guardian "$GUARDIAN_ADDRESS"
fi
if [[ -n "$TIMELOCK_DELAY" ]]; then
  invoke_on "$WATCHER_ID" set_timelock_delay --caller "$ADMIN_ADDRESS" --delay_ledgers "$TIMELOCK_DELAY"
fi

ALERT_HASH=$(sha256sum "$ALERT_WASM" | awk '{print $1}')
WATCHER_HASH=$(sha256sum "$WATCHER_WASM" | awk '{print $1}')

if [[ -n "${GITHUB_OUTPUT:-}" ]]; then
  {
    printf 'alert_id=%s\n' "$ALERT_ID"
    printf 'watcher_id=%s\n' "$WATCHER_ID"
    printf 'alert_hash=%s\n' "$ALERT_HASH"
    printf 'watcher_hash=%s\n' "$WATCHER_HASH"
  } >> "$GITHUB_OUTPUT"
fi

echo ""
echo "=================================================================="
echo "Deployment Complete ($NETWORK)"
echo "=================================================================="
echo "Alert Registry:   $ALERT_ID (WASM: $ALERT_HASH)"
echo "Watcher Registry: $WATCHER_ID (WASM: $WATCHER_HASH)"
echo "Admin Address:    $ADMIN_ADDRESS"

echo ""
echo "==> Verifying Alert Registry Configuration:"
ALERT_ADMIN=$(stellar contract invoke \
  --id "$ALERT_ID" \
  --source "$IDENTITY" \
  --network "$NETWORK" \
  --rpc-url "$RPC_URL" \
  --network-passphrase "$NETWORK_PASSPHRASE" \
  -- get_admin)
if [[ "$ALERT_ADMIN" != *"$ADMIN_ADDRESS"* ]]; then
  echo "Error: Alert Registry admin verification failed (expected $ADMIN_ADDRESS, got $ALERT_ADMIN)" >&2
  exit 1
fi
echo "    Configured Admin:     $ALERT_ADMIN"

ALERT_WATCHREG=$(stellar contract invoke \
  --id "$ALERT_ID" \
  --source "$IDENTITY" \
  --network "$NETWORK" \
  --rpc-url "$RPC_URL" \
  --network-passphrase "$NETWORK_PASSPHRASE" \
  -- get_watcher_registry)
if [ "$NO_GATING" = true ]; then
  # get_watcher_registry returns Option::None (printed as null) when gating is off.
  if [[ -n "$ALERT_WATCHREG" && "$ALERT_WATCHREG" != "null" ]]; then
    echo "Error: Alert Registry has a watcher registry configured despite --no-gating (got $ALERT_WATCHREG)" >&2
    exit 1
  fi
  echo "    Gated WatcherRegistry: none (--no-gating)"
else
  if [[ "$ALERT_WATCHREG" != *"$WATCHER_ID"* ]]; then
    echo "Error: Alert Registry watcher verification failed (expected $WATCHER_ID, got $ALERT_WATCHREG)" >&2
    exit 1
  fi
  echo "    Gated WatcherRegistry: $ALERT_WATCHREG"
fi

STATE_COMPLETE=true
save_state

# Read back each production setting that was supplied and fail on mismatch.
check_setting() {
  if [[ "$2" != "$3" ]]; then
    echo "Error: $1 verification failed (expected $2, got $3)" >&2
    exit 1
  fi
  echo "    $1: $3"
}

if [[ -n "$PER_OWNER_LIMIT" || -n "$PER_CONTRACT_LIMIT" || -n "$GLOBAL_LIMIT" || -n "$GUARDIAN_ADDRESS" || -n "$TIMELOCK_DELAY" ]]; then
  echo ""
  echo "==> Verifying production settings:"
fi
if [[ -n "$PER_OWNER_LIMIT" ]]; then
  VALUE=$(invoke_on "$ALERT_ID" get_per_owner_alert_limit | tr -d '"[:space:]')
  check_setting "Per-owner alert limit" "$PER_OWNER_LIMIT" "$VALUE"
fi
if [[ -n "$PER_CONTRACT_LIMIT" ]]; then
  VALUE=$(invoke_on "$ALERT_ID" get_per_contract_alert_limit | tr -d '"[:space:]')
  check_setting "Per-contract alert limit" "$PER_CONTRACT_LIMIT" "$VALUE"
fi
if [[ -n "$GLOBAL_LIMIT" ]]; then
  VALUE=$(invoke_on "$ALERT_ID" get_global_alert_limit | tr -d '"[:space:]')
  check_setting "Global alert limit" "$GLOBAL_LIMIT" "$VALUE"
fi
if [[ -n "$GUARDIAN_ADDRESS" ]]; then
  # Option<Address> may print as the bare address or wrapped; match containment.
  VALUE=$(invoke_on "$ALERT_ID" get_guardian | tr -d '"[:space:]')
  if [[ "$VALUE" != *"$GUARDIAN_ADDRESS"* ]]; then
    echo "Error: AlertRegistry guardian verification failed (expected $GUARDIAN_ADDRESS, got $VALUE)" >&2
    exit 1
  fi
  echo "    AlertRegistry guardian: $GUARDIAN_ADDRESS"
  VALUE=$(invoke_on "$WATCHER_ID" get_guardian | tr -d '"[:space:]')
  if [[ "$VALUE" != *"$GUARDIAN_ADDRESS"* ]]; then
    echo "Error: WatcherRegistry guardian verification failed (expected $GUARDIAN_ADDRESS, got $VALUE)" >&2
    exit 1
  fi
  echo "    WatcherRegistry guardian: $GUARDIAN_ADDRESS"
fi
if [[ -n "$TIMELOCK_DELAY" ]]; then
  VALUE=$(invoke_on "$WATCHER_ID" get_timelock_delay | tr -d '"[:space:]')
  check_setting "Timelock delay (ledgers)" "$TIMELOCK_DELAY" "$VALUE"
fi

echo ""
echo "==> Update DEPLOYMENTS.md with the addresses and hashes above."
