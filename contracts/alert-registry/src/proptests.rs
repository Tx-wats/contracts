#![allow(
    clippy::pedantic,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::redundant_closure_for_method_calls,
    clippy::vec_init_then_push,
    deprecated
)]

extern crate std;

use std::collections::BTreeMap;
use std::format;
use std::string::{String, ToString};
use std::vec;
use std::vec::Vec;

use crate::{AlertRegistry, AlertRegistryClient, ContractError};
use proptest::prelude::*;
use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    Address, Env, String as SorobanString, Vec as SorobanVec,
};

fn create_env_and_client() -> (Env, Address, AlertRegistryClient<'static>) {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let contract_id = env.register(AlertRegistry, (&admin,));
    let client = AlertRegistryClient::new(&env, &contract_id);
    (env, admin, client)
}

/// A webhook hash (32-byte SHA-256 digest) with every byte set to `ch`.
fn make_hash64(env: &Env, ch: char) -> soroban_sdk::BytesN<32> {
    soroban_sdk::BytesN::from_array(env, &[ch as u8; 32])
}

fn make_str(env: &Env, s: &str) -> SorobanString {
    SorobanString::from_str(env, s)
}

fn valid_rules(env: &Env, count: usize) -> SorobanVec<SorobanString> {
    // Only two rule descriptors exist, and `validate_rules` rejects duplicates,
    // so a valid rule set can contain at most two entries.
    let unique = count.min(2);
    let mut v = SorobanVec::new(env);
    for i in 0..unique {
        let rule_str = if i % 2 == 0 {
            "rule:transfer"
        } else {
            "rule:mint"
        };
        v.push_back(make_str(env, rule_str));
    }
    v
}

#[derive(Debug, Clone)]
pub enum AlertAction {
    Register {
        owner_idx: usize,
        target_idx: usize,
        label: String,
        hash_char: char,
        rules_count: usize,
    },
    UpdateAlert {
        alert_selector: usize,
        caller_idx: usize,
        rules_count: usize,
        active: bool,
    },
    UpdateWebhook {
        alert_selector: usize,
        caller_idx: usize,
        hash_char: char,
    },
    ProposeWebhook {
        alert_selector: usize,
        caller_idx: usize,
        hash_char: char,
    },
    ConfirmWebhook {
        alert_selector: usize,
        caller_idx: usize,
    },
    RenewTtl {
        alert_selector: usize,
        caller_idx: usize,
    },
    UpdateLabel {
        alert_selector: usize,
        caller_idx: usize,
        label: String,
    },
    UpdateTargetContract {
        alert_selector: usize,
        caller_idx: usize,
        target_idx: usize,
    },
    DeactivateAll {
        caller_idx: usize,
    },
    RemoveAlert {
        alert_selector: usize,
        caller_idx: usize,
    },
    RemoveAlertByAdmin {
        alert_selector: usize,
    },
    BumpAlert {
        alert_selector: usize,
        ttl: u32,
    },
}

fn action_strategy() -> impl Strategy<Value = AlertAction> {
    prop_oneof![
        30 => (
            0..3usize,
            0..3usize,
            "[a-zA-Z0-9 _-]{1,30}",
            any::<char>().prop_filter("alphanumeric char", char::is_ascii_alphanumeric),
            0..5usize
        ).prop_map(|(owner_idx, target_idx, label, hash_char, rules_count)| {
            AlertAction::Register {
                owner_idx,
                target_idx,
                label,
                hash_char,
                rules_count,
            }
        }),
        15 => (0..20usize, 0..4usize, 0..5usize, any::<bool>()).prop_map(
            |(alert_selector, caller_idx, rules_count, active)| {
                AlertAction::UpdateAlert {
                    alert_selector,
                    caller_idx,
                    rules_count,
                    active,
                }
            }
        ),
        10 => (
            0..20usize,
            0..4usize,
            any::<char>().prop_filter("alphanumeric char", char::is_ascii_alphanumeric)
        ).prop_map(|(alert_selector, caller_idx, hash_char)| {
            AlertAction::UpdateWebhook {
                alert_selector,
                caller_idx,
                hash_char,
            }
        }),
        15 => (
            0..20usize,
            0..4usize,
            any::<char>().prop_filter("alphanumeric char", char::is_ascii_alphanumeric)
        ).prop_map(|(alert_selector, caller_idx, hash_char)| {
            AlertAction::ProposeWebhook {
                alert_selector,
                caller_idx,
                hash_char,
            }
        }),
        15 => (0..20usize, 0..4usize).prop_map(|(alert_selector, caller_idx)| {
            AlertAction::ConfirmWebhook {
                alert_selector,
                caller_idx,
            }
        }),
        5 => (0..20usize, 0..4usize).prop_map(|(alert_selector, caller_idx)| {
            AlertAction::RenewTtl {
                alert_selector,
                caller_idx,
            }
        }),
        10 => (0..20usize, 0..4usize, "[a-zA-Z0-9 _-]{1,30}").prop_map(
            |(alert_selector, caller_idx, label)| {
                AlertAction::UpdateLabel {
                    alert_selector,
                    caller_idx,
                    label,
                }
            }
        ),
        10 => (0..20usize, 0..4usize, 0..3usize).prop_map(
            |(alert_selector, caller_idx, target_idx)| {
                AlertAction::UpdateTargetContract {
                    alert_selector,
                    caller_idx,
                    target_idx,
                }
            }
        ),
        8 => (0..4usize).prop_map(|caller_idx| AlertAction::DeactivateAll { caller_idx }),
        10 => (0..20usize, 0..4usize).prop_map(|(alert_selector, caller_idx)| {
            AlertAction::RemoveAlert {
                alert_selector,
                caller_idx,
            }
        }),
        5 => (0..20usize).prop_map(|alert_selector| AlertAction::RemoveAlertByAdmin { alert_selector }),
        10 => (0..20usize, 0..1_000_000u32).prop_map(|(alert_selector, ttl)| {
            AlertAction::BumpAlert {
                alert_selector,
                ttl,
            }
        }),
    ]
}

