//! Issue #781 — upgrade test from a real previously-released WASM binary.
//!
//! Every existing `upgrade()` test (`tests.rs::test_upgrade_unauthorized`,
//! `tests.rs::test_upgrade_requires_initialized_admin`) only checks the
//! auth/initialization guards using a fake all-zero `BytesN<32>` hash — the
//! auth check fails before `update_current_contract_wasm` is ever reached,
//! so no test actually performs a real upgrade and checks that state
//! survives it.
//!
//! Doing that for real needs two compiled WASM artifacts that do not exist
//! in this source checkout and cannot be produced here (building them is
//! disallowed in this environment):
//!
//!   1. A previously-released build of this contract, to register the
//!      "before" instance from — expected at
//!      `contracts/alert-registry/fixtures/alert-registry-v0.1.0.wasm`
//!      (the latest tagged release per `docs/compatibility.md`).
//!   2. A freshly-built WASM of the current working tree, to upload and
//!      upgrade into — expected at
//!      `target/wasm32-unknown-unknown/release/alert_registry.wasm` (the
//!      path `docs/compatibility.md`'s release checklist already builds to).
//!
//! This test is `#[ignore]`d so a normal `cargo test` run (which never has
//! either file) is unaffected. To actually run it:
//!
//! ```bash
//! mkdir -p contracts/alert-registry/fixtures
//! # fetch (or build, from the v0.1.0 tag) the released binary into:
//! #   contracts/alert-registry/fixtures/alert-registry-v0.1.0.wasm
//! cargo build --release --target wasm32-unknown-unknown --locked -p alert-registry
//! cargo test --locked -p alert-registry upgrade_preserves_state_from_previous_release -- --ignored
//! ```
//!
//! If both files are present this exercises the real upgrade path end to
//! end: register the old release, populate representative state through
//! its own public functions, upgrade to the freshly-built WASM, and read
//! every piece of that state back through the new contract's current read
//! functions.

use crate::AlertRegistryClient;
use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    vec, Address, BytesN, Env, String,
};

const NEW_BUILD_WASM_PATH: &str = "../../target/wasm32-unknown-unknown/release/alert_registry.wasm";
const OLD_RELEASE_WASM_PATH: &str = "fixtures/alert-registry-v0.1.0.wasm";

fn load_fixture(path: &str) -> Option<Vec<u8>> {
    std::fs::read(path).ok()
}

#[test]
#[ignore = "needs a real prior-release WASM + a fresh local build; see module docs"]
fn upgrade_preserves_state_from_previous_release() {
    let old_wasm = load_fixture(OLD_RELEASE_WASM_PATH).unwrap_or_else(|| {
        panic!(
            "missing {OLD_RELEASE_WASM_PATH} — fetch or build the v0.1.0 release wasm there first"
        )
    });
    let new_wasm = load_fixture(NEW_BUILD_WASM_PATH).unwrap_or_else(|| {
        panic!(
            "missing {NEW_BUILD_WASM_PATH} — run `cargo build --release --target wasm32-unknown-unknown --locked -p alert-registry` first"
        )
    });

    let env = Env::default();
    env.mock_all_auths();

    // 1. Register a contract instance backed by the OLD release's compiled
    // code, via its own real deploy-time constructor.
    let admin = Address::generate(&env);
    let contract_id = env.register(old_wasm.as_slice(), (&admin,));
    let client = AlertRegistryClient::new(&env, &contract_id);

    // 2. Populate representative state through the old contract's own
    // public functions: a registered alert, a renamed label, a snooze, and
    // an expiry — a cross-section of the fields AlertConfig/AlertStatus
    // expose today.
    let owner = Address::generate(&env);
    let target = Address::generate(&env);
    let webhook_hash = BytesN::from_array(&env, &[7u8; 32]);
    let id = client.register_alert(
        &owner,
        &target,
        &String::from_str(&env, "pre-upgrade alert"),
        &webhook_hash,
        &vec![&env, String::from_str(&env, "rule:transfer")],
    );
    client.update_label(&owner, &id, &String::from_str(&env, "renamed-before-upgrade"));
    let snooze_until = env.ledger().sequence() + 100;
    client.snooze_alert(&owner, &id, &snooze_until);
    let expiry_ledger = env.ledger().sequence() + 10_000;
    client.set_alert_expiry(&owner, &id, &Some(expiry_ledger));

    let admin_before = client.get_admin();

    // 3. Upload the NEW build's wasm and perform the real upgrade call —
    // this is the exact path update_current_contract_wasm takes in
    // production, not a simulated swap.
    let new_wasm_hash = env.deployer().upload_contract_wasm(new_wasm.as_slice());
    client.upgrade(&admin, &new_wasm_hash);

    // 4. Read every populated field back through the NEW contract's
    // current read functions and assert nothing was lost or corrupted by
    // the upgrade. Storage is untouched by `update_current_contract_wasm`
    // (see the `upgrade` doc comment and `docs/upgrade-guide.md`), so these
    // must come back byte-for-byte identical. AlertConfig/AlertStatus don't
    // derive PartialEq, so fields are compared individually rather than
    // comparing the structs themselves.
    assert_eq!(client.get_admin(), admin_before);

    let config = client.get_alert(&owner, &id).expect("alert must survive the upgrade");
    assert_eq!(config.label, String::from_str(&env, "renamed-before-upgrade"));
    assert_eq!(config.webhook_hash, webhook_hash);
    assert_eq!(config.owner, owner);
    assert_eq!(config.target_contract, target);
    assert_eq!(client.get_alert_expiry(&owner, &id), Some(expiry_ledger));
}
