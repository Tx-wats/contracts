# Alert Owner's Lifecycle Guide

This guide puts the rules for an alert's TTL, snooze, expiry, admin suspension
and ownership transfer in one place, with a state diagram and renewal advice.
Each rule links to the function reference for details. The definition of
"active" is decided in [ADR 0002](adr/0002-alert-activity-model.md); storage
details are in [ttl.md](ttl.md).

Ledgers close about every 5 seconds. Durations below are approximate.

| Constant | Ledgers | Approx. time |
|---|---|---|
| `DEFAULT_TTL` | 17 280 | ~24 hours |
| `ALERT_TRANSFER_EXPIRY_LEDGERS` | 120 960 | ~7 days |
| `MAX_TTL` | 535 680 | ~31 days |

---

## 1. The four ways an alert stops firing

An alert is **active** only when all of these hold at the current ledger `L`
(see ADR 0002):

1. the alert exists (not removed, not archived);
2. its owner flag `active` is `true`;
3. it is not admin-suspended;
4. it is not snoozed (`L < SnoozeUntil`);
5. it is not expired (`L >= active_until_ledger`, when an expiry is set).

The mechanisms combine with AND. None overrides another, except that admin
suspension blocks the owner from setting the flag back to `true`.

| Mechanism | Set by | Cleared by | Frees quota? |
|---|---|---|---|
| Owner flag (`set_alert_active`) | owner | owner | No |
| Snooze (`snooze_alert`) | owner | time passes `until`, or owner calls with a past/current ledger | No |
| Expiry (`set_alert_expiry`) | owner | owner (`None`), or pruning after the record is gone | No |
| Admin suspension (`deactivate_alert_by_admin`) | admin | admin (`unlock_alert_by_admin`) | No |

Only removal or pruning frees a per-owner, per-contract or global quota slot.
Pausing an alert does not free its slot.

---

## 2. State diagram

```mermaid
stateDiagram-v2
    [*] --> Active: register_alert
    Active --> Inactive: set_alert_active(false) / deactivate_all_alerts
    Inactive --> Active: set_alert_active(true)
    Active --> Snoozed: snooze_alert(until > now)
    Snoozed --> Active: until reached, or snooze_alert(<= now)
    Active --> Expired: active_until_ledger reached
    Expired --> Active: set_alert_expiry(later ledger or None)
    Active --> Suspended: deactivate_alert_by_admin
    Inactive --> Suspended: deactivate_alert_by_admin
    Suspended --> Inactive: unlock_alert_by_admin (owner must reactivate)
    Active --> Archived: no write or renewal for the TTL
    Inactive --> Archived: no write or renewal for the TTL
    Archived --> Active: restore (RestoreFootprintOp, fee-paying)
    Active --> Removed: remove_alert / remove_alert_by_admin
    Inactive --> Removed: remove_alert / remove_alert_by_admin
    Removed --> [*]: tombstone expires after ~7 days
```

Notes on the diagram:

- **Snoozed** and **Expired** are time-based. The owner flag does not change,
  so when either ends the alert returns to whatever the flag and suspension
  say. An alert that is snoozed or expired while inactive stays inactive.
- **Suspended** forces the flag to `false`. Unlocking does not reactivate the
  alert; the owner must call `set_alert_active(true)`.