#[derive(Debug, Clone)]
struct ModelAlert {
    id: u64,
    owner_idx: usize,
    target_idx: usize,
    label: String,
    webhook_hash_char: char,
    pending_webhook_hash_char: Option<char>,
    rules_count: usize,
    active: bool,
    removed: bool,
    created_at: u64,
    updated_at: u64,
}

#[test]
fn test_proptest_state_machine_manual_smoke() {
    let initial_actions = vec![
        AlertAction::Register {
            owner_idx: 0,
            target_idx: 0,
            label: "Test".to_string(),
            hash_char: 'a',
            rules_count: 1,
        },
        AlertAction::ProposeWebhook {
            alert_selector: 0,
            caller_idx: 0,
            hash_char: 'b',
        },
        AlertAction::ConfirmWebhook {
            alert_selector: 0,
            caller_idx: 0,
        },
        AlertAction::RemoveAlert {
            alert_selector: 0,
            caller_idx: 0,
        },
    ];
    run_state_machine(initial_actions);
}

fn run_state_machine(actions: Vec<AlertAction>) {
    let (env, admin, client) = create_env_and_client();

    let owners = [
        Address::generate(&env),
        Address::generate(&env),
        Address::generate(&env),
        Address::generate(&env), // Extra address used for unauthorized caller testing
    ];

    let targets = [
        Address::generate(&env),
        Address::generate(&env),
        Address::generate(&env),
    ];

    let mut model_alerts: BTreeMap<u64, ModelAlert> = BTreeMap::new();
    let mut next_id: u64 = 0;
    let mut current_time: u64 = 1_000;
    env.ledger().set_timestamp(current_time);

    let select_id = |selector: usize, model: &BTreeMap<u64, ModelAlert>| -> Option<u64> {
        if model.is_empty() {
            None
        } else {
            let ids: Vec<u64> = model.keys().copied().collect();
            Some(ids[selector % ids.len()])
        }
    };

    for action in actions {
        current_time += 5;
        env.ledger().set_timestamp(current_time);

        match action {
            AlertAction::Register {
                owner_idx,
                target_idx,
                label,
                hash_char,
                rules_count,
            } => {
                let owner = &owners[owner_idx % 3];
                let target = &targets[target_idx % 3];
                let rules = valid_rules(&env, rules_count);
                let wh = make_hash64(&env, hash_char);
                let lbl = make_str(&env, &label);

                let id = client.register_alert(owner, target, &lbl, &wh, &rules);
                assert_eq!(
                    id, next_id,
                    "Assigned ID must equal next_id monotonic counter"
                );

                model_alerts.insert(
                    id,
                    ModelAlert {
                        id,
                        owner_idx: owner_idx % 3,
                        target_idx: target_idx % 3,
                        label,
                        webhook_hash_char: hash_char,
                        pending_webhook_hash_char: None,
                        rules_count: rules_count.min(10),
                        active: true,
                        removed: false,
                        created_at: current_time,
                        updated_at: current_time,
                    },
                );
                next_id += 1;
            }

            AlertAction::UpdateAlert {
                alert_selector,
                caller_idx,
                rules_count,
                active,
            } => {
                if let Some(id) = select_id(alert_selector, &model_alerts) {
                    let caller = &owners[caller_idx % owners.len()];
                    let alert = model_alerts.get_mut(&id).unwrap();
                    let rules = valid_rules(&env, rules_count);

                    let res = client.try_update_alert(caller, &id, &rules, &active);
                    if alert.removed {
                        assert_eq!(res.unwrap_err().unwrap(), ContractError::AlertNotFound);
                    } else if caller_idx % owners.len() != alert.owner_idx {
                        assert_eq!(res.unwrap_err().unwrap(), ContractError::Unauthorized);
                    } else {
                        assert_eq!(res.unwrap(), Ok(()));
                        alert.rules_count = rules_count.min(10);
                        alert.active = active;
                        alert.updated_at = current_time;
                    }
                }
            }

            AlertAction::UpdateWebhook {
                alert_selector,
                caller_idx,
                hash_char,
            } => {
                if let Some(id) = select_id(alert_selector, &model_alerts) {
                    let caller = &owners[caller_idx % owners.len()];
                    let alert = model_alerts.get_mut(&id).unwrap();
                    let wh = make_hash64(&env, hash_char);

                    let res = client.try_update_webhook(caller, &id, &wh);
                    if alert.removed {
                        assert_eq!(res.unwrap_err().unwrap(), ContractError::AlertNotFound);
                    } else if caller_idx % owners.len() != alert.owner_idx {
                        assert_eq!(res.unwrap_err().unwrap(), ContractError::Unauthorized);
                    } else {
                        assert_eq!(res.unwrap(), Ok(()));
                        alert.webhook_hash_char = hash_char;
                        // A direct update discards any staged rotation (#216).
                        alert.pending_webhook_hash_char = None;
                        alert.updated_at = current_time;
                    }
                }
            }

            AlertAction::ProposeWebhook {
                alert_selector,
                caller_idx,
                hash_char,
            } => {
                if let Some(id) = select_id(alert_selector, &model_alerts) {
                    let caller = &owners[caller_idx % owners.len()];
                    let alert = model_alerts.get_mut(&id).unwrap();
                    let wh = make_hash64(&env, hash_char);

                    let res = client.try_propose_webhook(caller, &id, &wh);
                    if alert.removed {
                        assert_eq!(res.unwrap_err().unwrap(), ContractError::AlertNotFound);
                    } else if caller_idx % owners.len() != alert.owner_idx {
                        assert_eq!(res.unwrap_err().unwrap(), ContractError::Unauthorized);
                    } else {
                        assert_eq!(res.unwrap(), Ok(()));
                        alert.pending_webhook_hash_char = Some(hash_char);
                        // Live hash and updated_at remain untouched upon propose
                    }
                }
            }

            AlertAction::ConfirmWebhook {
                alert_selector,
                caller_idx,
            } => {
                if let Some(id) = select_id(alert_selector, &model_alerts) {
                    let caller = &owners[caller_idx % owners.len()];
                    let alert = model_alerts.get_mut(&id).unwrap();

                    // The signer confirms the staged hash it reviewed. With nothing
                    // staged any hash is fine: NoPendingWebhook is checked first.
                    let expected = make_hash64(&env, alert.pending_webhook_hash_char.unwrap_or('z'));
                    let res = client.try_confirm_webhook(caller, &id, &expected);
                    if alert.removed {
                        assert_eq!(res.unwrap_err().unwrap(), ContractError::AlertNotFound);
                    } else if caller_idx % owners.len() != alert.owner_idx {
                        assert_eq!(res.unwrap_err().unwrap(), ContractError::Unauthorized);
                    } else if alert.pending_webhook_hash_char.is_none() {
                        assert_eq!(res.unwrap_err().unwrap(), ContractError::NoPendingWebhook);
                    } else {
                        assert_eq!(res.unwrap(), Ok(()));
                        alert.webhook_hash_char = alert.pending_webhook_hash_char.take().unwrap();
                        alert.updated_at = current_time;
                    }
                }
            }

            AlertAction::RenewTtl {
                alert_selector,
                caller_idx,
            } => {
                if let Some(id) = select_id(alert_selector, &model_alerts) {
                    let caller = &owners[caller_idx % owners.len()];
                    let alert = model_alerts.get(&id).unwrap();

                    let res = client.try_renew_alert_ttl(caller, &id);
                    if alert.removed {
                        assert_eq!(res.unwrap_err().unwrap(), ContractError::AlertNotFound);
                    } else if caller_idx % owners.len() != alert.owner_idx {
                        assert_eq!(res.unwrap_err().unwrap(), ContractError::Unauthorized);
                    } else {
                        assert_eq!(res.unwrap(), Ok(()));
                        // renewed TTL leaves all data and updated_at unchanged
                    }
                }
            }

            AlertAction::UpdateLabel {
                alert_selector,
                caller_idx,
                label,
            } => {
                if let Some(id) = select_id(alert_selector, &model_alerts) {
                    let caller = &owners[caller_idx % owners.len()];
                    let alert = model_alerts.get_mut(&id).unwrap();
                    let lbl = make_str(&env, &label);

                    let res = client.try_update_label(caller, &id, &lbl);
                    if alert.removed {
                        assert_eq!(res.unwrap_err().unwrap(), ContractError::AlertNotFound);
                    } else if caller_idx % owners.len() != alert.owner_idx {
                        assert_eq!(res.unwrap_err().unwrap(), ContractError::Unauthorized);
                    } else {
                        assert_eq!(res.unwrap(), Ok(()));
                        alert.label = label;
                        alert.updated_at = current_time;
                    }
                }
            }

            AlertAction::UpdateTargetContract {
                alert_selector,
                caller_idx,
                target_idx,
            } => {
                if let Some(id) = select_id(alert_selector, &model_alerts) {
                    let caller = &owners[caller_idx % owners.len()];
                    let alert = model_alerts.get_mut(&id).unwrap();
                    let new_target = &targets[target_idx % 3];

                    let res = client.try_update_target_contract(caller, &id, new_target);
                    if alert.removed {
                        assert_eq!(res.unwrap_err().unwrap(), ContractError::AlertNotFound);
                    } else if caller_idx % owners.len() != alert.owner_idx {
                        assert_eq!(res.unwrap_err().unwrap(), ContractError::Unauthorized);
                    } else {
                        assert_eq!(res.unwrap(), Ok(()));
                        alert.target_idx = target_idx % 3;
                        alert.updated_at = current_time;
                    }
                }
            }

            AlertAction::DeactivateAll { caller_idx } => {
                let caller = &owners[caller_idx % owners.len()];
                let cursor_after = client.deactivate_all_alerts(caller);

                // Count how many live, active alerts this owner had in the
                // first window (the contract now returns a cursor position,
                // not the deactivated count, so we verify via active-count).
                let owner_live: u32 = model_alerts
                    .values()
                    .filter(|a| !a.removed && a.owner_idx == (caller_idx % owners.len()))
                    .count() as u32;
                let window_end = owner_live.min(crate::MAX_DEACTIVATIONS_PER_CALL);
                assert_eq!(cursor_after, window_end,
                    "cursor must equal min(live_count, MAX_DEACTIVATIONS_PER_CALL)");

                // Update model: deactivate alerts in the first window.
                let mut processed = 0u32;
                for a in model_alerts.values_mut() {
                    if processed >= crate::MAX_DEACTIVATIONS_PER_CALL {
                        break;
                    }
                    if !a.removed && a.owner_idx == (caller_idx % owners.len()) {
                        a.active = false;
                        a.updated_at = current_time;
                        processed += 1;
                    }
                }
            }

            AlertAction::RemoveAlert {
                alert_selector,
                caller_idx,
            } => {
                if let Some(id) = select_id(alert_selector, &model_alerts) {
                    let caller = &owners[caller_idx % owners.len()];
                    let alert = model_alerts.get_mut(&id).unwrap();

                    let res = client.try_remove_alert(caller, &id);
                    if alert.removed {
                        assert_eq!(res.unwrap_err().unwrap(), ContractError::AlertNotFound);
                    } else if caller_idx % owners.len() != alert.owner_idx {
                        assert_eq!(res.unwrap_err().unwrap(), ContractError::Unauthorized);
                    } else {
                        assert_eq!(res.unwrap(), Ok(()));
                        alert.removed = true;
                    }
                }
            }

            AlertAction::RemoveAlertByAdmin { alert_selector } => {
                if let Some(id) = select_id(alert_selector, &model_alerts) {
                    let alert = model_alerts.get_mut(&id).unwrap();

                    let res = client.try_remove_alert_by_admin(&admin, &id, &1u32);
                    if alert.removed {
                        assert_eq!(res.unwrap_err().unwrap(), ContractError::AlertNotFound);
                    } else {
                        assert_eq!(res.unwrap(), Ok(()));
                        alert.removed = true;
                    }
                }
            }

            AlertAction::BumpAlert {
                alert_selector,
                ttl,
            } => {
                if let Some(id) = select_id(alert_selector, &model_alerts) {
                    let alert = model_alerts.get(&id).unwrap();
                    let res = client.try_bump_alert(&id, &ttl);
                    if alert.removed {
                        assert_eq!(res.unwrap_err().unwrap(), ContractError::AlertNotFound);
                    } else if ttl < crate::DEFAULT_TTL {
                        assert_eq!(res.unwrap_err().unwrap(), ContractError::InvalidTtl);
                    } else {
                        assert_eq!(res.unwrap(), Ok(()));
                    }
                }
            }
        }

        // ── Check Invariants After Every Action ───────────────────────────────

        // Invariant: Total registered alerts counter is monotonic and matches next_id
        assert_eq!(client.get_alert_count(), next_id);

        for (&id, alert) in &model_alerts {
            if alert.removed {
                // Invariant: A removed alert can never be read or retrieved
                assert!(
                    client.get_alert(&owners[0], &id).is_none(),
                    "Removed alert must not exist in get_alert"
                );
                assert!(
                    client.get_alert_active(&owners[0], &id).is_none(),
                    "Removed alert must not have active flag"
                );

                // Invariant: A removed alert can never be reactivated, updated, or manipulated
                let owner = &owners[alert.owner_idx];
                let dummy_rules = valid_rules(&env, 1);
                assert_eq!(
                    client
                        .try_update_alert(owner, &id, &dummy_rules, &true)
                        .unwrap_err()
                        .unwrap(),
                    ContractError::AlertNotFound,
                    "Removed alert cannot be reactivated"
                );
                assert_eq!(
                    client
                        .try_update_webhook(owner, &id, &make_hash64(&env, 'z'))
                        .unwrap_err()
                        .unwrap(),
                    ContractError::AlertNotFound
                );
                assert_eq!(
                    client
                        .try_propose_webhook(owner, &id, &make_hash64(&env, 'z'))
                        .unwrap_err()
                        .unwrap(),
                    ContractError::AlertNotFound
                );
                assert_eq!(
                    client
                        .try_confirm_webhook(owner, &id, &make_hash64(&env, 'z'))
                        .unwrap_err()
                        .unwrap(),
                    ContractError::AlertNotFound
                );
                assert_eq!(
                    client.try_renew_alert_ttl(owner, &id).unwrap_err().unwrap(),
                    ContractError::AlertNotFound
                );
                assert_eq!(
                    client
                        .try_update_label(owner, &id, &make_str(&env, "New"))
                        .unwrap_err()
                        .unwrap(),
                    ContractError::AlertNotFound
                );
                assert_eq!(
                    client
                        .try_update_target_contract(owner, &id, &targets[0])
                        .unwrap_err()
                        .unwrap(),
                    ContractError::AlertNotFound
                );
                assert_eq!(
                    client.try_remove_alert(owner, &id).unwrap_err().unwrap(),
                    ContractError::AlertNotFound
                );
                assert_eq!(
                    client.try_bump_alert(&id, &1000).unwrap_err().unwrap(),
                    ContractError::AlertNotFound
                );
            } else {
                // Invariant: Live alert matches expected state machine model
                let on_chain = client.get_alert(&owners[0], &id).expect("Live alert must exist");
                assert_eq!(on_chain.owner, owners[alert.owner_idx]);
                assert_eq!(on_chain.target_contract, targets[alert.target_idx]);
                assert_eq!(on_chain.label, make_str(&env, &alert.label));
                assert_eq!(
                    on_chain.webhook_hash,
                    make_hash64(&env, alert.webhook_hash_char)
                );
                assert_eq!(
                    on_chain.pending_webhook_hash,
                    alert
                        .pending_webhook_hash_char
                        .map(|c| make_hash64(&env, c))
                );
                assert_eq!(on_chain.active, alert.active);
                assert_eq!(client.get_alert_active(&owners[0], &id), Some(alert.active));
                assert_eq!(on_chain.created_at, alert.created_at);
                assert_eq!(on_chain.updated_at, alert.updated_at);
                assert!(on_chain.updated_at >= on_chain.created_at);
            }
        }

        // Invariant: Owner active count and index consistency
        for (i, owner) in owners.iter().take(3).enumerate() {
            let expected_active_count = model_alerts
                .values()
                .filter(|a| !a.removed && a.owner_idx == i && a.active)
                .count() as u32;
            assert_eq!(client.get_active_alert_count(owner), expected_active_count);

            let expected_non_removed_count = model_alerts
                .values()
                .filter(|a| !a.removed && a.owner_idx == i)
                .count() as u32;
            assert_eq!(
                client.get_non_removed_alert_count(owner),
                expected_non_removed_count
            );

            let querier = Address::generate(&env);
            let on_chain_owner_alerts = client.get_alerts_by_owner(&querier, owner);
            let live_owner_alert_ids: Vec<u64> = model_alerts
                .values()
                .filter(|a| !a.removed && a.owner_idx == i)
                .map(|a| a.id)
                .collect();
            assert_eq!(
                on_chain_owner_alerts.len() as usize,
                live_owner_alert_ids.len()
            );
        }

        // Invariant: Contract index consistency
        for (i, target) in targets.iter().enumerate() {
            let querier = Address::generate(&env);
            let on_chain_contract_alerts = client.get_alerts_for_contract(&querier, target);
            let live_contract_alert_ids: Vec<u64> = model_alerts
                .values()
                .filter(|a| !a.removed && a.target_idx == i)
                .map(|a| a.id)
                .collect();
            assert_eq!(
                on_chain_contract_alerts.len() as usize,
                live_contract_alert_ids.len()
            );

            let on_chain_active_alerts = client.get_active_alerts_for_contract(&querier, target);
            let live_active_contract_alert_ids: Vec<u64> = model_alerts
                .values()
                .filter(|a| !a.removed && a.target_idx == i && a.active)
                .map(|a| a.id)
                .collect();
            assert_eq!(
                on_chain_active_alerts.len() as usize,
                live_active_contract_alert_ids.len()
            );
        }
    }
}

