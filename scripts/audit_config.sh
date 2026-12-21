#!/usr/bin/env bash
# scripts/audit_config.sh — Read-only post-deploy audit. Reads the live admins,
# guardians, limits, timelock, pause state and watcher set of both registries
# and compares them with an expected-state file. Exits 1 on any drift.
#
# Usage: ./scripts/audit_config.sh --expected <file> [--network testnet|mainnet|local]
#        STELLAR_IDENTITY=<name> ./scripts/audit_config.sh --expected scripts/audit/expected.example.env
#
# Only view functions are invoked; no transaction is submitted.
# Exit codes: 0 = no drift, 1 = drift, 2 = usage, config or read error.
set -euo pipefail

# shellcheck source=scripts/lib/common.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/common.sh"

die() {
  echo "Error: $*" >&2
  exit 2
}

usage() {
  echo "Usage: $0 --expected <file> [--network testnet|mainnet|local]"
}

EXPECTED_FILE=""
NETWORK="${NETWORK:-testnet}"
IDENTITY="${STELLAR_IDENTITY:-deployer}"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --expected) EXPECTED_FILE="${2:?--expected needs a value}"; shift 2 ;;
    --network)  NETWORK="${2:?--network needs a value}";        shift 2 ;;
    -h|--help)  usage; exit 0 ;;
    *) usage >&2; die "unknown argument: $1" ;;
  esac
done

[[ -n "$EXPECTED_FILE" ]] || { usage >&2; die "--expected is required"; }
[[ -f "$EXPECTED_FILE" ]] || die "expected-state file not found: $EXPECTED_FILE"

REQUIRED_KEYS="ALERT_REGISTRY_ID WATCHER_REGISTRY_ID ALERT_ADMIN ALERT_GUARDIAN
ALERT_PAUSED ALERT_PER_OWNER_LIMIT ALERT_PER_CONTRACT_LIMIT ALERT_GLOBAL_LIMIT
ALERT_WATCHER_REGISTRY WATCHER_ADMINS WATCHER_GUARDIAN WATCHER_PAUSED
WATCHER_TIMELOCK_DELAY WATCHERS"

trim() {
  local s="$1"
  s="${s#"${s%%[![:space:]]*}"}"
  s="${s%"${s##*[![:space:]]}"}"
  printf '%s' "$s"
}

# Expected values. Optional fields (guardians, ALERT_WATCHER_REGISTRY, WATCHERS)
# may be left empty to mean "expect none".
EXP_ALERT_ID=""
EXP_WATCHER_ID=""
EXP_ALERT_ADMIN=""
EXP_ALERT_GUARDIAN=""
EXP_ALERT_PAUSED=""
EXP_ALERT_PER_OWNER_LIMIT=""
EXP_ALERT_PER_CONTRACT_LIMIT=""
EXP_ALERT_GLOBAL_LIMIT=""
EXP_ALERT_WATCHER_REGISTRY=""
EXP_WATCHER_ADMINS=""
EXP_WATCHER_GUARDIAN=""
EXP_WATCHER_PAUSED=""
EXP_WATCHER_TIMELOCK_DELAY=""
EXP_WATCHERS=""

load_expected() {
  local line key value seen=" "
  while IFS= read -r line || [[ -n "$line" ]]; do
    line="${line%%#*}"
    line="$(trim "$line")"
    [[ -z "$line" ]] && continue
    [[ "$line" == *=* ]] || die "$EXPECTED_FILE: malformed line '$line' (expected KEY=VALUE)"
    key="$(trim "${line%%=*}")"
    value="$(trim "${line#*=}")"
    [[ "$value" == *REPLACE_ME* ]] && die "$EXPECTED_FILE: $key still holds a REPLACE_ME placeholder"
    [[ "$seen" == *" $key "* ]] && die "$EXPECTED_FILE: duplicate key $key"
    case "$key" in
      ALERT_REGISTRY_ID)          EXP_ALERT_ID="$value" ;;
      WATCHER_REGISTRY_ID)        EXP_WATCHER_ID="$value" ;;
      ALERT_ADMIN)                EXP_ALERT_ADMIN="$value" ;;
      ALERT_GUARDIAN)             EXP_ALERT_GUARDIAN="$value" ;;
      ALERT_PAUSED)               EXP_ALERT_PAUSED="$value" ;;
      ALERT_PER_OWNER_LIMIT)      EXP_ALERT_PER_OWNER_LIMIT="$value" ;;
      ALERT_PER_CONTRACT_LIMIT)   EXP_ALERT_PER_CONTRACT_LIMIT="$value" ;;
      ALERT_GLOBAL_LIMIT)         EXP_ALERT_GLOBAL_LIMIT="$value" ;;
      ALERT_WATCHER_REGISTRY)     EXP_ALERT_WATCHER_REGISTRY="$value" ;;
      WATCHER_ADMINS)             EXP_WATCHER_ADMINS="$value" ;;
      WATCHER_GUARDIAN)           EXP_WATCHER_GUARDIAN="$value" ;;
      WATCHER_PAUSED)             EXP_WATCHER_PAUSED="$value" ;;
      WATCHER_TIMELOCK_DELAY)     EXP_WATCHER_TIMELOCK_DELAY="$value" ;;
      WATCHERS)                   EXP_WATCHERS="$value" ;;
      *) die "$EXPECTED_FILE: unknown key '$key'" ;;
    esac
    seen+="$key "
  done < "$EXPECTED_FILE"

  local required
  for required in $REQUIRED_KEYS; do
    [[ "$seen" == *" $required "* ]] || die "$EXPECTED_FILE: missing key $required"
  done
}

