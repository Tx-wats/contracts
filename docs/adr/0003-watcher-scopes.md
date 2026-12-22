# ADR 0003: Watcher Scopes and Their Enforcement Point

## Status

Accepted

## Context

`WatcherRegistry` stores an optional scope per watcher
(`DataKey::WatcherScope`, set with `set_watcher_scope`) and exposes
`is_watcher_authorized_for(watcher, target)`. Originally an empty or absent
scope meant the watcher was unrestricted, so removing the last target from a
restricted watcher silently granted it access to every target, and there was
no way to restrict a watcher to no targets. `AlertRegistry`, however, only calls
`is_watcher_authorized(querier)` in `assert_watcher_if_configured`, so scopes
are not enforced anywhere yet.

Open questions:

1. Check the target once per call, or filter every returned alert?
2. What does a cross-contract call per result cost?
3. How do unscoped watchers interact with list calls that span many targets?

## Decision

### Enforcement point: per-call target check in AlertRegistry

Enforcement lives in `AlertRegistry`, the contract that serves the data.
`WatcherRegistry` remains the source of truth for scopes and only answers
`is_watcher_authorized_for`.

- Getters keyed by a single target contract (for example
  `get_active_contract_alerts_paginated`, `get_active_contract_alerts_paged`,
  `get_active_alerts_for_contract`) make **one** cross-contract call,
  `is_watcher_authorized_for(querier, target_contract)`, in place of
  `is_watcher_authorized(querier)`, and fail with `NotAWatcher` if it returns
  `false`.
- Getters keyed by a single alert ID (`get_alert`, `get_alert_active`, …) load
  the record and run the same check against its `target_contract`.

### No per-result filtering

We reject filtering each result through its own cross-contract call. Each call
costs a contract invocation plus storage reads in `WatcherRegistry`; on a page
of N alerts that is N extra invocations, which quickly hits Soroban
per-transaction CPU and read limits and makes page cost depend on data rather
than on the page size.

### Multi-target and owner-keyed list calls

Calls whose results can span several targets (owner-indexed or global lists)
are allowed only for **unscoped** watchers. A scoped watcher calling them gets
`NotAWatcher`; it must use the per-target getters for each target in its
scope. This keeps the check to one cross-contract call per request.

### Three scope states

A watcher's scope is one of three states, and they are stored distinctly:

| State | Storage | `get_watcher_scope` | `is_watcher_authorized_for` |
|---|---|---|---|
| Unrestricted | no `WatcherScope`, no `WatcherScopeNone` | `None` | `true` for every target |
| Restricted to targets | `WatcherScope(addr)` holds a non-empty `Vec` | `Some(targets)` | `true` only for listed targets |
| Restricted to none | `WatcherScopeNone(addr)` marker; no `WatcherScope` | `Some(empty)` | `false` for every target |

- `set_watcher_scope` with a non-empty list writes the first state.
- `set_watcher_scope` with an empty list writes the third state. Removing the
  last target therefore never widens access.
- `clear_watcher_scope` removes both entries and returns the watcher to the
  first state. It is the only path back to unrestricted.
- `remove_watcher`, `clear_watchers_batch` and `clear_all_watchers` delete both
  entries, so a re-registered address starts unrestricted.

### Migration of stored scopes

No data rewrite is required, and the schema version does not change:

- Existing non-empty `WatcherScope` entries keep their meaning. They were
  written in persistent storage but read and deleted from instance storage,
  so the fix also makes existing scopes readable and enforced.
- Existing empty `WatcherScope` entries remain **unrestricted**. The loader
  treats an empty vector as the legacy unrestricted encoding, so no watcher is
  silently locked out on upgrade.
- Because the old code cannot tell an intentional clear from an emptied scope,
  a watcher whose last target was removed before this change is already
  unrestricted. Operators must review those watchers and re-apply
  `set_watcher_scope` with an empty list if they should be restricted to none.
- The `WatcherScopeNone` key is additive. Its encoding is new, so the
  `DataKey` layout change is append-only.

### Unscoped watchers

An unrestricted watcher passes every check, matching the `is_watcher_authorized_for`
semantics. Existing deployments see no behaviour change for watchers that were
never scoped.

## Consequences

- Each gated read costs at most one cross-contract call, as today.
- Scoped watchers need one call per target they watch.
- Revoking all access is done with `set_watcher_scope(empty)`. Unregistering
  the watcher is still the strongest revocation.
- Enforcement is a follow-up change in `AlertRegistry` (Issue 61); this ADR
  is the reference for that work.
