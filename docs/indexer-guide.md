# Indexer Author Guide

This guide is for anyone building an off-chain indexer, watcher, or sync client
on top of the Alert Registry. It covers the five things that most often break
indexers: event ordering, redaction, schema versions, removal tombstones, and
resync. Each section links to the authoritative reference; this guide is the
glue between them.

- Event payloads: [docs/events.md](events.md)
- Read/sync functions: [docs/alert-registry.md](alert-registry.md)
- Storage and tombstone lifetime: [docs/storage.md](storage.md), [docs/ttl.md](ttl.md)
- Redaction threat model: [docs/threat-model-alert-registry.md](threat-model-alert-registry.md)

> **Source-of-truth rule.** When this guide, the reference docs and the contract
> source disagree, the deployed contract wins. Check the shape you depend on
> against the build you are indexing. Known disagreements are listed in
> [Known doc/source drift](#known-docsource-drift).

---

## 1. The model in one paragraph

The contract emits events for every state change, and it also keeps a readable
record per alert ID. An indexer can build its view two ways:

1. **Event-driven:** consume `(alert, *)` events and apply them in order.
2. **State sync:** page the alert ID space with a ledger cursor and upsert what
   changed.

State sync is the recommended path for correctness. Events are useful for
low-latency notification, but they can't recover a removal you missed while
offline. Use events to wake up, and use state sync to converge.

---

## 2. Ordering

- **Event order.** Process events in the order the RPC returns them (ledger,
  then transaction, then event index within the transaction). Within one
  transaction, several alert events can fire, so don't assume one event per
  transaction.
- **Sync page order.** `get_alerts_modified_since_ledger` pages over the
  **alert ID space** (`[offset, offset + limit)`), not over ledger time. Results
  within a page come out in ascending ID order, and a single alert can appear in
  a later page than an alert with a higher `updated_ledger`. Never assume the
  results are sorted by `updated_ledger`.
- **Cursor order.** The cursor is a ledger sequence, not a timestamp. Use
  `get_alerts_modified_since_ledger`. The timestamp variant
  (`get_alerts_modified_since`) can duplicate or miss changes when several
  ledgers close in the same second (see
  [alert-registry.md](alert-registry.md#get_alerts_modified_since)).
- **Idempotency.** Apply every change as an upsert keyed by alert ID, or as a
  delete for a tombstone. Replaying the same ledger range must give the same
  final state.

---

## 3. Redaction (watcher-gated deployments)

Whether an `alert.register` event carries the alert's contents depends on
whether watcher-gating is enabled (`is_watcher_gating_enabled`):

| Deployment | `alert.register` data | What you learn from the event |
|---|---|---|
| Ungated (no `WatcherRegistry`) | `(3, id, owner, target_contract, label, webhook_hash, rules)` | Full config |
| Gated (`WatcherRegistry` set) | `(3, id)` | Only that alert `id` exists |

Rules:

- **Tell the two shapes apart by tuple length, not by the version field.** Both
  payloads currently lead with `3`. The full payload has 7 fields and the
  redacted one has 2. Branching only on the leading version would decode a
  redacted event as the full shape and fail.
- In a gated deployment, get contents from `get_alert`. That call requires the
  querier to be a registered watcher. If your indexer is not a registered
  watcher, you will only ever see IDs and metadata.
- Gating controls read access to **contents**. It does not hide that an alert
  exists. Anyone reading the public event stream can see registration IDs and
  cadence.
- Turning gating on does not redact history. Full-config `alert.register` events
  emitted before gating was enabled stay public.

---

## 4. Versions

- Any versioned event carries `version: u32` as the **first** element of its
  data tuple. The topics are unchanged, so subscriptions on `(category, action)`
  keep working.
- Read the leading `u32` first, then choose a decoder. Keep a decoder for every
  version you have seen on chain. Don't assume the current shape applies to
  history.
- Unversioned events (anything not marked `(versioned)` in
  [events.md](events.md)) predate the policy. Their shape is fixed per event and
  documented in the entry itself.
- Shape changes are additive for the `admin.*` config events: `old` was added
  alongside `new` in the v3 migration (#604). The v1 shape (new value only) is
  still documented for historical events.
- Dispatch on the version and the arity together when a version is shared
  across shapes (see section 3).

---

## 5. Tombstones and expiry

Three distinct ways an alert can leave your view. Handle each one.

| What happened | On-chain signal | What you do |
|---|---|---|
| Owner or admin removed it (`remove_alert`, `remove_alert_by_admin`, `batch_remove_alert`) | `alert.remove` event, and a `RemovedAlert(id)` tombstone with `removed == true`, `active == false` | Delete the local record for that ID |
| Paused (`set_alert_active`, `deactivate_alert_by_admin` / `deactivate_all_alerts`) | Record with `active == false`, `removed == false` | Keep it, mark it inactive |
| Record expired from storage on its own | `alert.pruned` event with `ids`, no tombstone | Treat every ID in `ids` as gone and delete it |

Rules:

- **Always branch on `removed`, never on `active` alone.** A paused alert and a
  removed alert both have `active == false`.
- **Tombstones are not permanent.** They are written once with `TOMBSTONE_TTL`
  (120,960 ledgers, about 7 days at 5 s per ledger) and are not extended
  afterwards. A tombstone is only visible to sync for that window.
- **Time-based expiry is not a sync signal.** An alert past its
  `active_until_ledger` is omitted from sync results, so a since-ledger sync
  does not report it as changed. Compute expiry locally from `active_until_ledger`,
  or watch `alert.expiry`. The record disappears for good once it is pruned,
  which produces `alert.pruned`.

---

## 6. Resync

Resync means discarding local state and rebuilding from ID `0`. Do it when your
cursor is older than the tombstone window.

- Call `get_min_sync_ledger()`. It returns `current_ledger - TOMBSTONE_TTL`,
  saturating at 0.
- If your saved cursor is **below** that value, you may have missed tombstones.
  Discard local state and sync from `since_ledger = 0`.
- A resync does not need to be atomic with normal syncing. Build the new state
  in a separate store and swap it in when the scan finishes.
- A full scan is `ceil(get_alert_count() / limit)` calls. Paging stops at
  `get_alert_count()`. Short or empty pages do not mean the scan is done.
- `limit` is capped at `MAX_PAGE_SIZE` (100) by the contract. Passing a larger
  value is safe but wasted.

---

## 7. Worked sync loop

The loop below is illustrative. It runs one cycle of incremental sync with
resync fallback and assumes the sync function returns `(id, AlertConfig)`
pairs, as [alert-registry.md](alert-registry.md#get_alerts_modified_since_ledger)
documents. See [Known doc/source drift](#known-docsource-drift) before using it
against a deployed build.

```ts
// Minimal client surface. Wire it to your RPC/SDK of choice.
interface RegistryClient {
  currentLedger(): Promise<number>;
  getAlertCount(): Promise<number>;
  getMinSyncLedger(): Promise<number>;
  getAlertsModifiedSinceLedger(
    sinceLedger: number,
    offset: number,
    limit: number,
  ): Promise<Array<[bigint, AlertConfig]>>;
}

interface AlertConfig {
  owner: string;
  target_contract: string;
  label: string;
  rules: string[];
  active: boolean;
  removed: boolean;
  updated_ledger: number;
}

interface SyncStore {
  cursor(): Promise<number>;            // last fully applied snapshot ledger
  upsert(id: bigint, cfg: AlertConfig): Promise<void>;
  remove(id: bigint): Promise<void>;
  setCursor(ledger: number): Promise<void>;
  reset(): Promise<void>;               // drop all local state
}

const PAGE = 100; // MAX_PAGE_SIZE on-chain

export async function syncOnce(rpc: RegistryClient, store: SyncStore) {
  // 1. Pin the snapshot BEFORE the first page. Anything updated after this
  //    ledger is picked up by the next cycle, so nothing is skipped.
  const snapshot = await rpc.currentLedger();

  // 2. Resync if the cursor is older than the tombstone window.
  const cursor = await store.cursor();
  const minSync = await rpc.getMinSyncLedger();
  if (cursor < minSync) {
    await store.reset();
    return syncFrom(rpc, store, 0, snapshot);
  }

  return syncFrom(rpc, store, cursor, snapshot);
}

async function syncFrom(
  rpc: RegistryClient,
  store: SyncStore,
  since: number,
  snapshot: number,
) {
  const total = await rpc.getAlertCount();

  // 3. Page the ID space. Empty or short pages are normal, so keep going
  //    until offset reaches the count.
  for (let offset = 0; offset < total; offset += PAGE) {
    const page = await rpc.getAlertsModifiedSinceLedger(since, offset, PAGE);

    for (const [id, cfg] of page) {
      // 4. Branch on `removed` first. `active == false` alone is a pause.
      if (cfg.removed) {
        await store.remove(id);
      } else {
        await store.upsert(id, cfg);
      }
    }
  }

  // 5. Advance the cursor only after the whole scan succeeds. Use the
  //    snapshot ledger, not max(updated_ledger) seen, so an update that lands
  //    behind the scan position in the same ledger is not missed. Replaying
  //    a ledger is harmless because every write is idempotent.
  await store.setCursor(snapshot);
}
```

Why it is written this way:

- **Snapshot first, cursor last.** Advancing the cursor to `max(updated_ledger)`
  seen during the scan can skip an update that lands in the same ledger after
  the scan has already passed its ID. Pinning the snapshot ledger before paging
  avoids that.
- **No partial cursor.** If the process crashes mid-scan, the cursor stays at
  the old value and the next cycle replays the range. Idempotent writes make
  that safe.
- **Tombstone before pause check.** `removed` decides deletion. `active` only
  decides whether the record is live.

Event-driven add-on (optional): subscribe to `(alert, *)` events to trigger a
sync cycle early. Don't apply event payloads directly unless you have also
handled the redacted shape (section 3) and the version dispatch (section 4).

---

## 8. Checklist before you ship an indexer

- [ ] Dispatch on `version` **and** tuple arity for `alert.register`.
- [ ] Keep decoders for every version you have seen on the network you index.
- [ ] Treat `removed == true` as delete and `active == false` as pause.
- [ ] Handle `alert.pruned` by purging every ID in `ids`.
- [ ] Compute time-based expiry locally from `active_until_ledger`.
- [ ] Check `getMinSyncLedger()` on every cycle and resync if your cursor is below it.
- [ ] Pin the snapshot ledger before paging. Advance the cursor only after a full scan.
- [ ] Make every write idempotent.
- [ ] Test resync against a cursor that is just inside and just outside the tombstone window.

---

## Known doc/source drift

These are places where the docs and the contract source disagree at the time of
writing. Check them against your target build before you rely on them.

1. **Sync return shape.** `alert-registry.md` documents
   `get_alerts_modified_since_ledger` as returning `Vec<(u64, AlertConfig)>`. The
   source returns `Vec<AlertConfig>`, and `AlertConfig` has no `id` field. An
   indexer that needs to delete by ID cannot do so from that call alone. Confirm
   the shape of the build you target before writing purge logic.
2. **Event schema version.** `events.md` says `alert.register` is version `2`.
   The source sets `EVENT_SCHEMA_VERSION = 4` for the full (ungated) payload
   and `EVENT_SCHEMA_VERSION_REDACTED = 3` for the 2-field gated payload. The
   two versions are distinct, so dispatch on the leading `version` as well as
   the field count. The `admin.*` entries in `events.md` also describe version
   `2`. Dispatch on what the deployed contract emits.
3. **Tombstone TTL.** `storage.md` and `ttl.md` say tombstones are written with
   `TOMBSTONE_TTL`. One line in `ttl.md` (the `remove_alert` row of the write
   table) says `DEFAULT_TTL`. The source constant is `TOMBSTONE_TTL`, and the
   retention analysis in section 5 uses that value.
4. **Sync-loop cursor.** `alert-registry.md` recommends
   `cursor_ledger = max_ledger + 1`. That can skip updates that land behind the
   scan position in the same ledger. Use the snapshot approach in section 7.
