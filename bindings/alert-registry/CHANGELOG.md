# Changelog — `@tx-wats/alert-registry-bindings`

All notable changes to the `@tx-wats/alert-registry-bindings` TypeScript package will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed — BREAKING
- **(#761)** `setGuardian({ admin, guardian })` now takes `guardian: string | null` instead of a required `string`, matching `@tx-wats/watcher-registry-bindings`' existing shape. `clearGuardian({ admin })` is deprecated in favor of `setGuardian({ admin, guardian: null })`.

### Added
- `ALERT_ERROR_CODES` and `decodeError(code)` exported from `src/errors.ts`, mapping the unambiguous `ContractError` discriminants to their variant names. Codes 24-28 and 34-36 are deliberately omitted: the contract's `ContractError` enum currently assigns several of those values to more than one variant name, a pre-existing bug. (#770)
- `decodeEvent(topics, data)` and per-event typed decoders exported from `src/events.ts`, covering every event the contract emits, including both the full and watcher-gated-redacted shapes of `alert.register`. (#771)
- `getNetwork(name)` exported from `src/index.ts`, rejecting the empty `mainnet` contractId/rpcUrl placeholder with a clear error instead of failing deep inside the SDK. (#769)
- `renewAlertTtlFor({ caller, config_id, ttl })` and `getPruneCursor({ owner })`; `bumpAlert` and `renewAlertTtlFor` can fail with `InvalidTtl` (error 26). (#372, #373, #374)
- `pruneExpiredAlerts({ owner })` now examines at most 50 index entries per call and resumes from a cursor; call again while `getPruneCursor` returns a value. (#374)
- `getPendingAdminTransfer()` and `RegistryConfiguration.pending_admin`. (#369)
- `acceptAdminTransfer` can now fail with `AdminTransferExpired` (error 24); admin transfer proposals expire after 120,960 ledgers. (#370)
- `acceptAdminTransfer` now emits `admin.transfer` with `(old_admin, new_admin)` and `cancelAdminTransfer` emits `admin.cancel` with `(admin,)`. (#367)
- Hand-maintained `src/index.ts` entry point with a `networks` map and an `exports` map, matching `@tx-wat/watcher-registry`. The package now resolves to `lib/index.js`; the generated client stays in `dist/`. The testnet contract ID comes from the generated bindings, which are built from the address in `DEPLOYMENTS.md`.
- `unlockAlertByAdmin({ admin, config_id })` and `isAlertSuspended({ config_id })`; `updateAlert` can now fail with `AlertSuspended`. (#202)
- `pruneExpiredAlerts({ owner })` — permissionless clean-up of expired alerts still counted against an owner's quota. (#209)

### Changed — BREAKING
- `getAlertsModifiedSinceLedger` and `getAlertsModifiedSinceLedgerWithSyncState` throw `FullResyncRequired` (error 37) for a non-zero `since_ledger` below `getMinSyncLedger()`, instead of silently omitting removals. Resync from `since_ledger = 0`. (#721)
- `pruneExpiredAlerts({ owner })` now returns `Result<u32>` and fails with `Paused` while the contract is paused. (#203)
- `transferAlertOwnership` is removed. Ownership transfers are now two-step:
  `proposeAlertTransfer({ caller, config_id, new_owner })` by the owner, then
  `acceptAlertTransfer({ new_owner, config_id })` signed by the recipient. Also
  added: `rejectAlertTransfer`, `cancelAlertTransfer` and
  `getPendingAlertTransfer`. (#201)
- `bumpInstanceTtl()` — permissionless keep-alive for the contract's instance entry. (#206)

### Changed — BREAKING
- `deactivateAllAlerts({ caller })` now resolves to `Result<u32>` instead of a
  bare `u32`: it fails with `Paused` while the contract is paused instead of
  returning `0`. (#204)

### Changed — BREAKING (0.2.0)
- `webhook_hash` / `new_webhook_hash` arguments and the `webhook_hash` /
  `pending_webhook_hash` fields of `AlertConfig` and `AlertInput` are now
  `Buffer` (contract type `BytesN<32>`: the 32 raw SHA-256 digest bytes)
  instead of a 64-character hex `string`. Pass
  `createHash('sha256').update(url).digest()` rather than its hex text. (#214)

### Added
- `getAlertIdsByOwner({ owner })` for fetching just the owner's alert IDs without the full configs.
- Type declarations and client methods for two-phase webhook rotation:
  - `proposeWebhook({ caller, id, new_webhook_hash })`
  - `confirmWebhook({ caller, id })`
- `renewAlertTtl({ caller, id })` for renewing alert TTL without altering modification timestamps.
- `bumpAlert({ id, ttl })` for permissionless keeper-based TTL bumping.
- `getAlertsModifiedSince({ since, offset, limit })` for paginated incremental alert synchronization.
- `getContractAlertsPaginated({ querier, target_contract, offset, limit })` and `getAlertsByOwnerPaginated({ querier, owner, offset, limit })`.
- `setGlobalAlertLimit({ admin, limit })` / `getGlobalAlertLimit()` — admin-settable ceiling on the total number of alerts ever registered.
- `setPerContractAlertLimit({ admin, limit })` / `getPerContractAlertLimit()` and `getActiveContractAlertCount({ target_contract })` — admin-settable ceiling on active alerts per target contract, symmetric to the existing per-owner limit.
- Vitest unit tests covering parameter encoding and method bindings.

### Changed
- **Breaking:** `getAlertsModifiedSince` now takes `offset` and `limit` in addition to `since`; a single call's scan cost is bounded by `limit` rather than the full registry size.
- **Breaking:** `getAlert({ querier, id })` and `getAlertActive({ querier, id })` now take a `querier` address and return a `Result`, matching the existing gating on `getAlertsForContract` / `getAlertsByOwner`. When a `WatcherRegistry` is configured, a non-watcher `querier` is rejected with `NotAWatcher`.
- **Breaking:** `getActiveAlertsForContract({ querier, target_contract })` now takes a `querier` address and returns a `Result` for the same reason — previously it was the only contract-scoped query left ungated.
- `getAdmin()` now surfaces `NotInitialized` as a typed contract error instead of an untyped panic, matching `WatcherRegistry`'s `getAdmin()` convention.
- `setWatcherRegistry({ admin, watcher_registry })` now probes the target contract and rejects a misconfigured address with `InvalidWatcherRegistry` at call time instead of leaving gating silently broken until the next read query.

## [0.1.0] - 2025-05-28

### Added
- Initial release of TypeScript bindings for the `AlertRegistry` Soroban contract.
- Client methods for `initialize`, `transferAdmin`, `setWatcherRegistry`, `getWatcherRegistry`, `isWatcherGatingEnabled`, `setPerOwnerAlertLimit`, `getPerOwnerAlertLimit`.
- Core alert lifecycle methods: `registerAlert`, `updateAlert`, `updateWebhook`, `updateLabel`, `updateTargetContract`, `deactivateAllAlerts`, `removeAlert`, `removeAlertByAdmin`.
- Query methods: `getAlert`, `getAlertActive`, `getAlertCount`, `getActiveAlertCount`, `getAlertsForContract`, `getActiveAlertsForContract`, `getAlertsByOwner`.
- Generated TypeScript interfaces and error mappings for `ContractError`.
- Peer dependency support for `@stellar/stellar-sdk` (>=12.0.0).

[Unreleased]: https://github.com/Tx-wat/stellar-txwatch-contracts/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/Tx-wat/stellar-txwatch-contracts/releases/tag/v0.1.0
