# Agree on the alert expiry boundary (#712)

## Summary
`is_alert_expired` treated `until <= sequence` as expired while
`recount_owner_counters` counted the alert when `sequence <= expiry`, so the two
disagreed at the expiry ledger. Both now route through one helper.

## Changes
- `contracts/alert-registry/src/lib.rs`: added `alert_expired_at(expiry, ledger)`
  as the single source of truth; `is_alert_expired` and
  `recount_owner_counters` both call it. The expiry ledger is **exclusive** —
  the alert is active at `expiry - 1` and inactive at `expiry`.
- `contracts/alert-registry/src/tests.rs`: boundary test at `expiry - 1`,
  `expiry` and `expiry + 1` asserting both functions agree.

## Acceptance criteria
- [x] Both functions use one shared helper.
- [x] The inclusive/exclusive boundary is documented (expiry ledger exclusive).
- [x] Tests cover expiry - 1, expiry and expiry + 1.

## Validation
`cargo test -p alert-registry` was attempted locally. Compilation is blocked by pre-existing structural corruption in `alert-registry/src/lib.rs` and `watcher-registry/src/lib.rs` on the upstream default branch, unrelated to this change. The expiry helper and boundary tests are self-contained and should run once that upstream corruption is repaired.

closes #712