is_address()  { [[ "$1" =~ ^[GC][A-Z2-7]{55}$ ]]; }
is_contract() { [[ "$1" =~ ^C[A-Z2-7]{55}$ ]]; }
is_uint()     { [[ "$1" =~ ^[0-9]+$ ]]; }
is_bool()     { [[ "$1" == true || "$1" == false ]]; }

# Split a comma-separated list into one item per line.
split_list() {
  printf '%s\n' "$1" | tr ',' '\n' | tr -d ' ' | { grep -v '^$' || true; }
}

# Normalise a list to a sorted, de-duplicated, comma-separated set.
to_set() {
  split_list "$1" | sort -u | paste -sd, -
}

# Pull every Stellar address out of CLI output (handles JSON arrays, quoted
# strings and `null`). Prints an empty string when there are none.
extract_addresses() {
  { grep -oE '[GC][A-Z2-7]{55}' || true; } | sort -u | paste -sd, -
}

# Strip quotes and whitespace from a scalar return value (bool, integer).
scalar() {
  printf '%s' "$1" | tr -d '[:space:]"'
}

validate_expected() {
  is_contract "$EXP_ALERT_ID"   || die "ALERT_REGISTRY_ID must be a contract address (C...)"
  is_contract "$EXP_WATCHER_ID" || die "WATCHER_REGISTRY_ID must be a contract address (C...)"
  is_address "$EXP_ALERT_ADMIN" || die "ALERT_ADMIN must be a Stellar address (G...)"
  is_bool "$EXP_ALERT_PAUSED"   || die "ALERT_PAUSED must be true or false"
  is_bool "$EXP_WATCHER_PAUSED" || die "WATCHER_PAUSED must be true or false"
  is_uint "$EXP_ALERT_PER_OWNER_LIMIT"    || die "ALERT_PER_OWNER_LIMIT must be an integer (0 = unlimited)"
  is_uint "$EXP_ALERT_PER_CONTRACT_LIMIT" || die "ALERT_PER_CONTRACT_LIMIT must be an integer (0 = unlimited)"
  is_uint "$EXP_ALERT_GLOBAL_LIMIT"       || die "ALERT_GLOBAL_LIMIT must be an integer (0 = unlimited)"
  is_uint "$EXP_WATCHER_TIMELOCK_DELAY"   || die "WATCHER_TIMELOCK_DELAY must be an integer (0 = disabled)"
  [[ -n "$EXP_WATCHER_ADMINS" ]] || die "WATCHER_ADMINS must list at least one admin"

  local addr
  if [[ -n "$EXP_ALERT_GUARDIAN" ]]; then
    is_address "$EXP_ALERT_GUARDIAN" || die "ALERT_GUARDIAN must be a Stellar address or empty"
  fi
  if [[ -n "$EXP_WATCHER_GUARDIAN" ]]; then
    is_address "$EXP_WATCHER_GUARDIAN" || die "WATCHER_GUARDIAN must be a Stellar address or empty"
  fi
  if [[ -n "$EXP_ALERT_WATCHER_REGISTRY" ]]; then
    is_contract "$EXP_ALERT_WATCHER_REGISTRY" || die "ALERT_WATCHER_REGISTRY must be a contract address or empty"
  fi
  while IFS= read -r addr; do
    is_address "$addr" || die "WATCHER_ADMINS contains an invalid address: $addr"
  done < <(split_list "$EXP_WATCHER_ADMINS")
  while IFS= read -r addr; do
    is_address "$addr" || die "WATCHERS contains an invalid address: $addr"
  done < <(split_list "$EXP_WATCHERS")
}

# Read-only view call. stdout is the return value; stderr goes to ERR_LOG so
# a failure can be classified.
ERR_LOG="$(mktemp)"
trap 'rm -f "$ERR_LOG"' EXIT

