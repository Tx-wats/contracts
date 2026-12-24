//! Committed CPU/memory cost baselines for `WatcherRegistry`'s core
//! entrypoints (#785).
//!
//! See `alert-registry/src/cost_baselines.rs` for the full explanation of
//! this pattern — the two crates share it. In short: each constant here is
//! paired with a `cost_baseline_*` test in `lib.rs`'s `tests` module that
//! measures a real CPU-instruction/memory-byte cost via
//! `env.cost_estimate().budget()`.
//!
//! **None of the numbers below have been measured.** This environment never
//! ran `cargo test`, so there is no real recorded cost for any entrypoint
//! yet. `None` means "not yet established", not "zero cost" — the
//! `assert_within_baseline` helper in `lib.rs` skips the comparison entirely
//! when a baseline is `None`, rather than failing or comparing against a
//! fabricated number.
//!
//! To establish a baseline: run the `cost_baseline_*` tests once
//! (`cargo test cost_baseline_ -- --nocapture`), take the measured
//! `cpu`/`mem` values, and replace the matching `None` below with
//! `Some(Baseline { cpu, mem })`.

/// A recorded CPU-instruction / memory-byte cost for one entrypoint call.
pub struct Baseline {
    pub cpu: u64,
    pub mem: u64,
}

/// Allowed drift above a recorded baseline before a test fails, in basis
/// points (1000 = 10%). Matches `alert-registry`'s tolerance for
/// consistency across the workspace.
pub const TOLERANCE_BPS: u64 = 1000;

/// `register_watcher` adding a single new watcher address.
pub const REGISTER_WATCHER: Option<Baseline> = None;

/// `remove_watcher` removing an existing watcher from a list of 1.
pub const REMOVE_WATCHER: Option<Baseline> = None;

/// `get_watchers_paginated` reading a full `MAX_WATCHERS`-sized page out of
/// a watcher list with exactly `MAX_WATCHERS` entries.
pub const GET_WATCHERS_PAGINATED: Option<Baseline> = None;
