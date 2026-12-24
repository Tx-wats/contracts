# Incident Response Runbook: Compromised Admin Key

This runbook defines the emergency response procedure for operators of the **TxWatch** smart contracts (`AlertRegistry` and `WatcherRegistry`) in the event that an administrative private key is suspected or confirmed to be compromised.

---

## 1. Threat Model & Blast Radius

Understanding what an attacker can and cannot do with a compromised admin key determines the containment strategy:

### AlertRegistry
* **Admin capabilities:**
  * Rotate the admin key via `transfer_admin`.
  * Update the per-owner alert limit via `set_per_owner_alert_limit`.
  * Change the linked `WatcherRegistry` contract address via `set_watcher_registry`.
  * Delete any alert from storage via `remove_alert_by_admin`.
  * Pause and unpause the contract via `pause` / `unpause`.
  * Appoint or rotate the pause-only guardian via `set_guardian`.
* **Guardian capabilities (pause-only role):**
  * Trip the circuit-breaker via `pause`.
  * **Cannot** `unpause` — only the admin can resume the contract.
  * **Cannot** upgrade the contract, change limits, rotate the watcher registry, or remove alerts.
  * Intended for on-call operators and monitoring bots so they can halt operations without holding a key that can also upgrade the contract or change limits.
* **What an attacker CANNOT do:**
  * Register new alerts under a user's address (requires user `owner.require_auth()`).
  * Modify existing user alerts, rules, or webhook URLs (requires user `caller.require_auth()`).
  * Impersonate alert owners.
  * Unpause the contract with a compromised guardian key (guardian is pause-only).

### WatcherRegistry
* **Admin capabilities:**
  * Add new admins to the admin set via `add_admin`.
  * Remove admins from the admin set via `remove_admin`.
  * Overwrite the entire admin set with a single key via `transfer_admin`.
  * Authorize watcher nodes via `register_watcher`.
  * Deauthorize watcher nodes via `remove_watcher`, `replace_watcher`, or `clear_all_watchers`.
  * Pause and unpause the contract via `pause` / `unpause`.
  * Appoint or rotate the pause-only guardian via `set_guardian`.
* **Guardian capabilities (pause-only role):**
  * Trip the circuit-breaker via `pause`.
  * **Cannot** `unpause` — only the admin can resume the contract.
  * **Cannot** upgrade the contract, change the admin set, or register/remove watchers.
  * Intended for on-call responders and monitoring bots so they can halt operations without holding an upgrade-capable key.
* **What an attacker CANNOT do:**
  * Remove the last remaining admin (prevented on-chain by `ContractError::LastAdmin`).
  * Forge cryptographic signatures of watcher nodes.
  * Unpause the contract with a compromised guardian key (guardian is pause-only).

---

## 1a. Guardian Role (AlertRegistry and WatcherRegistry)

Both `AlertRegistry` and `WatcherRegistry` support an optional **guardian** role for on-call operators and monitoring automation that need to trip the circuit-breaker quickly without holding a full admin key. The role behaves identically on both contracts; substitute `<ALERT_REGISTRY_CONTRACT_ID>` with `<WATCHER_REGISTRY_CONTRACT_ID>` in the commands below to configure the `WatcherRegistry` guardian.

### What the guardian can do
* Call `pause` — freeze all state-mutating operations immediately.

### What the guardian cannot do
* Call `unpause` — only the admin can lift the pause.
* Call any other admin function (`transfer_admin`, `set_per_owner_alert_limit`, `remove_alert_by_admin`, `upgrade`, etc.).

This keeps the guardian's blast radius strictly limited: a compromised or misbehaving guardian can freeze the registry, but cannot drain it, retarget alerts, or seize admin control.

### Configuring the guardian

```bash
# Set the guardian (admin only)
stellar contract invoke \
  --id <ALERT_REGISTRY_CONTRACT_ID> \
  --source <ADMIN_IDENTITY> \
  --network testnet \
  -- set_guardian \
  --admin <ADMIN_ADDRESS> \
  --guardian <GUARDIAN_ADDRESS>

# Read the current guardian (unauthenticated)
stellar contract invoke \
  --id <ALERT_REGISTRY_CONTRACT_ID> \
  --network testnet \
  -- get_guardian

# Remove the guardian (admin only)
stellar contract invoke \
  --id <ALERT_REGISTRY_CONTRACT_ID> \
  --source <ADMIN_IDENTITY> \
  --network testnet \
  -- clear_guardian \
  --admin <ADMIN_ADDRESS>
```