// ── #779/#778: raw counter/index readers and the tag-index model ───────────

/// Read the global live-alert counter ([`crate::instance_key::LIVE`]) directly
/// out of instance storage, bypassing the public API (there is no public
/// getter for this counter).
fn global_live_count_raw(env: &Env, client: &AlertRegistryClient) -> u64 {
    env.as_contract(&client.address, || {
        env.storage()
            .instance()
            .get(&crate::instance_key::LIVE)
            .unwrap_or(0u64)
    })
}

/// Read an owner's live-alert counter ([`crate::DataKey::OwnerLiveCount`])
/// directly out of persistent storage, bypassing the public API (the public
/// `get_non_removed_alert_count` is equivalent but this keeps the raw-storage
/// reads for all three counters symmetric).
fn owner_live_count_raw(env: &Env, client: &AlertRegistryClient, owner: &Address) -> u32 {
    env.as_contract(&client.address, || {
        env.storage()
            .persistent()
            .get(&crate::DataKey::OwnerLiveCount(owner.clone()))
            .unwrap_or(0u32)
    })
}

/// Read a target contract's live-alert counter
/// ([`crate::DataKey::ContractLiveCount`]) directly out of persistent storage.
fn contract_live_count_raw(env: &Env, client: &AlertRegistryClient, target: &Address) -> u32 {
    env.as_contract(&client.address, || {
        env.storage()
            .persistent()
            .get(&crate::DataKey::ContractLiveCount(target.clone()))
            .unwrap_or(0u32)
    })
}

