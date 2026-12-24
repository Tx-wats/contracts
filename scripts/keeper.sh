#!/usr/bin/env bash
# scripts/keeper.sh — Reference keeper: keeps registry instances and alert TTLs alive
#
# Usage:
#   ./scripts/keeper.sh instance                          # bump_instance_ttl on both contracts
#   ./scripts/keeper.sh alerts --ids-file ids.txt [--ttl 535680]
#   ./scripts/keeper.sh prune --owners-file owners.txt [--max-passes 100]
#   ./scripts/keeper.sh prune-contracts --targets-file targets.txt
#   ./scripts/keeper.sh sync --state-dir keeper-state [--start-ledger N]
#   ./scripts/keeper.sh watchers --watchers-file watchers.txt  # bump_watcher_ttl on watcher-registry
#
# Environment:
#   NETWORK                 testnet (default) or mainnet
#   STELLAR_IDENTITY        Stellar CLI identity paying fees (default: keeper)
#   ALERT_REGISTRY_ID       AlertRegistry contract ID
#   WATCHER_REGISTRY_ID     WatcherRegistry contract ID (instance and watchers subcommands)
#   MAINNET_RPC_URL         required when NETWORK=mainnet
#
# The bump entrypoints need no auth, so the identity only pays fees. See
# docs/keeper-guide.md for cadence, batching, monitoring and restore advice.
set -euo pipefail

# shellcheck source=scripts/lib/common.sh
source "$(dirname "${BASH_SOURCE[0]}")/lib/common.sh"

NETWORK="${NETWORK:-testnet}"
IDENTITY="${STELLAR_IDENTITY:-keeper}"
resolve_network

# Invoke a contract function. Arguments after the contract ID are passed to
# the function. stdin is closed so the CLI cannot swallow an ID-file read loop.
invoke() {
  local contract_id="$1"
  shift
  stellar contract invoke \
    --id "$contract_id" \
    --source "$IDENTITY" \
    --network "$NETWORK" \
    --rpc-url "$RPC_URL" \
    --network-passphrase "$NETWORK_PASSPHRASE" \
    -- "$@" </dev/null
}

require_env() {
  local name
  for name in "$@"; do
    [[ -n "${!name:-}" ]] || { echo "Error: $name must be set" >&2; exit 1; }
  done
}

# Strip surrounding whitespace, including the CR from CRLF line endings.
trim() {
  local s="$1"
  s="${s#"${s%%[![:space:]]*}"}"
  s="${s%"${s##*[![:space:]]}"}"
  printf '%s' "$s"
}

# Extend both registries' instance entries. Each call is a no-op until the
# remaining TTL drops below INSTANCE_BUMP_THRESHOLD, so run it every 12 hours.
cmd_instance() {
  require_env ALERT_REGISTRY_ID WATCHER_REGISTRY_ID
  echo "==> bump_instance_ttl: alert-registry ($ALERT_REGISTRY_ID)"
  invoke "$ALERT_REGISTRY_ID" bump_instance_ttl
  echo "==> bump_instance_ttl: watcher-registry ($WATCHER_REGISTRY_ID)"
  invoke "$WATCHER_REGISTRY_ID" bump_instance_ttl
}

# Bump each alert ID listed in --ids-file (one ID per line, # comments allowed)
# to --ttl ledgers. Soroban allows one invoke per transaction, so each ID is a
# separate call; failures are reported and the script exits non-zero at the end.
cmd_alerts() {
  local ids_file="" ttl="535680" line id failures=0
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --ids-file) ids_file="${2:?--ids-file needs a value}"; shift 2 ;;
      --ttl)      ttl="${2:?--ttl needs a value}";           shift 2 ;;
      *) echo "Unknown argument: $1" >&2; exit 1 ;;
    esac
  done
  [[ -n "$ids_file" ]] || { echo "Error: --ids-file required" >&2; exit 1; }
  require_env ALERT_REGISTRY_ID

  # `|| [[ -n $line ]]` keeps a final line that has no trailing newline.
  while read -r line || [[ -n "$line" ]]; do
    id=$(trim "$line")
    if [[ -z "$id" || "$id" == \#* ]]; then
      continue
    fi
    if invoke "$ALERT_REGISTRY_ID" bump_alert --config_id "$id" --ttl "$ttl" >/dev/null; then
      echo "==> bumped alert $id to $ttl ledgers"
    else
      echo "==> FAILED alert $id (archived? paused? see docs/keeper-guide.md)" >&2
      failures=$((failures + 1))
    fi
  done < "$ids_file"

  if [[ $failures -gt 0 ]]; then
    echo "Error: $failures alert bump(s) failed" >&2
    exit 1
  fi
}

# Run prune_expired_alerts for each owner address in --owners-file. Each call
# scans a bounded window of the owner index, so repeat it until
# get_prune_cursor reports no scan in progress, up to --max-passes per owner.
# A failing owner is reported and skipped so the rest still get pruned; the
# script exits non-zero at the end if any owner failed.
cmd_prune() {
  local owners_file="" max_passes="100" line owner failures=0
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --owners-file) owners_file="${2:?--owners-file needs a value}"; shift 2 ;;
      --max-passes)  max_passes="${2:?--max-passes needs a value}";   shift 2 ;;
      *) echo "Unknown argument: $1" >&2; exit 1 ;;
    esac
  done
  [[ -n "$owners_file" ]] || { echo "Error: --owners-file required" >&2; exit 1; }
  require_env ALERT_REGISTRY_ID

  while read -r line || [[ -n "$line" ]]; do
    owner=$(trim "$line")
    if [[ -z "$owner" || "$owner" == \#* ]]; then
      continue
    fi
    local cursor pass=0
    while :; do
      pass=$((pass + 1))
      if [[ $pass -gt $max_passes ]]; then
        echo "==> FAILED prune_expired_alerts $owner: cursor still active after $max_passes passes" >&2
        failures=$((failures + 1))
        break
      fi
      echo "==> prune_expired_alerts: $owner (pass $pass)"
      if ! invoke "$ALERT_REGISTRY_ID" prune_expired_alerts --owner "$owner"; then
        echo "==> FAILED prune_expired_alerts $owner (pass $pass)" >&2
        failures=$((failures + 1))
        break
      fi
      if ! cursor=$(invoke "$ALERT_REGISTRY_ID" get_prune_cursor --owner "$owner" | tr -d '"[:space:]'); then
        echo "==> FAILED get_prune_cursor $owner (pass $pass)" >&2
        failures=$((failures + 1))
        break
      fi
      [[ -z "$cursor" || "$cursor" == "null" ]] && break
    done
  done < "$owners_file"

  if [[ $failures -gt 0 ]]; then
    echo "Error: $failures owner prune(s) failed" >&2
    exit 1
  fi
}

# Run prune_contract_index for each target contract address in --targets-file,
# releasing the per-contract quota held by expired alerts.
cmd_prune_contracts() {
  local targets_file="" line target failures=0
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --targets-file) targets_file="${2:?--targets-file needs a value}"; shift 2 ;;
      *) echo "Unknown argument: $1" >&2; exit 1 ;;
    esac
  done
  [[ -n "$targets_file" ]] || { echo "Error: --targets-file required" >&2; exit 1; }
  require_env ALERT_REGISTRY_ID

  while read -r line || [[ -n "$line" ]]; do
    target=$(trim "$line")
    if [[ -z "$target" || "$target" == \#* ]]; then
      continue
    fi
    echo "==> prune_contract_index: $target"
    if ! invoke "$ALERT_REGISTRY_ID" prune_contract_index --target "$target"; then
      echo "==> FAILED prune_contract_index $target" >&2
      failures=$((failures + 1))
    fi
  done < "$targets_file"

  if [[ $failures -gt 0 ]]; then
    echo "Error: $failures contract prune(s) failed" >&2
    exit 1
  fi
}

# Rebuild the alert ID, owner and target lists from AlertRegistry events. The
# files are written to --state-dir, which also stores the last processed ledger,
# so each run only reads new events. Gated deployments hide owner and target
# from events; see scripts/keeper_sync.py and docs/keeper-guide.md.
cmd_sync() {
  local state_dir="" start_ledger=""
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --state-dir)    state_dir="${2:?--state-dir needs a value}";       shift 2 ;;
      --start-ledger) start_ledger="${2:?--start-ledger needs a value}"; shift 2 ;;
      *) echo "Unknown argument: $1" >&2; exit 1 ;;
    esac
  done
  [[ -n "$state_dir" ]] || { echo "Error: --state-dir required" >&2; exit 1; }
  require_env ALERT_REGISTRY_ID

  local args=(--rpc-url "$RPC_URL" --contract-id "$ALERT_REGISTRY_ID" --state-dir "$state_dir")
  [[ -n "$start_ledger" ]] && args+=(--start-ledger "$start_ledger")
  python3 "$(dirname "${BASH_SOURCE[0]}")/keeper_sync.py" "${args[@]}"
}