view() {
  local id="$1"
  shift
  stellar contract invoke \
    --id "$id" \
    --source "$IDENTITY" \
    --network "$NETWORK" \
    --rpc-url "$RPC_URL" \
    --network-passphrase "$NETWORK_PASSPHRASE" \
    -- "$@" </dev/null 2>"$ERR_LOG"
}

# Any read failure is fatal (exit 2), so an unreadable contract is never
# reported as drift or as a pass.
read_value() {
  local label="$1" out
  shift
  if ! out=$(view "$@"); then
    tail -n 3 "$ERR_LOG" >&2
    die "could not read $label"
  fi
  printf '%s' "$out"
}

# Watcher get_guardian returns an error when no guardian is set; alert
# get_guardian returns null. Only a contract-level error counts as "unset".
read_guardian() {
  local id="$1" out
  if out=$(view "$id" get_guardian); then
    extract_addresses <<<"$out"
  elif grep -q 'Error(Contract' "$ERR_LOG"; then
    printf ''
  else
    tail -n 3 "$ERR_LOG" >&2
    die "could not read guardian of $id"
  fi
}

CHECKS=0
DRIFTS=0

check() { # label expected actual
  CHECKS=$((CHECKS + 1))
  if [[ "$2" == "$3" ]]; then
    printf '  OK     %-26s %s\n' "$1" "${3:-<none>}"
  else
    DRIFTS=$((DRIFTS + 1))
    printf '  DRIFT  %-26s expected=%s actual=%s\n' "$1" "${2:-<none>}" "${3:-<none>}"
  fi
}

audit_alert_registry() {
  local id="$EXP_ALERT_ID" raw guardian
  echo "==> Alert Registry ($id)"

  raw=$(read_value "alert admin" "$id" get_admin)
  check "admin" "$EXP_ALERT_ADMIN" "$(extract_addresses <<<"$raw")"

  guardian=$(read_guardian "$id")
  check "guardian" "$EXP_ALERT_GUARDIAN" "$guardian"

  raw=$(read_value "alert pause state" "$id" is_paused)
  check "paused" "$EXP_ALERT_PAUSED" "$(scalar "$raw")"

  raw=$(read_value "per-owner limit" "$id" get_per_owner_alert_limit)
  check "per-owner limit" "$EXP_ALERT_PER_OWNER_LIMIT" "$(scalar "$raw")"

  raw=$(read_value "per-contract limit" "$id" get_per_contract_alert_limit)
  check "per-contract limit" "$EXP_ALERT_PER_CONTRACT_LIMIT" "$(scalar "$raw")"

  raw=$(read_value "global limit" "$id" get_global_alert_limit)
  check "global limit" "$EXP_ALERT_GLOBAL_LIMIT" "$(scalar "$raw")"

  raw=$(read_value "watcher registry gating" "$id" get_watcher_registry)
  check "watcher registry" "$EXP_ALERT_WATCHER_REGISTRY" "$(extract_addresses <<<"$raw")"
}

audit_watcher_registry() {
  local id="$EXP_WATCHER_ID" raw guardian
  echo "==> Watcher Registry ($id)"

  raw=$(read_value "watcher admins" "$id" get_admins)
  check "admins" "$(to_set "$EXP_WATCHER_ADMINS")" "$(extract_addresses <<<"$raw")"

  guardian=$(read_guardian "$id")
  check "guardian" "$EXP_WATCHER_GUARDIAN" "$guardian"

  raw=$(read_value "watcher pause state" "$id" is_paused)
  check "paused" "$EXP_WATCHER_PAUSED" "$(scalar "$raw")"

  raw=$(read_value "timelock delay" "$id" get_timelock_delay)
  check "timelock delay" "$EXP_WATCHER_TIMELOCK_DELAY" "$(scalar "$raw")"

  raw=$(read_value "watcher set" "$id" get_watchers)
  check "watchers" "$(to_set "$EXP_WATCHERS")" "$(extract_addresses <<<"$raw")"
}

main() {
  load_expected
  validate_expected

  resolve_network
  command -v stellar >/dev/null || die "stellar CLI not found in PATH"

  echo "==> Network:       $NETWORK"
  echo "==> Expected file: $EXPECTED_FILE"
  echo "==> Identity:      $IDENTITY (read-only calls)"
  echo ""

  audit_alert_registry
  audit_watcher_registry

  echo ""
  if (( DRIFTS > 0 )); then
    echo "==> DRIFT: $DRIFTS of $CHECKS checks differ from the expected state."
    exit 1
  fi
  echo "==> OK: all $CHECKS checks match the expected state."
}

main "$@"
