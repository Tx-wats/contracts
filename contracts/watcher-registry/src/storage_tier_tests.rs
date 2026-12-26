//! Round-trip test for every [`crate::DataKey`] variant (#777): each test
//! writes a value through the contract's public API and reads it back
//! through the public API, which only succeeds if the write and read paths
//! agree on which storage tier (`persistent`/`instance`/`temporary`) the key
//! lives in. A tier mismatch makes the "read back" half silently return the
//! default/absent value instead of what was written — exactly the bug this
//! file is meant to catch (and which `scripts/check-storage-tiers.py`,
//! added alongside it, catches statically instead of at runtime).
//!
//! This exercise found a real instance/persistent tier mismatch on
//! `DataKey::WatcherScope` and `DataKey::WatcherInfo`: writes went through
//! `.persistent()` but two internal readers (`load_watcher_scope`, used by
//! `get_watcher_scope` and `is_watcher_authorized_for`, and
//! `delete_watcher_metadata`) used `.instance()`. Fixed in `lib.rs`.

use super::*;
use soroban_sdk::{testutils::Address as _, vec, Address, Env, String};

fn setup() -> (Env, Address, WatcherRegistryClient<'static>) {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let contract_id = env.register(WatcherRegistry, (&admin,));
    let client = WatcherRegistryClient::new(&env, &contract_id);
    (env, admin, client)
}

/// `DataKey::Admins`.
#[test]
fn roundtrip_admins() {
    let (env, admin, client) = setup();
    let second = Address::generate(&env);
    client.add_admin(&admin, &second);
    assert!(client.get_admins().unwrap().contains(&second));
}

/// `DataKey::Watchers`.
#[test]
fn roundtrip_watchers() {
    let (env, admin, client) = setup();
    let watcher = Address::generate(&env);
    client.register_watcher(&admin, &watcher);
    assert!(client.get_watchers().contains(&watcher));
    assert!(client.is_watcher_authorized(&watcher));
}

/// `DataKey::PendingAdminTransfer`.
#[test]
fn roundtrip_pending_admin_transfer() {
    let (env, admin, client) = setup();
    let second = Address::generate(&env);
    client.add_admin(&admin, &second);
    client.propose_admin_transfer(&admin, &second);
    assert_eq!(client.get_pending_admin_transfer(), Some(second));
}

/// `DataKey::TimelockDelay`.
#[test]
fn roundtrip_timelock_delay() {
    let (_env, admin, client) = setup();
    assert_eq!(client.get_timelock_delay(), 0);
    client.set_timelock_delay(&admin, &500);
    assert_eq!(client.get_timelock_delay(), 500);
}

/// `DataKey::PendingAction`.
#[test]
fn roundtrip_pending_action() {
    let (env, admin, client) = setup();
    let new_admin = Address::generate(&env);
    client.propose_admin_action(&admin, &AdminAction::AddAdmin(new_admin.clone()));
    let pending = client.get_pending_action().expect("action was just proposed");
    assert_eq!(pending.action, AdminAction::AddAdmin(new_admin));
    assert_eq!(pending.proposer, admin);
}

/// `DataKey::Paused`.
#[test]
fn roundtrip_paused() {
    let (_env, admin, client) = setup();
    assert!(!client.is_paused());
    client.pause(&admin);
    assert!(client.is_paused());
}

/// `DataKey::WatcherInfo` — see module doc: this used to read from the wrong tier.
#[test]
fn roundtrip_watcher_info() {
    let (env, admin, client) = setup();
    let watcher = Address::generate(&env);
    client.register_watcher(&admin, &watcher);
    let info = WatcherInfo {
        label: String::from_str(&env, "node-1"),
        operator: String::from_str(&env, "acme"),
    };
    client.set_watcher_info(&admin, &watcher, &Some(info.clone()));
    assert_eq!(client.get_watcher_info(&watcher), Some(info));
}

/// `DataKey::WatcherScope` — see module doc: this used to read from the wrong
/// tier, so a configured scope silently had no effect on
/// `is_watcher_authorized_for`.
#[test]
fn roundtrip_watcher_scope() {
    let (env, admin, client) = setup();
    let watcher = Address::generate(&env);
    let target_a = Address::generate(&env);
    let target_b = Address::generate(&env);
    client.register_watcher(&admin, &watcher);

    let scope = vec![&env, target_a.clone()];
    client.set_watcher_scope(&admin, &watcher, &scope);
    assert_eq!(client.get_watcher_scope(&watcher), Some(scope));
    assert!(client.is_watcher_authorized_for(&watcher, &target_a));
    assert!(!client.is_watcher_authorized_for(&watcher, &target_b));
}

/// `DataKey::Guardian`.
#[test]
fn roundtrip_guardian() {
    let (env, admin, client) = setup();
    let guardian = Address::generate(&env);
    client.set_guardian(&admin, &Some(guardian.clone()));
    assert_eq!(client.get_guardian(), Ok(guardian));
}

/// `DataKey::SchemaVersion`.
#[test]
fn roundtrip_schema_version() {
    let (env, admin, client) = setup();
    // Only steps up to CURRENT_SCHEMA_VERSION are allowed, so start from 0.
    env.as_contract(&client.address, || {
        env.storage().instance().remove(&DataKey::SchemaVersion);
    });
    client.migrate(&admin, &0, &CURRENT_SCHEMA_VERSION, &0);
    assert_eq!(client.get_schema_version(), CURRENT_SCHEMA_VERSION);
}
