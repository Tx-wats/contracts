//! Committed CPU/memory cost baselines for `AlertRegistry`'s core entrypoints
//! (#785).
//!
//! Each constant below is paired with a [`CostBaselineTest`] in `tests.rs`
//! that measures the real CPU-instruction and memory-byte cost of one
//! mutating entrypoint (at a fixed, documented input size) or one
//! `MAX_PAGE_SIZE`-capped read, via `env.cost_estimate().budget()`.
//!
//! **None of the numbers below have been measured.** This environment never
//! ran `cargo test`, so there is no real recorded cost for any entrypoint
//! yet. Every baseline is `None` for that reason — `None` means "not yet
//! established", not "zero cost". `tests.rs`'s `assert_within_baseline`
//! helper treats `None` as "nothing to compare against" and does not fail;
//! it only enforces the tolerance once a `Some(Baseline { .. })` value is
//! filled in here from a real run.
//!
//! To establish a baseline: run the `cost_baseline_*` tests in `tests.rs`
//! once (`cargo test cost_baseline_ -- --nocapture`), take the measured
//! `cpu`/`mem` values, and replace the matching `None` below with
//! `Some(Baseline { cpu, mem })`. Re-run the tests to confirm they pass
//! against the baseline you just set.

/// A recorded CPU-instruction / memory-byte cost for one entrypoint call.
pub struct Baseline {
    pub cpu: u64,
    pub mem: u64,
}

/// Allowed drift above a recorded baseline before a test fails, in basis
/// points (1000 = 10%). Chosen to absorb small, incidental cost drift from
/// unrelated SDK/host upgrades while still catching a real regression in the
/// entrypoint's own logic.
pub const TOLERANCE_BPS: u64 = 1000;

/// `register_alert` with 1 rule and a 16-byte label — the smallest realistic
/// call.
pub const REGISTER_ALERT: Option<Baseline> = None;

/// `update_alert` replacing a single-rule config's rule list with a new
/// single-rule list.
pub const UPDATE_ALERT: Option<Baseline> = None;

/// `remove_alert` removing a config that exists and is owned by the caller.
pub const REMOVE_ALERT: Option<Baseline> = None;

/// `get_contract_alerts_paginated` reading a full `MAX_PAGE_SIZE`-sized page
/// out of a contract index with exactly `MAX_PAGE_SIZE` entries.
pub const GET_CONTRACT_ALERTS_PAGINATED: Option<Baseline> = None;

/// `get_alerts_by_owner_paginated` reading a full `MAX_PAGE_SIZE`-sized page
/// out of an owner index with exactly `MAX_PAGE_SIZE` entries.
pub const GET_ALERTS_BY_OWNER_PAGINATED: Option<Baseline> = None;
