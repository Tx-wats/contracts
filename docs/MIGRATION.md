# Migration Path Off Deprecated Getters

This page lists every function currently marked `#[deprecated]` (or
documented as deprecated) in `alert-registry` and `watcher-registry`, what to
call instead, and how the replacement differs in behavior or shape. Use it
before the `v0.4.0` removals land.

## `alert-registry`

| Deprecated | Since | Removal | Replacement | Notes |
|---|---|---|---|---|
| `get_alerts_for_contract(querier, target_contract)` | 0.2.0 | 0.4.0 | `get_contract_alerts_paginated(querier, target_contract, cursor, limit)` (#384) | Returns one page plus a cursor instead of the full `Vec<AlertConfig>`. Callers that read everything in one shot must now loop until the cursor is exhausted. |
| `get_active_alerts_for_contract(querier, target_contract)` | 0.2.0 | 0.4.0 | `get_active_contract_alerts_paged(querier, target_contract, cursor, limit)` (#384) | Same page/cursor change as above, with the active-only filter preserved. |
| `get_alerts_by_owner(querier, owner)` | 0.2.0 | 0.4.0 | `get_alerts_by_owner_paginated(querier, owner, cursor, limit)` (#384) | Same page/cursor change. |
| `get_alert_active_flag(querier, config_id)` | 0.3.0 | — (no removal version documented) | `get_alert_active(querier, config_id)` | Not a pagination change: `get_alert_active_flag` returns the raw stored `active` flag only; `get_alert_active` additionally folds in suspension, snooze, and expiry. These can disagree for the same alert — prefer `get_alert_active` unless you specifically need the raw flag. |

`get_active_alert_count(owner)` is **not included above**: although it still
carries `#[deprecated]` attributes in the source referring to an "unbounded
scan", its current implementation reads a maintained `OwnerActiveCount`
counter and is O(1) (#385) — the deprecation notice is stale. See
"Discovered gaps" below.

## `watcher-registry`

| Deprecated | Since | Scheduled removal | Replacement | Notes |
|---|---|---|---|---|
| `is_authorized(watcher)` | 0.2.0 (per `CHANGELOG.md`) | 0.3.0 (per `CHANGELOG.md`) | `is_watcher_authorized(watcher)` | Pure rename, identical signature and behavior — `is_authorized` is a one-line forwarding call to `is_watcher_authorized` today. Drop-in replacement. |

## Documented-deprecated, not removal-scheduled

`initialize(admin)` on both `alert-registry` and `watcher-registry` is
described in the root `README.md` as "deprecated (removal in v0.3.0)" for
deployments that use the `__constructor` path (the constructor already sets
the admin at deploy time, so calling `initialize` afterward only ever returns
`AlreadyInitialized`). It is kept solely for contracts deployed before
`__constructor` existed. There is no drop-in replacement to call instead —
new deployments simply don't need to call it.

## Discovered gaps (not fixed here — out of scope for this change)

- `watcher-registry::is_authorized` and both contracts' `initialize` are
  documented as deprecated (in `CHANGELOG.md` and `README.md` respectively)
  but carry no `#[deprecated]` attribute, so neither the compiler nor
  `cargo doc` surfaces a warning for callers. Adding the attribute to
  `is_authorized` would also require auditing/annotating its one existing
  test call site (`test_is_authorized_deprecated_alias`) to avoid tripping
  `cargo clippy -- -D warnings` in CI; that's a source change beyond this
  documentation pass and is left for a follow-up.
- `alert-registry::get_active_alert_count` carries two separate, mutually
  contradictory `#[deprecated]` attributes (`since = "0.3.0"` and
  `since = "0.2.0"`, with different `note`s) stacked on the same function,
  alongside doc comments that repeat the same claims twice with conflicting
  version numbers. The function's real implementation is already O(1) and
  does not match either deprecation note's "unbounded scan" description.
  This looks like leftover content from a merge and needs a source fix, not
  a documentation one — left untouched here.

## Test migration

Every existing test call site for the four genuinely-deprecated
`alert-registry` getters above (across `src/tests.rs`,
`src/regression_tests.rs`, and
`contracts/integration-tests/tests/cross_contract.rs`) was reviewed. All of
them are dedicated tests of the deprecated getter's *own* behavior —
watcher-gating rejection, pagination-equivalent filtering, active/inactive
state, or regression coverage for a specific past bug in that exact
function — not incidental plumbing that happens to call a deprecated getter
while testing something else. Per this issue's own exception for "dedicated
compatibility tests," none of them were moved to the paginated
replacements, since the paginated functions have a different signature and
return shape and migrating these tests would mean testing different
functions, not exercising a drop-in replacement for the same assertions.
