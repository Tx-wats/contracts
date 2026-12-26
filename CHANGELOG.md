# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Fixed — alert-registry tag queries honor watcher-gating (#727)

- **Gated tag reads.** `get_alert_tags`, `get_alert_ids_by_tag` and `get_alert_ids_by_tag_paginated`
  now take a `querier` and call the watcher check, so once a `WatcherRegistry` is configured only
  registered watchers can enumerate tagged alerts. Non-watchers get `NotAWatcher`. These reads now
  return `Result`. Their signatures changed, so update callers to pass `querier` first.

### Fixed — alert-registry per-target alert quota exhaustion (#731)

- **Per-owner-per-target cap.** An owner may hold at most `MAX_ALERTS_PER_OWNER_PER_CONTRACT` (32)
  alerts against one target contract. `register_alert`, `update_target_contract` and
  `accept_alert_transfer` fail with the new `OwnerContractLimitExceeded` (43) once the cap is
  reached, so one account can no longer use up a target's shared per-contract quota or fill its
  `ContractIndex`. Tracked by `DataKey::OwnerContractCount(owner, target)`; expired alerts release
  their slot when pruned. Existing alerts written before this change are not counted until they
  are removed or retargeted, so an owner may briefly exceed the cap on upgraded deployments.
  `MAX_INDEX_ENTRIES` and the admin-set per-contract limit are unchanged.

### Removed — dead `watcher-gating` Cargo feature (alert-registry)

- `alert-registry`'s `watcher-gating` feature (and the optional `watcher-registry`
  main dependency it enabled) never actually gated anything: no non-test code was
  `#[cfg(feature = "watcher-gating")]`-guarded. The real watcher-gating behavior
  (`set_watcher_registry` / `assert_watcher_if_configured`) is always compiled in
  and talks to `WatcherRegistry` purely through a local `#[contractclient]` trait
  over its stored contract address, with no Rust-level dependency on the
  `watcher-registry` crate at runtime. `watcher-registry` remains a dev-dependency
  for integration tests, unaffected by this removal.

### Changed — CI deployment workflows