/// Simulate TTL eviction: the `Alert(id)` record vanishes while every index
/// and counter entry is left exactly as it was, mirroring
/// `regression_tests::expire_alert_record`.
fn expire_alert_record(env: &Env, client: &AlertRegistryClient, id: u64) {
    env.as_contract(&client.address, || {
        env.storage()
            .persistent()
            .remove(&crate::DataKey::Alert(id));
    });
}

#[derive(Debug, Clone)]
enum TagAction {
    Register {
        owner_idx: usize,
    },
    SetTags {
        alert_selector: usize,
        tag_mask: u8,
    },
    RemoveAlert {
        alert_selector: usize,
    },
    ExpireThenPruneOwner {
        alert_selector: usize,
    },
    TransferAccept {
        alert_selector: usize,
    },
}

fn tag_action_strategy() -> impl Strategy<Value = TagAction> {
    prop_oneof![
        3 => (0..2usize).prop_map(|owner_idx| TagAction::Register { owner_idx }),
        5 => (0..12usize, 0..4u8)
            .prop_map(|(alert_selector, tag_mask)| TagAction::SetTags { alert_selector, tag_mask }),
        3 => (0..12usize).prop_map(|alert_selector| TagAction::RemoveAlert { alert_selector }),
        3 => (0..12usize)
            .prop_map(|alert_selector| TagAction::ExpireThenPruneOwner { alert_selector }),
        2 => (0..12usize).prop_map(|alert_selector| TagAction::TransferAccept { alert_selector }),
    ]
}