# Bump the WatcherInfo/WatcherScope TTL for every address in
# --watchers-file (one per line, # comments allowed), chunking into groups
# of 100 (WatcherRegistry::MAX_PAGE_SIZE) since bump_watcher_ttl rejects an
# oversized batch outright rather than truncating it.
cmd_watchers() {
  local watchers_file="" watcher failures=0
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --watchers-file) watchers_file="${2:?--watchers-file needs a value}"; shift 2 ;;
      *) echo "Unknown argument: $1" >&2; exit 1 ;;
    esac
  done
  [[ -n "$watchers_file" ]] || { echo "Error: --watchers-file required" >&2; exit 1; }
  require_env WATCHER_REGISTRY_ID

  local chunk=() chunk_num=0
  flush_chunk() {
    [[ ${#chunk[@]} -eq 0 ]] && return 0
    chunk_num=$((chunk_num + 1))
    local json="[" i
    for i in "${!chunk[@]}"; do
      [[ $i -gt 0 ]] && json+=","
      json+="\"${chunk[$i]}\""
    done
    json+="]"
    echo "==> bump_watcher_ttl: chunk $chunk_num (${#chunk[@]} watcher(s))"
    if ! invoke "$WATCHER_REGISTRY_ID" bump_watcher_ttl --watchers "$json" >/dev/null; then
      echo "==> FAILED bump_watcher_ttl chunk $chunk_num" >&2
      failures=$((failures + 1))
    fi
    chunk=()
  }

  while read -r watcher; do
    if [[ -z "$watcher" || "$watcher" == \#* ]]; then
      continue
    fi
    chunk+=("$watcher")
    if [[ ${#chunk[@]} -ge 100 ]]; then
      flush_chunk
    fi
  done < "$watchers_file"
  flush_chunk

  if [[ $failures -gt 0 ]]; then
    echo "Error: $failures bump_watcher_ttl chunk(s) failed" >&2
    exit 1
  fi
}

case "${1:-}" in
  instance) shift; cmd_instance "$@" ;;
  alerts)   shift; cmd_alerts "$@" ;;
  prune)    shift; cmd_prune "$@" ;;
  prune-contracts) shift; cmd_prune_contracts "$@" ;;
  sync)     shift; cmd_sync "$@" ;;
  watchers) shift; cmd_watchers "$@" ;;
  *)
    sed -n '2,16p' "$0" >&2
    exit 1
    ;;
esac
