//! Round-trip test for every [`crate::DataKey`] variant (#777): each test
//! writes a value through the contract's public API and reads it back
//! through the public API, which only succeeds if the write and read paths
//! agree on which storage tier the key lives in.
//!
//! Unlike `watcher-registry` (which had a real `instance`/`persistent`
//! mismatch for `WatcherScope`/`WatcherInfo`, fixed alongside this file —
//! see `watcher-registry/src/storage_tier_tests.rs`), every `DataKey`
//! variant in this contract was already read and written through the same
//! (`persistent`) tier when this file was added; `scripts/check-storage-tiers.py`
//! confirms that statically. These tests exist to catch a future regression
//! (e.g. a new accessor added against the wrong tier), not a bug found here.
//!
//! `DeactivationCursor` and `MigrationCursor` have no dedicated getter; they
//! are instead round-tripped by observing the *resumability* their stored
//! cursor provides (a second call picks up where the first left off), since
//! that behavior is only possible if the cursor written by the first call is
//! the same one the second call reads back.

use super::*;
use soroban_sdk::{testutils::Address as _, vec, Address, BytesN, Env, String};

fn setup() -> (Env, Address, AlertRegistryClient<'static>) {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let contract_id = env.register(AlertRegistry, (&admin,));
    let client = AlertRegistryClient::new(&env, &contract_id);
    (env, admin, client)
}

fn hash(env: &Env, c: u8) -> BytesN<32> {
    BytesN::from_array(env, &[c; 32])
}

fn rules(env: &Env) -> soroban_sdk::Vec<String> {
    vec![env, String::from_str(env, "rule:transfer")]
}

/// `DataKey::Alert`, `DataKey::AlertActive`, `DataKey::AlertTarget`,
/// `DataKey::OwnerIndex`, `DataKey::OwnerLiveCount`, `DataKey::OwnerActiveCount`,
/// `DataKey::ContractIndex`, `DataKey::ContractLiveCount`, `DataKey::NextId`.
#[test]
fn roundtrip_alert_and_owner_and_contract_indices() {
    let (env, _admin, client) = setup();
    let owner = Address::generate(&env);
    let target = Address::generate(&env);
    let label = String::from_str(&env, "A");

    let id = client.register_alert(&owner, &target, &label, &hash(&env, 1), &rules(&env));

    let cfg = client.get_alert(&owner, &id).expect("just registered");
    assert_eq!(cfg.owner, owner);
    assert_eq!(client.get_alert_active(&owner, &id), Some(true));
    assert_eq!(client.get_non_removed_alert_count(&owner), 1);
    assert_eq!(client.get_active_alert_count(&owner), 1);
    assert_eq!(client.get_alert_ids_by_owner(&owner), vec![&env, id]);
    assert_eq!(client.get_alerts_for_contract(&owner, &target).len(), 1);
    assert_eq!(client.get_active_contract_alert_count(&target), 1);
    assert_eq!(client.get_alert_count(), 1);
}

/// `DataKey::RemovedAlert`.
#[test]
fn roundtrip_removed_alert_tombstone() {
    let (env, _admin, client) = setup();
    let owner = Address::generate(&env);
    let target = Address::generate(&env);
    let id = client.register_alert(
        &owner,
        &target,
        &String::from_str(&env, "A"),
        &hash(&env, 1),
        &rules(&env),
    );
    let removed_at = env.ledger().sequence();
    client.remove_alert(&owner, &id);

    let tombstones = client.get_alerts_modified_since_ledger_with_sync_state(
        &removed_at,
        &0,
        &100,
    );
    assert_eq!(
        tombstones.len(),
        1,
        "the only alert in this test, now a RemovedAlert tombstone, must be readable through the public API"
    );
    let found = tombstones.get(0).unwrap();
    assert!(found.config.removed);
    assert_eq!(found.config.owner, owner);
    let _ = id;
}

/// `DataKey::PendingTransfer`.
#[test]
fn roundtrip_pending_alert_transfer() {
    let (env, _admin, client) = setup();
    let owner = Address::generate(&env);
    let new_owner = Address::generate(&env);
    let target = Address::generate(&env);
    let id = client.register_alert(
        &owner,
        &target,
        &String::from_str(&env, "A"),
        &hash(&env, 1),
        &rules(&env),
    );
    client.propose_alert_transfer(&owner, &id, &new_owner);
    let pending = client
        .get_pending_alert_transfer(&id)
        .expect("just proposed");
    assert_eq!(pending.new_owner, new_owner);

    client.accept_alert_transfer(&new_owner, &id);
    assert_eq!(client.get_alert(&new_owner, &id).unwrap().owner, new_owner);
}

/// `DataKey::AdminSuspended`.
#[test]
fn roundtrip_admin_suspended() {
    let (env, admin, client) = setup();
    let owner = Address::generate(&env);
    let target = Address::generate(&env);
    let id = client.register_alert(
        &owner,
        &target,
        &String::from_str(&env, "A"),
        &hash(&env, 1),
        &rules(&env),
    );
    assert!(!client.is_alert_suspended(&id));
    client.deactivate_alert_by_admin(&admin, &id, &1u32);
    assert!(client.is_alert_suspended(&id));
    client.unlock_alert_by_admin(&admin, &id);
    assert!(!client.is_alert_suspended(&id));
}

/// `DataKey::PendingAdminTransfer`.
#[test]
fn roundtrip_pending_admin_transfer() {
    let (env, admin, client) = setup();
    let new_admin = Address::generate(&env);
    client.propose_admin_transfer(&admin, &new_admin);
    assert_eq!(client.get_pending_admin_transfer(), Some(new_admin.clone()));
    client.accept_admin_transfer(&new_admin);
    assert_eq!(client.get_admin(), Ok(new_admin));
}

