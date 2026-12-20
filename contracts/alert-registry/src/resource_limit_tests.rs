//! Issue #780 — run representative worst-case calls with the budget
//! actually clamped to real Stellar mainnet resource limits, rather than
//! only measuring cost after the fact against an arbitrary ceiling.
//!
//! The existing cost-regression tests (see `tests.rs`/`lib.rs`'s
//! `test_*_instruction_cost*` functions) measure
//! `cost_estimate().budget().cpu_instruction_cost()` before/after a call and
//! assert the delta is below a hand-picked number such as `100_000_000` —
//! useful for catching a complexity regression, but it never actually
//! constrains the environment, so a call that the host would reject on a
//! real network can still "pass" if the chosen ceiling was picked loosely.
//!
//! `Budget::reset_limits(cpu, mem)` (soroban-sdk testutils) sets the host's
//! actual enforced ceiling, matching the real network: Soroban's classic
//! resource limits are 100,000,000 CPU instructions and 41,943,040 bytes
//! (40 MiB) of memory per transaction. With the limit actually enforced,
//! a call that would exceed it panics with a budget-exceeded host error
//! instead of just producing a larger number — these tests assert the
//! call *succeeds* under that real ceiling.

use crate::{AlertRegistry, AlertRegistryClient, MAX_PAGE_SIZE, MAX_REMOVALS_PER_CALL};
use soroban_sdk::{testutils::Address as _, vec, Address, BytesN, Env, String};

const MAINNET_CPU_INSTRUCTION_LIMIT: u64 = 100_000_000;
const MAINNET_MEMORY_BYTE_LIMIT: u64 = 41_943_040;

fn setup() -> (Env, Address, AlertRegistryClient<'static>) {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let contract_id = env.register(AlertRegistry, (&admin,));
    let client = AlertRegistryClient::new(&env, &contract_id);
    (env, admin, client)
}

fn hash64c(env: &Env, c: char) -> BytesN<32> {
    BytesN::from_array(env, &[c as u8; 32])
}

/// Registering a single alert with the maximum valid rule list must fit
/// comfortably within the real mainnet CPU/memory ceiling.
#[test]
fn test_register_alert_fits_mainnet_resource_limits() {
    let (env, _admin, client) = setup();
    env.cost_estimate()
        .budget()
        .reset_limits(MAINNET_CPU_INSTRUCTION_LIMIT, MAINNET_MEMORY_BYTE_LIMIT);

    let owner = Address::generate(&env);
    let target = Address::generate(&env);
    let rules = vec![
        &env,
        String::from_str(&env, "rule:transfer"),
        String::from_str(&env, "rule:mint"),
    ];

    // Must not panic with a budget-exceeded host error.
    client.register_alert(
        &owner,
        &target,
        &String::from_str(&env, "Resource Limit Alert"),
        &hash64c(&env, '1'),
        &rules,
    );
}

/// A full page of `get_contract_alerts_paginated` at `MAX_PAGE_SIZE` — the
/// largest single read this getter allows — must still fit within the real
/// mainnet ceiling even once the page is full.
#[test]
fn test_get_contract_alerts_paginated_full_page_fits_mainnet_resource_limits() {
    let (env, _admin, client) = setup();
    let owner = Address::generate(&env);
    let target = Address::generate(&env);

    for i in 0..MAX_PAGE_SIZE {
        client.register_alert(
            &owner,
            &target,
            &String::from_str(&env, "p"),
            &hash64c(&env, (b'A' + (i % 26) as u8) as char),
            &vec![&env, String::from_str(&env, "rule:transfer")],
        );
    }

    env.cost_estimate()
        .budget()
        .reset_limits(MAINNET_CPU_INSTRUCTION_LIMIT, MAINNET_MEMORY_BYTE_LIMIT);

    client.get_contract_alerts_paginated(&owner, &target, &0, &MAX_PAGE_SIZE);
}

/// A full `remove_all_alerts` call (`MAX_REMOVALS_PER_CALL` entries, the
/// largest single removal batch this contract allows) must fit within the
/// real mainnet ceiling.
#[test]
fn test_remove_all_alerts_full_batch_fits_mainnet_resource_limits() {
    let (env, _admin, client) = setup();
    let owner = Address::generate(&env);
    let target = Address::generate(&env);

    for i in 0..MAX_REMOVALS_PER_CALL {
        client.register_alert(
            &owner,
            &target,
            &String::from_str(&env, "r"),
            &hash64c(&env, (b'a' + (i % 26) as u8) as char),
            &vec![&env, String::from_str(&env, "rule:transfer")],
        );
    }

    env.cost_estimate()
        .budget()
        .reset_limits(MAINNET_CPU_INSTRUCTION_LIMIT, MAINNET_MEMORY_BYTE_LIMIT);

    let removed = client.remove_all_alerts(&owner);
    assert_eq!(removed, MAX_REMOVALS_PER_CALL);
}