- **Mainnet deploys support multiple watchers.** `deploy-mainnet.yml` reads the
  `MAINNET_WATCHER_ADDRESSES` repository variable (entries may be separated by
  newlines, commas and/or whitespace), validates each entry as a Stellar account
  address and forwards it as a repeated `--watcher` argument, and passes
  `MAINNET_RPC_URL` from secrets; the legacy `MAINNET_WATCHER_ADDRESS` variable
  still works as a fallback, and `scripts/lib/common.sh` rejects malformed
  `--watcher` values. (issue #792)
- **Testnet deploys no longer derive the watcher from the deployer identity.**
  A missing `TESTNET_DEPLOYER_SECRET` now provisions an ephemeral deployer
  identity explicitly instead of leaving the watcher argument empty, and the
  duplicated `run:` keys in the deploy step are gone. (issue #793)
- **Admin and watcher roles are separate in deploys.** Testnet and e2e deploys
  register watchers from a dedicated `TESTNET_WATCHER_ADDRESSES` variable or a
  generated watcher identity rather than the deployer/admin address, and the
  deployment guide documents both roles. (issue #794)
- **The main smoke check runs with `--locked`**, matching the dependency graph
  that PR CI resolves. (issue #795)

### Changed — alert-registry

- **`confirm_webhook` requires `expected_hash` (#746).** The caller passes the staged
  hash it reviewed. If a re-proposal replaced it first, the call fails with the new
  `WebhookHashMismatch` (38) and nothing is promoted. This is a breaking change to the
  `confirm_webhook` signature.

### Fixed — watcher scopes no longer widen when emptied (#754)

- `set_watcher_scope` with an empty list now restricts the watcher to **no** targets (`DataKey::WatcherScopeNone`). Previously it cleared the scope, so removing the last target granted global access.
- New `clear_watcher_scope(admin, watcher)` is the only way to return a watcher to unrestricted access. It emits `("watcher", "unscoped")`.
- `get_watcher_scope` returns `Option<Vec<Address>>`: `None` is unrestricted, `Some(empty)` is restricted to none.
- Scope reads and deletes now use persistent storage, matching writes. Previously they used instance storage, so stored scopes were never read back.
- No data rewrite is needed. Legacy empty `WatcherScope` entries remain unrestricted. Watchers whose scope was emptied before this release must be re-scoped if they should be restricted to none. See `docs/adr/0003-watcher-scopes.md`.

### Changed — admin suspension and removal take a reason code (#738)

- **Breaking:** `deactivate_alert_by_admin(admin, config_id, reason)` and
  `remove_alert_by_admin(admin, config_id, reason)` take a `reason: u32` in
  `1..=MAX_ADMIN_REASON_CODE` (4): `1` spam, `2` abuse, `3` policy violation,
  `4` other. Anything else returns the new `InvalidAdminReason` (41).
- `alert.admin_off` data is now `(id, admin, reason)`. Admin removal additionally
  emits `alert.admin_rm` with `(id, admin, reason)`, after the unchanged `alert.remove`.
- `AlertStatus` has a new `suspension_reason: Option<u32>` field. It is `None` for
  suspensions made before this change. Unlocking clears it.

### Changed — webhook rotation events carry the hash (#745)

- `alert.webhook`, `alert.wh_prop` and `alert.wh_conf` now lead with a schema
  version. Ungated deployments include the webhook hash (new live hash, or the
  staged hash for `wh_prop`), so indexers need not re-read the alert. Gated
  deployments omit the hash, which watcher-gating keeps private (#585).
- `EVENT_SCHEMA_VERSION` is bumped from `3` to `4`.

### Added — paginated tag lookup (#730)

- `get_alert_ids_by_tag_paginated(owner, tag, offset, limit)` returns one page of the alert IDs `owner` has tagged with `tag`. `limit` is clamped to `MAX_PAGE_SIZE` (100).
- **Deprecated:** `get_alert_ids_by_tag` returns the whole tag index in one value. It still works and is scheduled for removal in `0.4.0`; migrate to the paginated form.

### Changed — alert TTL extension allowed while paused (#734)

- `bump_alert`, `renew_alert_ttl` and `renew_alert_ttl_for` no longer return
  `Paused`. They change only storage TTLs, so an incident pause longer than
  `DEFAULT_TTL` (~24 hours) no longer archives alerts that keep being bumped.
  All other mutators remain blocked while paused.

### Fixed — alert-registry error-code collisions

### Changed — alert-registry expiry reads are gated

- **`get_alert_expiry` and `is_alert_expired` now take a `querier` argument** and,
  when a `WatcherRegistry` is configured, reject non-watchers with `NotAWatcher`, the
  same as `get_alert_status`, which reports the same expiry. `is_alert_expired` now
  returns `Result<bool, ContractError>` and `get_alert_expiry` returns
  `Result<Option<u32>, ContractError>`. Callers must pass a `querier`. The per-owner
  and per-contract counts stay public; see "Read access policy" in `docs/alert-registry.md`.

### Fixed — alert-registry shared tag index griefing

- **Tag index scoped per owner.** `DataKey::TagIndex` is keyed by `(owner, tag)` and
  capped at `MAX_INDEX_ENTRIES`, so one owner filling a common tag can no longer make
  `set_alert_tags` fail for everyone else. `get_alert_ids_by_tag` now takes an `owner`
  argument. Legacy global entries are not read; owners re-apply tags to rebuild them.

- `ContractError` codes that collided are reassigned: `AdminTransferExpired` 24 → 34, `NotAGuardian` 24 → 35, `TooManyTags` 30 → 36. `NotGuardian` keeps 24 and `RevisionMismatch` keeps 30.

  Note: this entry describes a fix that is not actually present in the current `alert-registry` source — `AdminTransferExpired`, `NotAGuardian` and `TooManyTags` are each still declared twice with colliding discriminants (#761/#760 found this incidentally; it is unrelated to and not fixed by either issue).

### Changed — BREAKING (watcher-registry, alert-registry)

- **(#760)** `WatcherRegistry::get_guardian` now returns `Option<Address>` instead of `Result<Address, ContractError>`. The `GuardianNotSet` error variant is removed; callers that matched on it should check for `None` instead. `AlertRegistry::get_guardian` is unchanged — it already returned `Option<Address>`, so both contracts now agree.
- **(#761)** `AlertRegistry::set_guardian` now takes `guardian: Option<Address>` instead of a required `Address`, matching `WatcherRegistry::set_guardian`'s existing shape. `AlertRegistry::clear_guardian` is deprecated in favor of `set_guardian(admin, None)`; it is kept as a thin forwarding alias for now.
- **(#761)** Removed a second, duplicate definition of `set_guardian`/`get_guardian`/`clear_guardian` in `AlertRegistry` that had been accidentally copy-pasted alongside the watcher-gating feature additions. The crate did not compile with both copies present; this is why the duplication itself was not caught earlier.

### Changed — alert-registry label validation (#739)

- Alert labels must now be printable ASCII (`0x20..=0x7E`), the same character set
  tags already enforce. `register_alert`, `batch_register_alert` and `update_label`
  reject anything else with the new `InvalidLabel` (code 42). Labels containing
  control characters or non-ASCII text, which were previously accepted, are now
  refused; clients must sanitize them before calling.

### Added

- **(#762)** `WatcherRegistry`'s `("admin", "execute")` event now also carries the original proposer's address and the executed `AdminAction`, so auditors no longer need to separately correlate it with the earlier `("admin", "queue")` proposal event to know who queued it.
- **(#763)** `WatcherRegistry` gained an opt-in two-person execution rule: `AdminAction::SetRequireDifferentExecutor(bool)`, toggled only through the timelock, makes `execute_admin_action` reject a caller who is the same admin that proposed the queued action (`ContractError::SameProposerExecutor`). Enabling it while fewer than two admins exist is rejected with `ContractError::RequiresSecondAdmin`; disabling it is always allowed, including by the same admin who proposed the disable, so a sole remaining admin can never be permanently locked out. New getter: `get_require_different_executor`.

- **Bulk webhook rotation (#743).** `batch_propose_webhook(caller, rotations)` stages up to
  `MAX_WEBHOOK_ROTATIONS_PER_CALL` (50) webhook hashes in one call, and
  `batch_confirm_webhook(caller, rotations)` promotes them. Each entry is `WebhookRotationInput
  { config_id, webhook_hash }`, and each entry is checked exactly as `propose_webhook` /
  `confirm_webhook` check it, including the `expected_hash` match on confirmation. The batch is
  atomic: one failing entry rolls back the whole call. Oversized batches fail with the new
  `TooManyWebhookRotations` (39).
- **Per-owner alert limit overrides (#749).** `set_owner_alert_limit(admin, owner, limit)`
  overrides the global per-owner limit for one owner, so a large integrator can be
  raised without raising the limit for everyone. `0` makes that owner unlimited.
  `clear_owner_alert_limit(admin, owner)` removes the override, and
  `get_owner_alert_limit_override(owner)` reads it. Registration and incoming alert
  transfers both honour the override. Both setters emit `admin.ownerlim`.
- **Index cap.** `OwnerIndex` and `ContractIndex` entries are capped at
  `MAX_INDEX_ENTRIES` (4,096) IDs so each single `Vec<u64>` stays under the
  ledger entry size limit. Registrations, transfers and retargets past the cap
  fail with the new `ContractError::IndexFull` (code 40).
- **Bulk activate/deactivate by tag (#742).** `set_alerts_active_by_tag(caller, tag, active, cursor)` toggles the caller's alerts that carry `tag`, examining at most `MAX_TAG_TOGGLES_PER_CALL` (50) index entries per call. It returns the cursor for the next call; a value at or beyond `get_alert_ids_by_tag(caller, tag).len()` means the walk is done. Only the caller's alerts are touched, and admin-suspended alerts are not reactivated.
- **Alert tags.** `set_alert_tags(caller, config_id, tags)` lets the owner attach
  up to `MAX_TAGS_PER_ALERT` (8) tags to an alert, each 1 to `MAX_TAG_LEN` (32)
  bytes. `get_alert_tags(config_id)` returns them, or an empty vec if none were set.
- **Alert snooze.** `snooze_alert(caller, config_id, until_ledger)` (owner only)
  hides an alert from the active-filtered getters until `until_ledger`, without
  changing its stored `active` flag. A ledger at or before the current one clears
  the snooze early.
- **Alert expiry.** `set_alert_expiry(caller, config_id, active_until_ledger)`
  (owner only; `None` clears it) makes an alert count as inactive from that ledger
  onward, in the active getters and sync results. `get_alert_expiry` and
  `is_alert_expired` report it. This is separate from storage TTL, which archives
  a record rather than deactivating it.
- **Guardian role.** The admin sets or clears a guardian with `set_guardian` and
  `clear_guardian`, and reads it with `get_guardian`. The guardian may call `pause`
  but never `unpause` or any other admin function. Callers that are neither admin
  nor guardian get `NotAGuardian` from `pause`.
- **Schema migration.** `migrate(caller, from, to, cursor)` (admin only) moves the
  stored schema version from `from` to `to` in resumable steps of up to 50 alert
  IDs. Call it again with the returned cursor until the version is committed, which
  happens once the cursor reaches the alert count. `get_schema_version` reads the
  current version (`CURRENT_SCHEMA_VERSION`, 1). The step does not rewrite any
  records yet.
- **Watcher scopes (`WatcherRegistry`).** `set_watcher_scope(admin, watcher, scope)`
  restricts a watcher to a list of target contracts; an empty list, the default,
  means unrestricted. `is_watcher_authorized_for(watcher, target)` applies the
  scope and `set_watcher_scope` emits `watcher.scope`.

### Changed — npm package names

- **TypeScript bindings renamed to `@tx-wats/<contract>-bindings`.** The scope now matches the GitHub org (`Tx-wats`) and both packages share the `-bindings` suffix: `@tx-wat/alert-registry-bindings` → `@tx-wats/alert-registry-bindings`, and `@tx-wat/watcher-registry` → `@tx-wats/watcher-registry-bindings`. The 0.1.0 release recorded `@tx-wat/alert-registry-bindings` as published to npm, so consumers must update their package name and imports.

### Changed — BREAKING (alert-registry)

- **Alert ownership transfers now require the recipient's acceptance.**
  `transfer_alert_ownership` let an owner push alerts onto any address, which a
  griefer could use to fill a victim's per-owner quota and pollute their alert
  list. It is replaced by `propose_alert_transfer` (owner) and
  `accept_alert_transfer` (recipient signs), plus `reject_alert_transfer`,
  `cancel_alert_transfer` and `get_pending_alert_transfer`. Proposals expire
  after `ALERT_TRANSFER_EXPIRY_LEDGERS` (≈ 7 days) and are cleared when the alert
  is removed or retargeted. New errors: `NoPendingTransfer` (16),
  `TransferExpired` (19), `InvalidTransferRecipient` (20). (issue #201)

### Deprecated

- **`WatcherRegistry::is_authorized` alias deprecated**: Deprecated in rustdoc, bindings, and documentation with scheduled removal in `v0.3.0`. Callers and examples have migrated to `is_watcher_authorized` (#252).
### Changed — BREAKING (alert-registry 0.2.0)

- **`webhook_hash` is now `BytesN<32>` instead of a 64-character hex
  `String`.** A SHA-256 digest is 32 bytes; the hex string doubled the storage
  rent of every alert and needed a runtime length check. `AlertConfig`
  (`webhook_hash`, `pending_webhook_hash`), `AlertInput`, and the
  `register_alert` / `update_webhook` / `propose_webhook` entry points all take
  `BytesN<32>`, and the length validation is removed because the type
  guarantees it. `ContractError::InvalidWebhookHash` (6) is still returned for the
  all-zero digest by `register_alert`, `update_webhook` and `propose_webhook`,
  since it is never the SHA-256 of a URL. Wrong lengths can no longer occur. This is an ABI and storage-layout
  change: the contract version (`contractmeta` and crate) and the
  `@tx-wat/alert-registry-bindings` package are bumped to 0.2.0, and alerts
  stored by 0.1.0 cannot be read by 0.2.0 (testnet-only deployment; re-register
  after upgrading). The `stellar contract invoke` CLI still accepts the
  64-character hex digest for a `BytesN<32>` argument. (issue #214)

### Fixed — alert-registry

- **Pause enforcement was inconsistent.** `set_per_contract_alert_limit`,
  `set_global_alert_limit`, `clear_watcher_registry`,
  `deactivate_alert_by_admin`, `batch_remove_alert`, `reject_alert_transfer`,
  `cancel_alert_transfer` and `prune_expired_alerts` (now
  `Result<u32, ContractError>`) returned success while paused; they now return
  `Paused`, and `set_watcher_registry` checks pause before probing the registry.
  `pause`, `unpause`, `initialize` and `upgrade` are documented exemptions. A
  table-driven test calls every mutator while paused. (issue #203)
- **Owners could instantly undo `deactivate_alert_by_admin`.** An admin
  deactivation is now also a suspension (`DataKey::AdminSuspended`): the owner
  cannot reactivate the alert (`AlertSuspended`, 21) until an admin calls the
  new `unlock_alert_by_admin`. The suspension survives ownership transfer and
  is cleared when the alert is removed; `is_alert_suspended` reports it.
  (issue #202)
- **Ownership transfers bypassed the recipient's per-owner limit.** Accepting
  a transfer pushed the alert into the recipient's index without checking the
  limit, so colluding accounts could pile any number of alerts onto one owner.
  `accept_alert_transfer` now enforces the recipient's limit
  (`OwnerAlertLimitExceeded`). (issue #200)
- **`update_target_contract` bypassed the per-contract alert limit.** Alerts
  registered against throwaway targets could all be retargeted at one
  contract. Retargeting now checks the new target's limit like
  `register_alert` does (`ContractAlertLimitExceeded`). (issue #199)
- **Expired alerts permanently consumed the owner's quota.** An alert whose
  record expired (instead of being removed) stayed in the owner index and live
  counter, still counted by the per-owner limit, and could not be removed
  (`AlertNotFound`), eventually locking the owner out of `register_alert`.
  `register_alert` now prunes expired IDs when the owner is at the limit, a
  permissionless `prune_expired_alerts(owner)` does the same on demand, and
  `remove_alert` cleans up an expired record in the caller's own index.
  (issue #209)
- **`AlertActive` TTL refresh.** The code fix landed with #213
  (`persist_alert` rewrites and extends the flag on every mutation). A
  ledger-advancement regression test now edits an alert repeatedly while the
  ledger moves past `DEFAULT_TTL` and checks the flag stays live and
  `get_alert_active` / `get_active_alert_count` stay correct. (issue #208)
- **Owner live-counter TTL refresh.** The code fix landed with the
  `persist_alert` / `touch_alert` refactor (#213), which extends the per-owner
  counter on every mutation, `bump_alert` and `renew_alert_ttl`. A
  ledger-advancement regression test now keeps an alert alive across several
  TTL periods with keep-alive calls only and checks the counter never lapses
  and the per-owner limit still holds. (issue #207)
- **Ad-hoc `symbol_short!` instance keys consolidated.** The seven instance keys
  (`ADMIN`, `NEXT_ID`, `PAUSED`, `LIMIT`, `CLIMIT`, `GLIMIT`, `WATCHREG`) are now
  constants in `alert_registry::instance_key`, so a mistyped key no longer
  compiles. The symbol values are byte-identical, so existing deployments need
  no migration (they are not `DataKey` variants, whose encoding would differ).
  (issue #211)
- **Index TTL refresh in `deactivate_alert_by_admin`, `update_target_contract`
  and `transfer_alert_ownership`.** The code fix landed with the
  `persist_alert` / `touch_alert` refactor (#213); a regression test now also
  covers the indexes an alert is moved *out of* (the old owner's index and
  live counter, and the old target's contract index). (issue #210)
- **AlertRegistry never extended its instance storage TTL.** The admin, ID
  counter, limits, pause flag and watcher registry address all live in the
  instance entry, so an idle deployment could archive it and make every alert
  unreachable. The instance is now extended to `INSTANCE_BUMP_AMOUNT` on every
  instance write (`next_id` and all admin setters), and a permissionless
  `bump_instance_ttl` is available for keepers, mirroring `WatcherRegistry`.
  Covered by ledger-advancement tests. (issue #206)
- **`deactivate_all_alerts` silently returned `0` when paused.** Callers could
  not tell a paused contract from an owner with no active alerts. It now
  returns `Result<u32, ContractError>` and fails with `Paused`, like every other
  mutator (the generated Rust client still unwraps to `u32`; use
  `try_deactivate_all_alerts` to observe the error). (issue #204)
- **`update_webhook` left a stale pending hash that later overwrote it.**
  `propose_webhook(B)` → `update_webhook(C)` → `confirm_webhook()` promoted the
  stale `B` over the direct update to `C`. `update_webhook` now clears
  `pending_webhook_hash`, so the later confirm returns `NoPendingWebhook`.
  (issue #216)
- **`DataKey::OwnerActiveCount` renamed to `OwnerLiveCount`.** The counter
  (and its `owner_active_count` helpers, now `owner_live_count`) counts
  non-removed alerts, deactivated ones included, which the old name
  contradicted. The rename changes the on-chain key encoding, so counters
  stored under the legacy key are migrated to the new key on first read and
  the legacy entry is deleted. (issue #212)
- **Duplicated TTL boilerplate replaced by `persist_alert` / `touch_alert`.**
  About fifteen mutators hand-copied their own `extend_ttl` calls, and every
  TTL bug so far was one copy drifting from the others. Mutators now write
  through `persist_alert` (config + `AlertActive`, then a full refresh), and
  `renew_alert_ttl` / `bump_alert` call `touch_alert`, which extends `Alert`,
  `AlertActive`, `OwnerIndex`, `OwnerLiveCount` and `ContractIndex` together.
  A regression test checks every mutator leaves all five entries at the full
  TTL. (issue #213)

### Fixed — bindings & docs

- **Published bindings baked a fake contract ID.** `publish-bindings.yml` passed
  a literal `CXXX…` placeholder to `stellar contract bindings typescript`, and
  `bindings/watcher-registry/src/index.ts` shipped the same placeholder for both
  networks, so the package README's own usage example was non-functional as
  published. CI now resolves the real address from `DEPLOYMENTS.md` via
  `scripts/deployment_address.py`, **fails the publish job loudly** if it is
  still a placeholder, overlays it into `src/index.ts`, and runs a post-publish
  smoke test that instantiates the client against the deployed testnet address.
  `networks.testnet.contractId` now holds the real testnet address;
  `networks.mainnet.contractId` is `""` until mainnet is deployed (issue #90).
  (issues #72, #73)
- **`docs/watcher-registry.md` documented typed errors as raw panics.** Each
  `**Panics:**` note is rewritten to describe the `Result<(), ContractError>` /
  `try_*` pattern, and a new **Errors** table lists all five `ContractError`
  variants with their discriminants. (issue #65)
- **`docs/events.md` did not explain `replace_watcher`'s dual event.** A single
  `replace_watcher` emits both `watcher.remove` and `watcher.replace` for the
  same `old_watcher`; this is now documented with a worked indexer
  de-duplication example. (issue #70)

### Fixed — correctness

- **`validate_rules` accepted duplicate rule descriptors.** `["rule:transfer",
  "rule:transfer"]` was stored silently, wasting storage and skewing
  rule-count-based limits. Duplicates are now rejected with
  `ContractError::DuplicateRule` in both `register_alert` and `update_alert`.

### Removed

- `docs/pr-get-alerts-by-owner-paginated.md` and `docs/pr-remove-watcher-not-registered.md` —
  removed stray per-PR change summaries in favor of durable reference documentation (#106).

### Documentation

- **`docs/watcher-registry.md` synced with the contract.** The stale single-admin
  `"ADMIN"` / `"WATCHERS"` storage table is replaced with the real `DataKey::Admins`
  (multi-admin `Vec<Address>`), `DataKey::Watchers`, and the previously undocumented
  `symbol_short!("W_CNT")` u32 counter. Added the missing `add_admin`, `remove_admin`,
  `replace_watcher`, `clear_all_watchers`, and `get_admins` function entries, each with
  its emitted-event topic/data shape, and corrected the `Result`-returning signatures
  that the doc still described as panicking (#63, #64, #68).
- **`docs/storage.md` WatcherRegistry keys** updated to `Admins` / `Watchers` / `W_CNT`
  to match, including the storage-tier summary row (#63).
- **`docs/events.md` intro banner** rewrote the stale "only `register_alert` and
  `remove_alert` emit; everything else is planned" note; the WatcherRegistry
  `admin.init` status and the `admin.add` / `admin.remove` / `watcher.replace` entries
  were already corrected in a prior fix. Audited every remaining status line against
  the contract source (#67).
- **Role policy documented.** `WatcherRegistry` now states in its rustdoc and in
  `docs/watcher-registry.md` that an address may hold both the admin and watcher roles,
  and that contract addresses are accepted for either role. Covered by
  `test_address_can_be_admin_and_watcher` and `test_contract_address_can_hold_roles` (#69).

## [0.1.0] - 2026-08-17

First release. This is the build deployed to Stellar testnet on 2026-08-17
(addresses in [`DEPLOYMENTS.md`](DEPLOYMENTS.md)); both contracts report it
through `contractmeta!(key = "Version", val = "0.1.0")`, and the npm bindings
are published as `0.1.0`.

### Fixed — build and test suite restored

The workspace did not compile and the test suite had never run. Both are now green.

- **`alert-registry` did not build at all.** `panic_with_error!` was used without
  being imported, and `register_alert` returned a bare `u64` from a function
  declared `-> Result<u64, ContractError>`. No WASM artifact could be produced
  from this repository before this change.
- **`Cargo.lock` was git-ignored** while the toolchain was pinned to Rust 1.85,
  so every clean checkout re-resolved dependencies and eventually picked crates
  requiring Rust 1.88 — failing before compilation began. The lockfile is now
  committed, the workspace declares `rust-version`, and the MSRV-aware resolver
  (`resolver = "3"`) keeps resolution inside the pinned toolchain.
- **CI built the whole workspace for `wasm32`**, which pulled `test-utils` in and
  force-enabled soroban-sdk's `testutils` (requires `std`) on a `no_std` target.
  WASM builds now target the two contract crates explicitly.
- All CI invocations use `--locked` so dependency drift fails loudly instead of
  silently changing what is built.
- The test suite compiles and passes for the first time: **169 tests**, plus
  `clippy -D warnings` and `cargo fmt --check` clean.

### Security

- **RUSTSEC-2026-0009 (`time`)** — the advisory scan could not run at all
  (cargo-audit needs rustc >= 1.88) and the patched `time` release needs the
  same, so the 1.85 pin made the advisory unfixable. The toolchain is bumped to
  1.90.0 with a declared MSRV of 1.88, `time` is updated to 0.3.55, and the
  audit runs as its own CI job on stable so it is never coupled to the
  contracts' MSRV again. The crate reaches the workspace only through
  `soroban-ledger-snapshot` (host/test tooling) and is not part of the deployed
  `wasm32` artifact.

### Fixed — correctness

- **`update_alert` silently discarded rule validation.** It called
  `validate_rules` and dropped the returned `Result`, so an alert could be
  updated with rule descriptors that `register_alert` rejects. Now propagated.
- **`update_webhook` accepted webhook hashes of any length**, while
  `register_alert` required exactly 64 characters. Both now enforce the same rule.
- **`replace_watcher` could drop the replacement watcher.** Corrected so the new
  address is always added when it was not already registered.
- `configs_paginated` could overflow on `offset + limit`; now saturating.
- `AlertRegistry::transfer_admin` emitted no event, leaving a change of control
  invisible on-chain. It now emits `("admin", "transfer")`.

### Added

- **`get_alerts_by_owner_paginated` and `get_contract_alerts_paginated`** — paginated
  retrieval of alert configs by owner address and contract-indexed lookups using a shared
  `configs_paginated` helper (#39).
- **`test_remove_watcher_not_registered`** — test verifying that calling `remove_watcher`
  on a never-registered address completes without error and leaves the watcher list unchanged (#59).
- **Two-phase webhook rotation** — `propose_webhook` stages a new hash in the new
  `AlertConfig::pending_webhook_hash` field without disturbing the live webhook;
  `confirm_webhook` promotes it and clears the pending slot, returning the new
  `ContractError::NoPendingWebhook` when no rotation is in progress. This
  behaviour was already specified in `docs/alert-registry.md` and covered by
  tests, but had never been implemented. Emits `alert.wh_prop` / `alert.wh_conf`.
- **`renew_alert_ttl`** — owner-authenticated TTL extension that leaves
  `updated_at` untouched, so renewing storage does not make an alert reappear in
  `get_alerts_modified_since` incremental syncs.
- **Feature A — `watcher.remove` event**: `WatcherRegistry::remove_watcher` now emits
  `(Symbol("watcher"), Symbol("remove"))` with `data = watcher: Address` **only when the
  watcher was actually present** (no-op removals are silent). Dependent systems such as
  `AlertRegistry` watcher-gating must subscribe to this event to revoke trust immediately.
  `clear_all_watchers` emits one event per removed watcher for the same reason.
- **Feature B — configurable TTL via `bump_alert`**: `AlertRegistry` now exposes
  `bump_alert(config_id, ttl)` which extends the TTL of an alert and its associated
  indexes up to `MAX_TTL` (535 680 ledgers ≈ 31 days). Values above the cap are silently
  clamped. No auth is required — any address (e.g. an off-chain keeper) may call it.
  Emits `(Symbol("alert"), Symbol("bump"))` with `data = (id: u64, effective_ttl: u32)`.
- `DEFAULT_TTL` constant (17 280 ledgers ≈ 24 hours) replaces the previous hardcoded
  100-ledger value across all `extend_ttl` calls in `alert-registry`.
- `MAX_TTL` constant (535 680 ledgers ≈ 31 days) as the protocol-enforced ceiling for
  caller-specified TTL values.
- `WatcherRegistry::is_authorized` alias for `is_watcher_authorized` (backwards compat).
- `WatcherRegistry::clear_all_watchers` bulk-deauthorizes all watchers in one admin call,
  emitting a `watcher.remove` event for each removed address.
- `alert.bump` event documented in `docs/events.md`.
- `watcher.remove` event marked ✅ implemented in `docs/events.md`.
- `docs/ttl.md` updated to document `DEFAULT_TTL`, `MAX_TTL`, and `bump_alert`.
- `get_watcher_count` function to WatcherRegistry for efficient watcher count queries (#21)
- TypeScript bindings for AlertRegistry published to npm as `@tx-wat/alert-registry-bindings` (#120)
- GitHub Actions workflow for automated npm publishing of TypeScript bindings
- `make bindings` target for local TypeScript binding generation
- Documentation for `get_watcher_count` in `docs/watcher-registry.md`
- Comprehensive README and usage examples for TypeScript bindings package
- `CHANGELOG.md` to track version history (#75)
- `SECURITY.md` with responsible disclosure policy (#76)
- `docs/ttl.md` documenting TTL values and their implications (#77)
- Inline rustdoc comments on all public and key private functions (#78)
- Expanded `.gitignore` to exclude build artifacts and test snapshots
- `bindings/watcher-registry` — TypeScript bindings package `@tx-wat/watcher-registry` generated via `stellar contract bindings typescript`
- `.github/workflows/publish-bindings.yml` — CI workflow that generates and publishes TypeScript bindings to npm on every GitHub release
- `docs/ecosystem-submission.md` — step-by-step guide for submitting to the Stellar Developer Tools ecosystem listing and the `stellar/soroban-examples` repository
- `contracts/watcher-registry/README.md` and `contracts/alert-registry/README.md` — per-contract READMEs required for the soroban-examples submission
- `AlertRegistry` contract: register, update, remove, and query alert configs on-chain
- `WatcherRegistry` contract: manage authorized watcher node addresses with admin controls
- Persistent storage with TTL extension on every write
- Owner-keyed and contract-keyed index lookups for alert configs
- Stellar CLI, JavaScript SDK, and Rust SDK usage examples in `README.md`
- Deployment addresses tracked in `DEPLOYMENTS.md`
- Function reference docs in `docs/alert-registry.md` and `docs/watcher-registry.md`
- Contribution guidelines in `CONTRIBUTING.md`

### Removed

- `contracts/alert-registry/src/{contract,storage,types}.rs` — 857 lines of a
  second, divergent `AlertRegistry` implementation that was never declared as a
  module and therefore compiled into nothing.
- Root-level `task1.md`, `task2.md` and `issue.md` scratch notes (the first two
  described work already shipped; the third contained the word "test").

### Fixed
- `WatcherRegistry::remove_watcher` no longer emits an event when the watcher address
  was not registered (previously always emitted regardless).
- `WatcherRegistry::get_watcher_count` now decrements correctly on removal.
- `AlertRegistry::remove_alert` body was missing in `lib.rs` (structural corruption);
  restored with correct `remove_alert_record` call.
- `AlertRegistry::remove_alert_by_admin` was missing from `lib.rs`; restored.
- `AlertRegistry::register_alert` had duplicated validation calls; deduplicated.
- `AlertRegistry::update_alert` now keeps `DataKey::AlertActive` in sync when `active`
  changes.
- `contract.rs` `#[contract]` / `#[contractimpl]` attributes removed to prevent
  duplicate Soroban client generation conflicting with `lib.rs`.
- All `extend_ttl(_, 100, 100)` calls replaced with `extend_ttl(_, DEFAULT_TTL, DEFAULT_TTL)`.
- `WatcherRegistry::decrement_watcher_count` is now correctly called on `remove_watcher`
  (previously the count only ever incremented — this was a bug fix).

[Unreleased]: https://github.com/Tx-wats/contracts/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/Tx-wats/contracts/releases/tag/v0.1.0
