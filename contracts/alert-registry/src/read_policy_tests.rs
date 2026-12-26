//! Table-driven check of the read-access policy: every getter is listed once,
//! marked gated or public, and exercised against a registered watcher and a
//! stranger. See "Read access policy" in `docs/alert-registry.md`.
#![allow(deprecated)]

use super::*;
use soroban_sdk::{testutils::Address as _, vec, Address, BytesN, Env, String};
use watcher_registry::{WatcherRegistry, WatcherRegistryClient};

/// `Ok(())` if the read succeeded, otherwise the contract error it returned.
type ReadResult = Result<(), ContractError>;

/// One read, called as `(client, querier, subject, config_id)`. `subject` is the
/// owner or target contract for reads keyed by one; `config_id` is used by reads
/// keyed by alert ID. Reads that take neither ignore them.
type Read = fn(&AlertRegistryClient<'_>, &Address, &Address, u64) -> ReadResult;

/// Collapse a `try_` client result into the contract's own error, if any.
fn outcome<T, E, F>(r: Result<Result<T, E>, Result<ContractError, F>>) -> ReadResult {
    match r {
        Ok(_) => Ok(()),
        Err(Ok(e)) => Err(e),
        Err(Err(_)) => panic!("read failed at the host level, not with a contract error"),
    }
}

#[test]
fn test_read_access_policy_table() {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let alert_id = env.register(AlertRegistry, (&admin,));
    let watcher_id = env.register(WatcherRegistry, (&admin,));
    let alert_client = AlertRegistryClient::new(&env, &alert_id);
    let watcher_client = WatcherRegistryClient::new(&env, &watcher_id);

    let watcher = Address::generate(&env);
    let stranger = Address::generate(&env);
    let owner = Address::generate(&env);
    let target = Address::generate(&env);

    let id = alert_client.register_alert(
        &owner,
        &target,
        &String::from_str(&env, "Alert"),
        &BytesN::from_array(&env, &[7u8; 32]),
        &vec![&env, String::from_str(&env, "rule:transfer")],
    );

    watcher_client.register_watcher(&admin, &watcher);
    alert_client.set_watcher_registry(&admin, &watcher_client.address);
    alert_client.set_alert_tags(&owner, &id, &vec![&env, String::from_str(&env, "prod")]);

    // `true` = gated: a stranger gets `NotAWatcher`.
    // `false` = public: a stranger gets the value like anyone else.
    let reads: &[(&str, bool, Read)] = &[
        // Gated: alert contents, and the expiry that `get_alert_status` also reports.
        ("get_alert", true, |c, q, _, id| {
            outcome(c.try_get_alert(q, &id))
        }),
        ("get_alert_active", true, |c, q, _, id| {
            outcome(c.try_get_alert_active(q, &id))
        }),
        ("get_alert_status", true, |c, q, _, id| {
            outcome(c.try_get_alert_status(q, &id))
        }),
        ("get_alert_expiry", true, |c, q, _, id| {
            outcome(c.try_get_alert_expiry(q, &id))
        }),
        ("is_alert_expired", true, |c, q, _, id| {
            outcome(c.try_is_alert_expired(q, &id))
        }),
        ("get_alert_owner", true, |c, q, _, id| {
            outcome(c.try_get_alert_owner(q, &id))
        }),
        ("get_webhook_proposal_ledger", true, |c, q, _, id| {
            outcome(c.try_get_webhook_proposal_ledger(q, &id))
        }),
        ("get_alert_active_flag", true, |c, q, _, id| {
            outcome(c.try_get_alert_active_flag(q, &id))
        }),
        ("get_alert_tags", true, |c, q, _, id| {
            outcome(c.try_get_alert_tags(q, &id))
        }),
        ("get_alert_ids_by_tag", true, |c, q, s, _| {
            let tag = String::from_str(&c.env, "prod");
            outcome(c.try_get_alert_ids_by_tag(q, s, &tag))
        }),
        ("get_alert_ids_by_tag_paginated", true, |c, q, s, _| {
            let tag = String::from_str(&c.env, "prod");
            outcome(c.try_get_alert_ids_by_tag_paginated(q, s, &tag, &0u32, &10u32))
        }),
        ("get_alerts_by_owner", true, |c, q, s, _| {
            outcome(c.try_get_alerts_by_owner(q, s))
        }),
        ("get_alerts_by_owner_paginated", true, |c, q, s, _| {
            outcome(c.try_get_alerts_by_owner_paginated(q, s, &0u32, &10u32))
        }),
        ("get_alerts_for_contract", true, |c, q, s, _| {
            outcome(c.try_get_alerts_for_contract(q, s))
        }),
        ("get_active_alerts_for_contract", true, |c, q, s, _| {
            outcome(c.try_get_active_alerts_for_contract(q, s))
        }),
        ("get_contract_alerts_paginated", true, |c, q, s, _| {
            outcome(c.try_get_contract_alerts_paginated(q, s, &0u32, &10u32))
        }),
        // Public: no querier, no alert contents. Counts are aggregates; suspension
        // and pending transfers are documented as public metadata.
        ("is_alert_suspended", false, |c, _, _, id| {
            let _ = c.is_alert_suspended(&id);
            Ok(())
        }),
        ("get_pending_alert_transfer", false, |c, _, _, id| {
            let _ = c.get_pending_alert_transfer(&id);
            Ok(())
        }),
        ("get_alert_ids_by_owner", false, |c, _, s, _| {
            let _ = c.get_alert_ids_by_owner(s);
            Ok(())
        }),
        ("get_alert_count", false, |c, _, _, _| {
            let _ = c.get_alert_count();
            Ok(())
        }),
        ("get_active_alert_count", false, |c, _, s, _| {
            let _ = c.get_active_alert_count(s);
            Ok(())
        }),
        ("get_non_removed_alert_count", false, |c, _, s, _| {
            let _ = c.get_non_removed_alert_count(s);
            Ok(())
        }),
        ("get_active_contract_alert_count", false, |c, _, s, _| {
            let _ = c.get_active_contract_alert_count(s);
            Ok(())
        }),
        ("get_min_sync_ledger", false, |c, _, _, _| {
            let _ = c.get_min_sync_ledger();
            Ok(())
        }),
        ("is_watcher_gating_enabled", false, |c, _, _, _| {
            let _ = c.is_watcher_gating_enabled();
            Ok(())
        }),
    ];

    for &(name, gated, read) in reads {
        assert_eq!(
            read(&alert_client, &watcher, &owner, id),
            Ok(()),
            "{name}: a registered watcher must be able to read"
        );

        let stranger_result = read(&alert_client, &stranger, &owner, id);
        if gated {
            assert_eq!(
                stranger_result,
                Err(ContractError::NotAWatcher),
                "{name}: a gated read must reject a non-watcher"
            );
        } else {
            assert_eq!(
                stranger_result,
                Ok(()),
                "{name}: a public read must not depend on watcher registration"
            );
        }
    }
}
