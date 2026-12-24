# Changelog — `@tx-wats/watcher-registry-bindings`

All notable changes to the `@tx-wats/watcher-registry-bindings` TypeScript package will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed — BREAKING
- **(#760)** The generated `getGuardian()` client method now resolves to `string | null` instead of throwing a `GuardianNotSet` contract error when no guardian is configured. The hand-maintained `GovernanceClient` interface and `getGuardian()`/`setGuardian()` wrappers in `src/index.ts` already declared this `string | null` shape (ahead of the real contract behavior); this change makes the real contract match what was already documented here.

### Changed
- Bumped the package version to `0.2.0` to match the `watcher-registry` contract crate's version, and added a CI check (`scripts/check-bindings-version.sh`) so the two can no longer drift apart silently. (#768)

### Added
- **(#762)** The `("admin", "execute")` event now also carries the original proposer's address and the executed action.
- **(#763)** `proposeAdminAction({ proposer, action: { tag: "SetRequireDifferentExecutor", values: [enable] } })` toggles an opt-in two-person execution rule (timelocked only); `getRequireDifferentExecutor()` reads it. Executing a queued action as the same admin who proposed it now fails with the new `SameProposerExecutor` error while the rule is enabled — except disabling the rule itself, which is always exempt so a sole remaining admin can't get locked out.
- `WATCHER_ERROR_CODES` and `decodeError(code)` exported from `src/errors.ts`, mapping the unambiguous `ContractError` discriminants (1-16) to their variant names. Codes 17+ are deliberately omitted: the contract's `ContractError` enum currently assigns value 18 to five different variant names, a pre-existing bug. (#770)
- `decodeEvent(topics, data)` and per-event typed decoders exported from `src/events.ts`, covering every event the contract emits. (#771)
- `getNetwork(name)` exported from `src/index.ts`, rejecting the empty `mainnet` contractId/rpcUrl placeholder with a clear error instead of failing deep inside the SDK. (#769)
- Client method and type definitions for `getWatcherCount()` returning total registered watchers count.
- Support for `clearAllWatchers({ admin })` to deauthorize all watchers in a single transaction.
- Support for `replaceWatcher({ admin, old_watcher, new_watcher })` atomic rotation.
- Dual ESM (`dist/index.mjs`) and CommonJS (`dist/index.js`) bundle exports.
- Vitest test harness for verifying contract binding signatures.

## [0.1.0] - 2025-05-28

### Added
- Initial release of TypeScript bindings for the `WatcherRegistry` Soroban contract.
- Multi-admin management methods: `initialize`, `addAdmin`, `removeAdmin`, `transferAdmin`, `getAdmins`, `getAdmin`.
- Watcher authorization methods: `registerWatcher`, `removeWatcher`, `isWatcherAuthorized`, `isAuthorized`, `getWatchers`.
- Complete TypeScript type declarations and error enum bindings for `ContractError`.
- Peer dependency support for `@stellar/stellar-sdk` (>=12.0.0).

[Unreleased]: https://github.com/Tx-wat/stellar-txwatch-contracts/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/Tx-wat/stellar-txwatch-contracts/releases/tag/v0.1.0