- **Archived** is a storage state, not a business state. The record is not
  deleted. Once archived, the alert reads as absent until it is restored for a
  fee. See [Renewal](#4-renewal-and-ttl).

---

## 3. Rules by mechanism

### Snooze

- `snooze_alert(caller, id, until_ledger)` is owner-only and does not change
  the owner flag.
- `until_ledger <= current ledger` clears the snooze early.
- The snooze key gets a TTL of `min(until - now, 241 920 ledgers)`, about
  14 days. A longer snooze only survives if the alert is renewed in the
  meantime. Renewals extend `SnoozeUntil` along with the alert.

### Expiry

- `set_alert_expiry(caller, id, Some(ledger))` requires `ledger > now`;
  otherwise it returns `InvalidAlertExpiry`.
- An expired alert is reported as inactive by the active getters and is
  excluded from sync results. Its record is not modified or removed.
- To make an expired alert active again, set a later expiry or pass `None`.
  The owner flag must already be `true`.

### Admin suspension

- Only an admin can suspend (`deactivate_alert_by_admin`) or unlock
  (`unlock_alert_by_admin`). The owner cannot clear suspension.
- While suspended, `set_alert_active(true)` fails with `AlertSuspended`.
- Unlocking does not change the owner flag. Suspension is a property of the
  alert, not of the owner.

### Ownership transfer

Transfers take two steps. Nothing changes until the recipient accepts.

```mermaid
stateDiagram-v2
    [*] --> Proposed: propose_alert_transfer (owner)
    Proposed --> Proposed: propose again (replaces the earlier proposal)
    Proposed --> Owned_by_recipient: accept_alert_transfer (recipient, before expiry)
    Proposed --> Owned_by_owner: reject_alert_transfer (recipient)
    Proposed --> Owned_by_owner: cancel_alert_transfer (owner)
    Proposed --> Stale: expiry ledger passed
    Stale --> Owned_by_owner: cancel or re-propose
```

- **Propose** extends the alert's TTL to at least `ALERT_TRANSFER_EXPIRY_LEDGERS`
  (~7 days), so the alert cannot archive while the proposal is open.
- **Accept** moves the alert and charges the recipient's per-owner quota, which
  is checked at acceptance, not at proposal. The recipient gets a clean start:
  tags, snooze and expiry are cleared (#576). **Admin suspension is not
  cleared**, so a suspended alert stays suspended after transfer.
- **Accept** resets the alert's TTL to `DEFAULT_TTL` (~24 hours). The new owner
  must renew right away (see [Renewal](#4-renewal-and-ttl)).
- A stale proposal can no longer be accepted (`TransferExpired`). It still
  appears in `get_pending_alert_transfer` until cancelled or replaced.

### Removal

- `remove_alert` deletes the record and leaves a `RemovedAlert` tombstone for
  about 7 days so incremental sync can report the removal. Clients whose sync
  cursor is older than `get_min_sync_ledger()` must do a full resync.
- If the record has already been archived but the ID is still in the owner's
  index, `remove_alert` cleans up the dangling entry and releases the quota.

---

## 4. Renewal and TTL

An alert is archived `DEFAULT_TTL` (~24 hours) after its last write. Reads do
not extend it. Without renewal, a registered alert disappears within a day.

| Goal | Call | Who may call | Effect |
|---|---|---|---|
| Keep an alert alive for the maximum time | `renew_alert_ttl_for(caller, id, MAX_TTL)` | Owner | Extends the alert, indexes and side keys to ~31 days. Data unchanged. |
| Keep alive by default (24 h) | `renew_alert_ttl(caller, id)` | Owner | Extends to ~24 hours only. Too short for an unattended alert. |
| Keep alive without owner auth | `bump_alert(id, MAX_TTL)` | Anyone | Same extension, permissionless. Data unchanged. |
| Change content | `update_alert` | Owner | Rewrites the alert and bumps `revision`. This is **not** a keep-alive. |

**Recommended practice** (opinion, based on the limits above):

1. Renew with `renew_alert_ttl_for(…, MAX_TTL)`, not `renew_alert_ttl`.
2. Renew at least every 14 days. That leaves a margin of about 17 days under
   the ~31-day maximum for a missed run.
3. Renew immediately after `accept_alert_transfer`, since the TTL drops to
   ~24 hours on accept.
4. A snooze or expiry longer than ~14 days is only carried by renewals. Keep
   renewing the alert for as long as the snooze or expiry runs.
5. Monitor with `get_alert_status` or `get_alert_expiry` rather than relying on
   a read succeeding. An archived alert reads as absent, which can look like
   removal.
6. The contract instance has its own TTL. `bump_instance_ttl` is permissionless
   and should be kept running. If the instance is archived, every alert is
   unreachable.

---

## 5. Checking an alert's state

`get_alert_status(querier, id)` returns everything in one call:

- `is_currently_active`: the full ADR 0002 check;
- `is_suspended`, `snoozed_until_ledger`, `expires_at_ledger`;
- `pending_transfer`, `webhook_proposal_ledger`.

`get_alert_active` returns only the stored owner flag. Use it only if you also
check suspension, snooze and expiry.

---

## 6. Known discrepancies

These are not documented as intended behavior. Check them before relying on the
behavior described above.

- **Paged active getter ignores suspension and expiry.**
  `get_active_contract_alerts_paginated` and `get_active_contract_alerts_paged`
  filter out snoozed alerts only. ADR 0002 requires them to apply the full
  definition. An expired or suspended alert can appear in those results.
  `get_active_alerts_for_contract` applies the full definition.
- **Suspension leaves the owner's active count too high.** In
  `deactivate_alert_by_admin`, the active count is read after the flag has
  already been set to `false`, so the decrement is skipped. The same function
  emits `admin_off` twice when suspending, and also emits it when the alert was
  already suspended.
- **Expiry boundary.** The code treats an alert as expired at
  `ledger == active_until_ledger`. ADR 0002 says expired only when
  `ledger > active_until_ledger`. The code is what runs.