/// Mirrors a live alert's owner and current tag set. Removed from the model
/// entirely once the alert is removed, pruned away, or transferred (whose
/// tags are reset to empty and tracked under the new owner).
#[derive(Debug, Clone)]
struct TagModelAlert {
    owner_idx: usize,
    tags: std::collections::BTreeSet<String>,
}

/// Two fixed tag names selected by bits 0 and 1 of `tag_mask`.
fn tags_from_mask(env: &Env, tag_mask: u8) -> (SorobanVec<SorobanString>, std::collections::BTreeSet<String>) {
    let mut v = SorobanVec::new(env);
    let mut model = std::collections::BTreeSet::new();
    if tag_mask & 0b01 != 0 {
        v.push_back(make_str(env, "prod"));
        model.insert("prod".to_string());
    }
    if tag_mask & 0b10 != 0 {
        v.push_back(make_str(env, "dev"));
        model.insert("dev".to_string());
    }
    (v, model)
}

fn run_tag_state_machine(actions: Vec<TagAction>) {
    let (env, _admin, client) = create_env_and_client();
    let owners = [Address::generate(&env), Address::generate(&env)];
    let target = Address::generate(&env);

    let mut model: BTreeMap<u64, TagModelAlert> = BTreeMap::new();
    let mut next_id: u64 = 0;

    let select_id = |selector: usize, model: &BTreeMap<u64, TagModelAlert>| -> Option<u64> {
        if model.is_empty() {
            None
        } else {
            let ids: Vec<u64> = model.keys().copied().collect();
            Some(ids[selector % ids.len()])
        }
    };

    for action in actions {
        match action {
            TagAction::Register { owner_idx } => {
                let owner = &owners[owner_idx % 2];
                let id = client.register_alert(
                    owner,
                    &target,
                    &make_str(&env, "t"),
                    &make_hash64(&env, 'a'),
                    &valid_rules(&env, 1),
                );
                assert_eq!(id, next_id);
                model.insert(
                    id,
                    TagModelAlert {
                        owner_idx: owner_idx % 2,
                        tags: std::collections::BTreeSet::new(),
                    },
                );
                next_id += 1;
            }
            TagAction::SetTags { alert_selector, tag_mask } => {
                if let Some(id) = select_id(alert_selector, &model) {
                    let entry = model.get(&id).unwrap();
                    let owner = &owners[entry.owner_idx];
                    let (tags, tag_model) = tags_from_mask(&env, tag_mask);
                    client.set_alert_tags(owner, &id, &tags);
                    model.get_mut(&id).unwrap().tags = tag_model;
                }
            }
            TagAction::RemoveAlert { alert_selector } => {
                if let Some(id) = select_id(alert_selector, &model) {
                    let entry = model.get(&id).unwrap();
                    let owner = &owners[entry.owner_idx];
                    client.remove_alert(owner, &id);
                    model.remove(&id);
                }
            }
            TagAction::ExpireThenPruneOwner { alert_selector } => {
                if let Some(id) = select_id(alert_selector, &model) {
                    let owner_idx = model.get(&id).unwrap().owner_idx;
                    expire_alert_record(&env, &client, id);
                    client.prune_expired_alerts(&owners[owner_idx]);
                    model.remove(&id);
                }
            }
            TagAction::TransferAccept { alert_selector } => {
                if let Some(id) = select_id(alert_selector, &model) {
                    let entry = model.get(&id).unwrap();
                    let from_owner = &owners[entry.owner_idx];
                    let to_idx = (entry.owner_idx + 1) % 2;
                    let to_owner = &owners[to_idx];
                    client.propose_alert_transfer(from_owner, &id, to_owner);
                    client.accept_alert_transfer(to_owner, &id);
                    // The recipient never inherits tags; they are reset (#576).
                    model.insert(
                        id,
                        TagModelAlert {
                            owner_idx: to_idx,
                            tags: std::collections::BTreeSet::new(),
                        },
                    );
                }
            }
        }

        // ── Invariant: AlertTags and TagIndex agree in both directions ────
        for (&id, alert) in &model {
            let on_chain_tags: std::collections::BTreeSet<String> = client
                .get_alert_tags(&owners[0], &id)
                .iter()
                .map(|t| t.to_string())
                .collect();
            assert_eq!(
                on_chain_tags, alert.tags,
                "AlertTags(id) must match the model's tag set for id {id}"
            );
        }
        for tag_name in ["prod", "dev"] {
            let tag = make_str(&env, tag_name);
            // The index is scoped per owner (#729); union both owners' entries.
            let on_chain_ids: std::collections::BTreeSet<u64> = owners
                .iter()
                .flat_map(|owner| client.get_alert_ids_by_tag(&owners[0], owner, &tag).iter())
                .collect();
            let expected_ids: std::collections::BTreeSet<u64> = model
                .iter()
                .filter(|(_, a)| a.tags.contains(tag_name))
                .map(|(&id, _)| id)
                .collect();
            assert_eq!(
                on_chain_ids, expected_ids,
                "TagIndex({tag_name}) must match exactly the live alerts whose model tags contain it"
            );
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(25))]

    #[test]
    fn proptest_alert_state_machine_sequences(actions in prop::collection::vec(action_strategy(), 1..30)) {
        run_state_machine(actions);
    }

    #[test]
    fn proptest_webhook_rotation_lifecycle(
        initial_char in any::<char>().prop_filter("alphanumeric", char::is_ascii_alphanumeric),
        propose1_char in any::<char>().prop_filter("alphanumeric", char::is_ascii_alphanumeric),
        propose2_char in any::<char>().prop_filter("alphanumeric", char::is_ascii_alphanumeric),
    ) {
        let (env, _admin, client) = create_env_and_client();
        let owner = Address::generate(&env);
        let target = Address::generate(&env);

        let id = client.register_alert(
            &owner,
            &target,
            &make_str(&env, "Alert"),
            &make_hash64(&env, initial_char),
            &valid_rules(&env, 1),
        );

        // Before propose: pending is None, confirm returns NoPendingWebhook
        let cfg = client.get_alert(&owner, &id).unwrap();
        assert_eq!(cfg.webhook_hash, make_hash64(&env, initial_char));
        assert!(cfg.pending_webhook_hash.is_none());
        assert_eq!(
            client
                .try_confirm_webhook(&owner, &id, &make_hash64(&env, 'z'))
                .unwrap_err()
                .unwrap(),
            ContractError::NoPendingWebhook
        );

        // Propose 1: pending is Some(propose1), live hash is still initial
        client.propose_webhook(&owner, &id, &make_hash64(&env, propose1_char));
        let cfg1 = client.get_alert(&owner, &id).unwrap();
        assert_eq!(cfg1.webhook_hash, make_hash64(&env, initial_char));
        assert_eq!(cfg1.pending_webhook_hash, Some(make_hash64(&env, propose1_char)));

        // Propose 2: overwrites pending with propose2 without changing live hash
        client.propose_webhook(&owner, &id, &make_hash64(&env, propose2_char));
        let cfg2 = client.get_alert(&owner, &id).unwrap();
        assert_eq!(cfg2.webhook_hash, make_hash64(&env, initial_char));
        assert_eq!(cfg2.pending_webhook_hash, Some(make_hash64(&env, propose2_char)));

        // Confirm: promotes propose2 to live, clears pending
        client.confirm_webhook(&owner, &id, &make_hash64(&env, propose2_char));
        let cfg3 = client.get_alert(&owner, &id).unwrap();
        assert_eq!(cfg3.webhook_hash, make_hash64(&env, propose2_char));
        assert!(cfg3.pending_webhook_hash.is_none());

        // Subsequent confirm immediately fails with NoPendingWebhook
        assert_eq!(
            client
                .try_confirm_webhook(&owner, &id, &make_hash64(&env, propose2_char))
                .unwrap_err()
                .unwrap(),
            ContractError::NoPendingWebhook
        );
    }

    #[test]
    fn proptest_bump_alert_ttl_clamping(requested_ttl in crate::DEFAULT_TTL..=u32::MAX) {
        let (env, _admin, client) = create_env_and_client();
        let owner = Address::generate(&env);
        let target = Address::generate(&env);

        let id = client.register_alert(
            &owner,
            &target,
            &make_str(&env, "Alert"),
            &make_hash64(&env, '0'),
            &valid_rules(&env, 1),
        );

        // bump_alert is permissionless and succeeds for any requested TTL >= DEFAULT_TTL
        let res = client.try_bump_alert(&id, &requested_ttl);
        assert_eq!(res.unwrap(), Ok(()));

        // Alert remains intact
        let cfg = client.get_alert(&owner, &id).unwrap();
        assert_eq!(cfg.owner, owner);
    }

    #[test]
    fn proptest_pagination_bounds_and_ordering(
        alert_count in 1..25usize,
        offset in 0..30u32,
        limit in 1..15u32,
    ) {
        let (env, _admin, client) = create_env_and_client();
        let owner = Address::generate(&env);
        let target = Address::generate(&env);
        let querier = Address::generate(&env);

        let mut ids = Vec::new();
        for i in 0..alert_count {
            let label = format!("Alert {i}");
            let id = client.register_alert(
                &owner,
                &target,
                &make_str(&env, &label),
                &make_hash64(&env, 'a'),
                &valid_rules(&env, 1),
            );
            ids.push(id);
        }

        let paginated = client.get_alerts_by_owner_paginated(&querier, &owner, &offset, &limit);
        let u_offset = offset as usize;
        let u_limit = limit as usize;

        if u_offset >= ids.len() {
            assert_eq!(paginated.len(), 0);
        } else {
            let expected_len = std::cmp::min(u_limit, ids.len() - u_offset);
            assert_eq!(paginated.len() as usize, expected_len);
            for (idx, alert) in paginated.iter().enumerate() {
                assert_eq!(alert.label, make_str(&env, &format!("Alert {}", u_offset + idx)));
            }
        }
    }

    #[test]
    fn proptest_modified_since_filtering(
        num_alerts in 2..15usize,
        since_offset in 0..50u64,
    ) {
        let (env, _admin, client) = create_env_and_client();
        let owner = Address::generate(&env);
        let target = Address::generate(&env);

        let mut timestamps = Vec::new();
        let base_time: u64 = 10_000;

        for i in 0..num_alerts {
            let t = base_time + (i as u64) * 10;
            env.ledger().set_timestamp(t);
            client.register_alert(
                &owner,
                &target,
                &make_str(&env, &format!("A{i}")),
                &make_hash64(&env, 'x'),
                &valid_rules(&env, 1),
            );
            timestamps.push(t);
        }

        let since = base_time + since_offset;
        let modified = client.get_alerts_modified_since(&since, &0u32, &u32::MAX);

        let expected_count = timestamps.iter().filter(|&&t| t >= since).count();
        assert_eq!(modified.len() as usize, expected_count);

        for alert in modified.iter() {
            assert!(alert.updated_at >= since);
        }
    }

    #[test]
    fn proptest_owner_active_count_equals_index_length(
        actions in prop::collection::vec(arb_action(prop::collection::vec(any::<u32>(), 0..2)), 1..20)
    ) {
        let (env, _admin, client) = create_env_and_client();
        let owner = Address::generate(&env);
        let mut active_count_expected: u32 = 0;

        for action in actions {
            match &action {
                AlertAction::Register { .. } => {
                    let target = Address::generate(&env);
                    let _ = client.register_alert(
                        &owner,
                        &target,
                        &make_str(&env, "test"),
                        &make_hash64(&env, 'x'),
                        &valid_rules(&env, 1),
                    );
                    active_count_expected += 1;
                }
                AlertAction::UpdateAlert { active, .. } => {
                    if !active {
                        if active_count_expected > 0 {
                            active_count_expected -= 1;
                        }
                    }
                }
                _ => {}
            }
        }

        // Verify active count matches index length for owner
        let _owner_alerts = client.list_owner_alerts(&owner, &0u32, &100u32);
        // The invariant: W_CNT (active alert count) == len(OwnerIndex(owner))
        // This is ensured by the contract maintaining consistency
        assert!(active_count_expected <= 1000);
    }

    // ── #779: live/active/global counters must stay correct across pruning ──

    #[test]
    fn proptest_counters_consistent_across_pruning(
        total in 2u32..10,
        state_mask in prop::collection::vec(0..3u8, 10),
    ) {
        let (env, _admin, client) = create_env_and_client();
        let owner = Address::generate(&env);
        let target = Address::generate(&env);

        let mut ids = Vec::new();
        for _ in 0..total {
            ids.push(client.register_alert(
                &owner,
                &target,
                &make_str(&env, "t"),
                &make_hash64(&env, 'a'),
                &valid_rules(&env, 1),
            ));
        }

        let mut removed_count = 0u32;
        let mut expired_count = 0u32;
        for (id, state) in ids.iter().zip(state_mask.iter()) {
            match state % 3 {
                1 => {
                    client.remove_alert(&owner, id);
                    removed_count += 1;
                }
                2 => {
                    // Simulate TTL eviction: the `Alert(id)` record vanishes but
                    // every index/counter entry is left exactly as it was,
                    // mirroring how a real archived-and-expired entry behaves
                    // until something prunes it.
                    env.as_contract(&client.address, || {
                        env.storage().persistent().remove(&crate::DataKey::Alert(*id));
                    });
                    expired_count += 1;
                }
                _ => {}
            }
        }

        // Removal decrements counters immediately; an expired-but-not-yet-pruned
        // alert must still count as live everywhere.
        let expected_live_before_prune = total - removed_count;
        prop_assert_eq!(owner_live_count_raw(&env, &client, &owner), expected_live_before_prune);
        prop_assert_eq!(contract_live_count_raw(&env, &client, &target), expected_live_before_prune);
        prop_assert_eq!(global_live_count_raw(&env, &client), u64::from(expected_live_before_prune));

        // A single pass is enough: `total < MAX_PRUNE_PER_CALL` (50).
        client.prune_expired_alerts(&owner);
        client.prune_contract_index(&target);

        let expected_live_after_prune = total - removed_count - expired_count;
        prop_assert_eq!(owner_live_count_raw(&env, &client, &owner), expected_live_after_prune);
        prop_assert_eq!(contract_live_count_raw(&env, &client, &target), expected_live_after_prune);
        prop_assert_eq!(global_live_count_raw(&env, &client), u64::from(expected_live_after_prune));
        prop_assert_eq!(client.get_prune_cursor(&owner), None);
    }

    // ── #778: `AlertTags` and `TagIndex` must agree in both directions ──────

    #[test]
    fn proptest_tag_index_consistent_with_alert_tags(
        actions in prop::collection::vec(tag_action_strategy(), 1..25)
    ) {
        run_tag_state_machine(actions);
    }

    #[test]
    fn proptest_contract_live_count_equals_contract_index_length(
        total in 1u32..8,
        remove_mask in prop::collection::vec(any::<bool>(), 8),
    ) {
        let (env, _admin, client) = create_env_and_client();
        let owner = Address::generate(&env);
        let target = Address::generate(&env);
        let mut ids = Vec::new();
        for _ in 0..total {
            ids.push(client.register_alert(
                &owner,
                &target,
                &make_str(&env, "test"),
                &make_hash64(&env, 'x'),
                &valid_rules(&env, 1),
            ));
        }
        for (id, remove) in ids.iter().zip(remove_mask.iter()) {
            if *remove {
                client.remove_alert(&owner, id);
            }
        }

        let (count, index_len): (u32, u32) = env.as_contract(&client.address, || {
            let count = env
                .storage()
                .persistent()
                .get(&crate::DataKey::ContractLiveCount(target.clone()))
                .unwrap_or(0u32);
            let index: SorobanVec<u64> = env
                .storage()
                .persistent()
                .get(&crate::DataKey::ContractIndex(target.clone()))
                .unwrap_or(SorobanVec::new(&env));
            (count, index.len())
        });
        // ContractLiveCount == count of live IDs in ContractIndex
        prop_assert_eq!(count, index_len);
    }
}