Both `set_guardian` and `clear_guardian` emit an `("admin", "guardian")` event whose data payload is `(admin: Address, guardian: Option<Address>)` — `Some(guardian)` on set and `None` on clear. Index these events to audit guardian rotations. `WatcherRegistry` mirrors these events and errors exactly, so a single indexer can monitor both contracts.

> **Important:** Both `transfer_admin` and `accept_admin_transfer` (the two-step admin proposal flow) **automatically clear the guardian** on successful admin handover. This is a security measure to prevent a compromised admin's chosen guardian from retaining pause authority after the admin key is rotated. An `("admin", "guardian")` event with `None` payload is emitted when this occurs. The new admin must explicitly reconfigure a guardian via `set_guardian` if one is still desired.

### Tripping the circuit-breaker as guardian

```bash
stellar contract invoke \
  --id <ALERT_REGISTRY_CONTRACT_ID> \
  --source <GUARDIAN_IDENTITY> \
  --network testnet \
  -- pause \
  --caller <GUARDIAN_ADDRESS>
```

After the guardian pauses the contract, **only** the admin can resume it:

```bash
stellar contract invoke \
  --id <ALERT_REGISTRY_CONTRACT_ID> \
  --source <ADMIN_IDENTITY> \
  --network testnet \
  -- unpause \
  --admin <ADMIN_ADDRESS>
```

### Key management recommendations

| Role | Recommended key storage | Reason |
|---|---|---|
| Admin | Hardware security module (HSM) or multisig | Full power: upgrade, limits, admin transfer |
| Guardian | Hot key or secrets manager (e.g. AWS Secrets Manager) | Pause-only; acceptable to rotate frequently |

Rotate the guardian key regularly (e.g. monthly) or immediately after any suspected compromise. Because the guardian has no power to escalate privileges, a leaked guardian key cannot be used to seize control — `clear_guardian` followed by `set_guardian` with a new key is sufficient containment.

---

## 2. Phase 1: Detection & Signal Identification

An admin key compromise may be detected through several signals:

1. **On-Chain Event Alerts:**
    * `AlertRegistry`:
      * `("admin", "transfer")` — emitted whenever `transfer_admin` or `accept_admin_transfer` is executed.
      * `("alert", "remove")` — emitted when `remove_alert_by_admin` deletes an alert.
      * `("admin", "pause")` — emitted when the contract is paused (data: caller address — admin or guardian).
      * `("admin", "unpause")` — emitted when the contract is resumed (data: admin address only).
      * `("admin", "guardian")` — emitted when the guardian is set or cleared (data: `(admin, Option<guardian>)`). Also emitted with `None` payload by `transfer_admin` and `accept_admin_transfer` when they clear the guardian on admin handover.
   * `WatcherRegistry`:
     * `("admin", "init")`, `("admin", "add")`, `("admin", "remove")`, `("admin", "transfer")`.
     * `("admin", "pause")` — emitted when the contract is paused (data: caller address — admin or guardian).
     * `("admin", "unpause")` — emitted when the contract is resumed (data: admin address only).
     * `("admin", "guardian")` — emitted when the guardian is set or cleared (data: `(admin, Option<guardian>)`).
     * `("watcher", "register")`, `("watcher", "remove")`, `("watcher", "replace")`.
2. **Off-Chain Telemetry Anomalies:**
   * Watcher nodes reporting unexpected deauthorization or inability to read gated alert queries (`ContractError::NotAWatcher`).
   * Alert owners reporting sudden deletion of their configured alerts.
3. **Out-of-Band Disclosures:**
   * Secret leak detected in CI logs, developer environment, or repository.
   * Host machine or key management service breach.

---

## 3. Phase 2: Immediate Containment

Speed is critical. Containment must happen before an attacker transfers admin rights to an unrecoverable address or disrupts operations.

```mermaid
flowchart TD
    A["Detection: Compromised Admin Key"] --> B{"Which Contract?"}
    B -->|"WatcherRegistry"| C{"Multi-Admin Active?"}
    C -->|"Yes (Recommended)"| D["Uncompromised Co-Admin calls remove_admin(compromised_key)"]
    C -->|"No (Sole Admin)"| E["No timelock: call transfer_admin(compromised_key, secure_key). Timelock set: propose_admin_action(TransferAdmin) and wait for ready_at (Action 2.2b)"]
    B -->|"AlertRegistry"| F["Immediately call transfer_admin(compromised_key, secure_key)"]
    D --> G["Verify Admin State"]
    E --> G
    F --> G
    G --> H["Audit & Remediate Registry State"]
    H --> I["Notify Watchers & Alert Owners"]
    I --> J["Post-Mortem & Key Hardening"]
    B -->|"Either Contract"| K["Guardian calls pause (pause-only)"]
    K --> G
```