/// `DataKey::AlertExpiry`, `DataKey::SnoozeUntil`, `DataKey::WebhookProposalLedger`
/// (all three surfaced together by `get_alert_status`).
#[test]
fn roundtrip_expiry_snooze_and_webhook_proposal() {
    let (env, _admin, client) = setup();
    let owner = Address::generate(&env);
    let target = Address::generate(&env);
    let id = client.register_alert(
        &owner,
        &target,
        &String::from_str(&env, "A"),
        &hash(&env, 1),
        &rules(&env),
    );

    let snooze_until = env.ledger().sequence() + 1_000;
    client.snooze_alert(&owner, &id, &snooze_until);
    client.propose_webhook(&owner, &id, &hash(&env, 2));

    let status = client
        .get_alert_status(&owner, &id)
        .expect("querier is unrestricted")
        .expect("alert exists");
    assert_eq!(status.snoozed_until_ledger, Some(snooze_until));
    assert!(status.webhook_proposal_ledger.is_some());

    client.confirm_webhook(&owner, &id, &hash(&env, 2));
    assert_eq!(client.get_alert(&owner, &id).unwrap().webhook_hash, hash(&env, 2));
}

/// `DataKey::AlertTags`, `DataKey::TagIndex`.
#[test]
fn roundtrip_tags_and_tag_index() {
    let (env, _admin, client) = setup();
    let owner = Address::generate(&env);
    let target = Address::generate(&env);
    let id = client.register_alert(
        &owner,
        &target,
        &String::from_str(&env, "A"),
        &hash(&env, 1),
        &rules(&env),
    );
    let tag = String::from_str(&env, "prod");
    client.set_alert_tags(&owner, &id, &vec![&env, tag.clone()]);
    assert_eq!(client.get_alert_tags(&id), vec![&env, tag.clone()]);
    assert_eq!(client.get_alert_ids_by_tag(&owner, &tag), vec![&env, id]);
}

/// `DataKey::PruneCursor` — round-tripped via resumability rather than a
/// dedicated getter for its value (see module doc): a second
/// `prune_expired_alerts` call only finishes the job if it reads back the
/// exact cursor position the first call persisted.
#[test]
fn roundtrip_prune_cursor_resumes() {
    let (env, _admin, client) = setup();
    let owner = Address::generate(&env);
    let target = Address::generate(&env);
    let total = crate::MAX_PRUNE_PER_CALL + 5;
    let mut ids = std::vec::Vec::new();
    for _ in 0..total {
        ids.push(client.register_alert(
            &owner,
            &target,
            &String::from_str(&env, "A"),
            &hash(&env, 1),
            &rules(&env),
        ));
    }
    for id in &ids {
        env.as_contract(&client.address, || {
            env.storage().persistent().remove(&crate::DataKey::Alert(*id));
        });
    }

    let first = client.prune_expired_alerts(&owner);
    assert_eq!(first, crate::MAX_PRUNE_PER_CALL);
    assert!(client.get_prune_cursor(&owner).is_some());
    let second = client.prune_expired_alerts(&owner);
    assert_eq!(second, 5);
    assert_eq!(client.get_prune_cursor(&owner), None);
}

/// `DataKey::DeactivationCursor` — round-tripped via resumability: there is
/// no dedicated getter, so a second `deactivate_all_alerts` call only
/// finishes deactivating every alert if it reads back the cursor the first
/// call persisted.
#[test]
fn roundtrip_deactivation_cursor_resumes() {
    let (env, _admin, client) = setup();
    let owner = Address::generate(&env);
    let target = Address::generate(&env);
    let total = crate::MAX_DEACTIVATIONS_PER_CALL + 5;
    for _ in 0..total {
        client.register_alert(
            &owner,
            &target,
            &String::from_str(&env, "A"),
            &hash(&env, 1),
            &rules(&env),
        );
    }

    assert_eq!(client.get_active_alert_count(&owner), total);
    client.deactivate_all_alerts(&owner);
    // One pass only reaches the first MAX_DEACTIVATIONS_PER_CALL entries.
    assert_eq!(client.get_active_alert_count(&owner), 5);
    client.deactivate_all_alerts(&owner);
    // The second pass must resume where the first left off, not restart.
    assert_eq!(client.get_active_alert_count(&owner), 0);
}

/// `DataKey::MigrationCursor` — round-tripped the same way: a second
/// `migrate` call is only accepted if it passes back the cursor the first
/// call persisted.
#[test]
fn roundtrip_migration_cursor_resume() {
    let (env, admin, client) = setup();
    let owner = Address::generate(&env);
    let target = Address::generate(&env);
    let total = crate::MAX_PRUNE_PER_CALL + 3;
    for _ in 0..total {
        client.register_alert(
            &owner,
            &target,
            &String::from_str(&env, "A"),
            &hash(&env, 1),
            &rules(&env),
        );
    }

    crate::tests::rewind_schema_version(&env, &client, 1);
    let from = client.get_schema_version();
    let to = from + 1;
    let cursor_after_first = client.migrate(&admin, &from, &to, &0u64);
    assert_eq!(cursor_after_first, u64::from(crate::MAX_PRUNE_PER_CALL));
    // Passing anything other than the cursor just persisted is rejected.
    assert!(client.try_migrate(&admin, &from, &to, &0u64).is_err());
    let cursor_after_second = client.migrate(&admin, &from, &to, &cursor_after_first);
    assert_eq!(cursor_after_second, u64::from(total));
    assert_eq!(client.get_schema_version(), to);
}