### Action 2.1: WatcherRegistry Containment (Multi-Admin Set)
If multi-admin is configured, any uncompromised co-admin can immediately revoke the compromised key without requiring the compromised key's signature:

```bash
# Using Stellar CLI as an uncompromised admin:
stellar contract invoke \
  --id <WATCHER_REGISTRY_CONTRACT_ID> \
  --source-account <UNCOMPROMISED_ADMIN_SECRET> \
  --network <NETWORK> \
  -- \
  remove_admin \
  --caller <UNCOMPROMISED_ADMIN_ADDRESS> \
  --target_admin <COMPROMISED_ADMIN_ADDRESS>
```

`remove_admin` is **not** timelock-gated, so it is the immediate containment option even when a timelock delay is configured (`get_timelock_delay` > `0`). Two constraints:
* It is refused while the registry is paused (`remove_admin` is a paused-blocked mutation). If you plan to pause, run `remove_admin` first.
* It refuses to remove the last admin (`LastAdmin`). If the compromised key is the sole admin, use Action 2.2 or 2.2b instead.
* If the removed admin had queued an action with `propose_admin_action`, that `PendingAction` is cleared automatically. A pending admin transfer proposed by that admin is also cleared.

### Action 2.1b: AlertRegistry Pause Policy for Pending Admin Transfers
Pausing the AlertRegistry (`pause`) blocks `propose_admin_transfer` **and** `accept_admin_transfer`, so an attacker-controlled pending admin cannot complete a takeover while the contract is paused. `cancel_admin_transfer` is deliberately allowed while paused, so the current admin can revoke a pending proposal during the incident. `transfer_admin` also clears any pending proposal, so a stale proposal can never be accepted after the admin changes.

### Action 2.1c: Clear Stale Pending State
Before or immediately after rotating keys, cancel any staged state the compromised key could still act on. A proposal, queued action, or staged webhook rotation survives the key change unless it is cleared. See [Pending State in the WatcherRegistry threat model](threat-model.md#pending-state) and [Pending State in the AlertRegistry threat model](threat-model-alert-registry.md#pending-state).

```bash
# WatcherRegistry: cancel a pending admin transfer and any queued admin action
stellar contract invoke \
  --id <WATCHER_REGISTRY_CONTRACT_ID> \
  --source-account <UNCOMPROMISED_ADMIN_SECRET> \
  --network <NETWORK> \
  -- \
  cancel_admin_transfer \
  --admin <UNCOMPROMISED_ADMIN_ADDRESS>

stellar contract invoke \
  --id <WATCHER_REGISTRY_CONTRACT_ID> \
  --source-account <UNCOMPROMISED_ADMIN_SECRET> \
  --network <NETWORK> \
  -- \
  cancel_admin_action \
  --caller <UNCOMPROMISED_ADMIN_ADDRESS>

# AlertRegistry: cancel a pending admin transfer (allowed while paused)
stellar contract invoke \
  --id <ALERT_REGISTRY_CONTRACT_ID> \
  --source-account <UNCOMPROMISED_ADMIN_SECRET> \
  --network <NETWORK> \
  -- \
  cancel_admin_transfer \
  --admin <UNCOMPROMISED_ADMIN_ADDRESS>
```

* `WatcherRegistry.pause` does **not** block `accept_admin_transfer`, so a pending proposal must be cancelled, not just paused against.
* The `WatcherRegistry` guardian can trip `pause` during containment (see [Action 2.3](#action-23-trip-the-circuit-breaker-guardian)), but only the admin can `unpause` once rotation is verified.
* Staged webhook rotations and per-alert transfers belong to the alert owner, not the admin. Owners cancel them with `cancel_webhook_proposal` and `cancel_alert_transfer`, and the owners of affected alerts should be told to check (see [Phase 5](#6-phase-5-stakeholder-communication--disclosure)).

### Action 2.2: AlertRegistry (or Sole Admin WatcherRegistry) Rotation
If the compromised key is the sole admin, rotate immediately to a clean cold storage address or multisig contract:

```bash
# Rotate AlertRegistry admin
stellar contract invoke \
  --id <ALERT_REGISTRY_CONTRACT_ID> \
  --source-account <COMPROMISED_ADMIN_SECRET> \
  --network <NETWORK> \
  -- \
  transfer_admin \
  --admin <COMPROMISED_ADMIN_ADDRESS> \
  --new_admin <NEW_SECURE_ADMIN_ADDRESS>
```

```bash
# Rotate WatcherRegistry admin (if sole admin)
stellar contract invoke \
  --id <WATCHER_REGISTRY_CONTRACT_ID> \
  --source-account <COMPROMISED_ADMIN_SECRET> \
  --network <NETWORK> \
  -- \
  transfer_admin \
  --admin <COMPROMISED_ADMIN_ADDRESS> \
  --new_admin <NEW_SECURE_ADMIN_ADDRESS>
```

> **Timelock:** If `get_timelock_delay` returns a value above `0`, the `WatcherRegistry` `transfer_admin` call above fails with `TimelockRequired`. Use the queued procedure in [Action 2.2b](#action-22b-watcherregistry-rotation-with-a-timelock-delay) instead.

### Action 2.2b: WatcherRegistry Rotation with a Timelock Delay
When a timelock delay is configured, `transfer_admin` (and `add_admin`, `upgrade`, and `clear_all_watchers`) return `TimelockRequired`. The admin handover must be queued and executed after the delay:

1. **Check the delay and the queue:**
   ```bash
   stellar contract invoke --id <WATCHER_REGISTRY_CONTRACT_ID> --network <NETWORK> -- get_timelock_delay
   stellar contract invoke --id <WATCHER_REGISTRY_CONTRACT_ID> --network <NETWORK> -- get_pending_action
   ```
   Any existing `PendingAction` that the compromised key queued is executable once `ready_at` is reached, and pausing does **not** stop `execute_admin_action`. Clear it with `cancel_admin_action` (not blocked by pause) before queuing the rotation, because only one action can be pending at a time.

2. **Queue the rotation** (run as the admin key that is still valid):
   ```bash
   stellar contract invoke \
     --id <WATCHER_REGISTRY_CONTRACT_ID> \
     --source-account <ADMIN_SECRET> \
     --network <NETWORK> \
     -- \
     propose_admin_action \
     --caller <ADMIN_ADDRESS> \
     --action '{"TransferAdmin":"<NEW_SECURE_ADMIN_ADDRESS>"}'
   ```
   The result is `ready_at`, the ledger sequence at which execution is allowed. It is also emitted in the `("admin", "propose")` and `("admin", "queue")` events.

3. **Wait for the delay.** `ready_at` = the ledger sequence at proposal + the delay in ledgers. Stellar ledgers close at a nominal 5 seconds, so a delay of 17,280 ledgers is about 24 hours and 120,960 ledgers is about 7 days (the contract maximum, `MAX_TIMELOCK_DELAY`, is 518,400 ledgers, about 30 days). Confirm the real pace by comparing `ready_at` against the latest ledger sequence from your RPC endpoint (`getLatestLedger`). Do not assume the nominal figure during an incident.

4. **Execute once `ready_at` has passed:**
   ```bash
   stellar contract invoke \
     --id <WATCHER_REGISTRY_CONTRACT_ID> \
     --source-account <ADMIN_SECRET> \
     --network <NETWORK> \
     -- \
     execute_admin_action \
     --caller <ADMIN_ADDRESS>
   ```
   Executing before `ready_at` returns `TimelockNotExpired`. Once `TransferAdmin` runs, the admin set is replaced by `[new_admin]` and any pending admin transfer is cleared. The guardian is **not** cleared by `WatcherRegistry`: run `get_guardian` and, if it returns a key you do not trust, `clear_guardian` (or `set_guardian`) as the new admin.

* **Sole-admin limitation:** The timelock does not protect a sole admin. The compromised key can cancel your queued rotation and queue its own action, and the delay only gives you time to notice, not a second signer to stop it. The durable fix is a multi-admin set configured **before** the delay is enabled, since `add_admin` is also timelocked once the delay is set.
* **Pause does not stop the queue:** `propose_admin_action`, `execute_admin_action`, and `cancel_admin_action` are not pause-gated. Pausing with the guardian (Action 2.3) limits other mutations, but a queued action still executes when `ready_at` passes unless someone cancels it.

> **Note:** On `WatcherRegistry`, `transfer_admin` and the queued `TransferAdmin` action do **not** clear the guardian (verified against `contracts/watcher-registry/src/lib.rs`). A guardian chosen by the compromised admin can keep pause authority after rotation, so check `get_guardian` and rotate it explicitly.

### Action 2.3: Trip the Circuit-Breaker (Guardian)
While admin rotation is in progress, the pause-only guardian (on-call operator or monitoring bot) can halt `AlertRegistry` or `WatcherRegistry` operations without holding the admin key:

```bash
# Guardian pauses AlertRegistry (pause-only; cannot unpause)
stellar contract invoke \
  --id <ALERT_REGISTRY_CONTRACT_ID> \
  --source-account <GUARDIAN_SECRET> \
  --network <NETWORK> \
  -- \
  pause \
  --caller <GUARDIAN_ADDRESS>

# Guardian pauses WatcherRegistry (pause-only; cannot unpause)
stellar contract invoke \
  --id <WATCHER_REGISTRY_CONTRACT_ID> \
  --source-account <GUARDIAN_SECRET> \
  --network <NETWORK> \
  -- \
  pause \
  --caller <GUARDIAN_ADDRESS>
```

* The guardian **cannot** `unpause` on either contract; only the admin can resume the contract once rotation is verified.
* The guardian **cannot** upgrade the contract, change limits, rotate the watcher registry, remove alerts, or modify the `WatcherRegistry` admin set / watcher list.
* If the guardian key itself is suspected, the admin rotates it via `set_guardian`:
  ```bash
  stellar contract invoke \
    --id <ALERT_REGISTRY_CONTRACT_ID> \
    --source-account <NEW_ADMIN_SECRET> \
    --network <NETWORK> \
    -- \
    set_guardian \
    --admin <NEW_ADMIN_ADDRESS> \
    --guardian <NEW_GUARDIAN_ADDRESS>

  stellar contract invoke \
    --id <WATCHER_REGISTRY_CONTRACT_ID> \
    --source-account <NEW_ADMIN_SECRET> \
    --network <NETWORK> \
    -- \
    set_guardian \
    --admin <NEW_ADMIN_ADDRESS> \
    --guardian <NEW_GUARDIAN_ADDRESS>
  ```

### Action 2.4: Keep Alerts Alive During a Long Pause
A pause freezes writes but does **not** stop the TTL clock. Every alert expires `DEFAULT_TTL` (17 280 ledgers, about 24 hours) after its last write, so a pause that lasts longer than a day archives any alert nobody has bumped. Archived entries are not deleted, but they can only be restored with `RestoreFootprintOp`, which is not automated (see [docs/ttl.md](ttl.md#implications)).

`bump_alert`, `renew_alert_ttl` and `renew_alert_ttl_for` remain allowed while `AlertRegistry` is paused (#734), so run a keeper for the whole pause:

1. **Immediately after pausing**, extend every alert your watchers rely on to the protocol maximum:
   ```bash
   stellar contract invoke \
     --id <ALERT_REGISTRY_CONTRACT_ID> \
     --source-account <KEEPER_SECRET> \
     --network <NETWORK> \
     -- \
     bump_alert \
     --config_id <ALERT_ID> \
     --ttl 535680
   ```
   `bump_alert` needs no owner auth, so the admin or guardian keeper can run it on any alert. It leaves alert content unchanged.
2. **Repeat at least every 12 hours** for as long as the pause lasts. Each bump resets the TTL to the value you request, so a 535 680-ledger bump (about 31 days) covers a long pause, but keep the cadence in case the pause outlasts that.
3. **Keep the instance entry live** by calling `bump_instance_ttl` on both registries on the same schedule (see [docs/ttl.md](ttl.md#non-default-ttls)).
4. **Do not rely on the pause for alert liveness.** Owners can also renew their own alerts with `renew_alert_ttl_for` during the pause. Those calls are allowed too.
5. **Check the result.** An `("alert", "bump")` event with `(id, effective_ttl)` confirms each bump. If a bump fails with `AlertNotFound`, the alert had already archived. Tell its owner so they can re-register it after unpause.

* Bumping does not unpause the registry, and it does not let any other mutation through. Only the admin can `unpause`, after the incident response is complete.

---

## 4. Phase 3: Verification of Rotation

Confirm on-chain that the compromised key has been completely stripped of administrative privileges:

```bash
# Check AlertRegistry admin
stellar contract invoke \
  --id <ALERT_REGISTRY_CONTRACT_ID> \
  --network <NETWORK> \
  -- \
  get_admin

# Check WatcherRegistry admin set
stellar contract invoke \
  --id <WATCHER_REGISTRY_CONTRACT_ID> \
  --network <NETWORK> \
  -- \
  get_admins

# Check AlertRegistry guardian (cleared automatically on admin transfer)
stellar contract invoke \
  --id <ALERT_REGISTRY_CONTRACT_ID> \
  --network <NETWORK> \
  -- \
  get_guardian

# Check WatcherRegistry guardian
stellar contract invoke \
  --id <WATCHER_REGISTRY_CONTRACT_ID> \
  --network <NETWORK> \
  -- \
  get_guardian
```

* Ensure the compromised address is **not** present in either query result.
* On `WatcherRegistry`, a successful admin handover (`transfer_admin` or an executed `TransferAdmin`) does **not** clear the guardian. If `get_guardian` still returns the compromised address, rotate it via `set_guardian` (or `clear_guardian`) as the new admin.
* If the compromised key was the guardian (and admin was not rotated), rotate it via `set_guardian` (admin only) and confirm with `get_guardian`.
* Only the admin can `unpause` the contract; resume operations after rotation is verified.
* Ensure the compromised address is **not** present in any query result.
* If the compromised key was the guardian on either contract, rotate it via `set_guardian` (admin only) and confirm with `get_guardian`.
* Only the admin can `unpause` either contract; resume operations after rotation is verified.

---

## 5. Phase 4: State Audit & Remediation

Once administrative control is secured, audit the contracts for malicious modifications:

### 1. WatcherRegistry Audit:
* **Audit Watcher List:** Call `get_watchers` to inspect all registered watcher nodes.
* **Revoke Rogue Watchers:** If the attacker registered untrusted addresses, remove them:
  ```bash
  stellar contract invoke \
    --id <WATCHER_REGISTRY_CONTRACT_ID> \
    --source-account <NEW_ADMIN_SECRET> \
    --network <NETWORK> \
    -- \
    remove_watcher \
    --admin <NEW_ADMIN_ADDRESS> \
    --watcher <ROGUE_WATCHER_ADDRESS>
  ```
  *(If extensive tampering occurred, use `clear_all_watchers` to bulk-deauthorize every watcher except a kept set, then re-register legitimate nodes. The call takes the admin and the set of watchers to keep; watchers outside that set are removed. It cannot be used to empty the registry below `MIN_WATCHERS`.)*
* **Restore Deauthorized Watchers:** Re-register any legitimate watcher nodes that were maliciously removed.

### 2. AlertRegistry Audit:
* **Check Watcher Gating Address:**
  ```bash
  stellar contract invoke \
    --id <ALERT_REGISTRY_CONTRACT_ID> \
    --network <NETWORK> \
    -- \
    get_watcher_registry
  ```
  If pointing to an untrusted contract, restore the correct `WatcherRegistry` address via `set_watcher_registry`.
* **Check Per-Owner Limit:**
  ```bash
  stellar contract invoke \
    --id <ALERT_REGISTRY_CONTRACT_ID> \
    --network <NETWORK> \
    -- \
    get_per_owner_alert_limit
  ```
  Restore the expected limit via `set_per_owner_alert_limit`.
* **Identify Deleted Alerts:**
  Query ledger event history for `("alert", "remove")` where caller was the compromised admin. Notify affected alert owners so they can re-register their configurations.

---

## 6. Phase 5: Stakeholder Communication & Disclosure

1. **Downstream Watcher Node Operators:**
   * Notify watcher node operators via established communication channels (Discord, Telegram, Operator Mailing List).
   * Advise operators to verify local sync status and check if their node address was temporarily deauthorized.
2. **Alert Owners:**
   * If any alerts were deleted during the incident, directly notify affected account owners.
3. **Public Disclosure:**
   * Publish a security notice outlining the timeline, affected keys, containment actions taken, and verification steps.

---

## 7. Phase 6: Post-Incident Review & Hardening

1. **Root Cause Analysis (RCA):**
   * Determine how the private key was accessed (compromised workstation, leaked environment variable, CI/CD vulnerability).
2. **Key Management Hardening:**
   * Transition admin keys to hardware security modules (HSMs) or Soroban multisig contracts.
   * Establish threshold signer sets (e.g. 2-of-3 or 3-of-5 signers) for `WatcherRegistry`.
   * Configure a **guardian** on both `AlertRegistry` and `WatcherRegistry` (see [Section 1a](#1a-guardian-role-alertregistry-and-watcherregistry)) so on-call operators can pause without ever touching the admin key — reducing the frequency with which the admin key is used and the blast radius if a hot key is later compromised.
3. **Runbook Updates:**
   * Document lessons learned and update this runbook and `SECURITY.md` accordingly.
