/**
 * Typed decoders for every event the AlertRegistry contract emits.
 *
 * Each `env.events().publish((topic_a, topic_b), data)` call in
 * contracts/alert-registry/src/lib.rs becomes one shape below, hand-traced
 * against that file (not generated, and not guessed). The Soroban SDK
 * serializes a Rust tuple topic as one XDR topic entry per tuple element,
 * and a Rust tuple `data` payload as a single `Vec`-shaped `ScVal` — so after
 * `scValToNative`, `topics` decodes to one JS value per tuple element and
 * `data` decodes to a JS array with one entry per tuple element (including
 * 1-element tuples, which still decode to a 1-element array, not a bare
 * scalar).
 *
 * `(alert, register)` has two shapes depending on whether watcher-gating is
 * enabled (#585): gated deployments publish only
 * `(EVENT_SCHEMA_VERSION_REDACTED, id)` (2 fields) so the event stream does
 * not leak the label/webhook hash/rules the gate exists to protect;
 * ungated deployments publish the full
 * `(EVENT_SCHEMA_VERSION, id, owner, target_contract, label, webhook_hash, rules)`
 * (7 fields). `decodeEvent` distinguishes the two by field count, which is
 * reliable here since the two shapes genuinely never overlap in length.
 */
import { scValToNative } from "@stellar/stellar-sdk";
import type { xdr } from "@stellar/stellar-sdk";

function decodeTopics(topics: xdr.ScVal[]): string[] {
  return topics.map((t) => String(scValToNative(t)));
}

function decodeData(data: xdr.ScVal): unknown[] {
  const native = scValToNative(data);
  return Array.isArray(native) ? native : [native];
}

function toBigInt(value: unknown): bigint {
  return BigInt(value as bigint | number);
}

export interface SchemaMigrateEvent {
  kind: "schema.migrate";
  from: bigint;
  to: bigint;
}
export interface AdminGuardianEvent {
  kind: "admin.guardian";
  admin: string;
  guardian: string | null;
}
export interface AdminTransferEvent {
  kind: "admin.transfer";
  oldAdmin: string;
  newAdmin: string;
}
export interface AdminProposeEvent {
  kind: "admin.propose";
  admin: string;
  newAdmin: string;
}
export interface AdminCancelEvent {
  kind: "admin.cancel";
  admin: string;
}
export interface AdminUpgradeEvent {
  kind: "admin.upgrade";
  admin: string;
  newWasmHash: Buffer;
}
export interface AdminLimitEvent {
  kind: "admin.limit";
  admin: string;
  scope: "owner" | "contract" | "global";
  limit: bigint;
}
export interface AdminWatchregEvent {
  kind: "admin.watchreg";
  admin: string;
  watcherRegistry: string | null;
}
export interface AlertExpiryEvent {
  kind: "alert.expiry";
  configId: bigint;
  caller: string;
  activeUntilLedger: bigint;
}
export interface AlertRegisterRedactedEvent {
  kind: "alert.register";
  redacted: true;
  schemaVersion: bigint;
  id: bigint;
}
export interface AlertRegisterFullEvent {
  kind: "alert.register";
  redacted: false;
  schemaVersion: bigint;
  id: bigint;
  owner: string;
  targetContract: string;
  label: string;
  webhookHash: Buffer;
  rules: string[];
}
export interface AlertUpdateEvent {
  kind: "alert.update";
  configId: bigint;
  owner: string;
  active: boolean;
}
export interface AlertActiveSetEvent {
  kind: "alert.act_set";
  configId: bigint;
  owner: string;
  active: boolean;
}
export interface AlertWebhookEvent {
  kind: "alert.webhook";
  configId: bigint;
  caller: string;
}
export interface AlertWebhookProposeEvent {
  kind: "alert.wh_prop";
  configId: bigint;
  caller: string;
}
export interface AlertWebhookConfirmEvent {
  kind: "alert.wh_conf";
  configId: bigint;
  caller: string;
}
export interface AlertWebhookCancelEvent {
  kind: "alert.wh_cancel";
  configId: bigint;
  caller: string;
}
export interface AlertRenewEvent {
  kind: "alert.renew";
  configId: bigint;
  caller: string;
}
export interface AlertLabelEvent {
  kind: "alert.label";
  configId: bigint;
  caller: string;
}
export interface AlertRemoveEvent {
  kind: "alert.remove";
  configId: bigint;
  caller: string;
}
export interface AlertAdminOffEvent {
  kind: "alert.admin_off";
  configId: bigint;
  admin: string;
}
export interface AlertAdminOnEvent {
  kind: "alert.admin_on";
  configId: bigint;
  admin: string;
}
export interface AlertTransferProposeEvent {
  kind: "alert.xfer_prop";
  configId: bigint;
  caller: string;
  newOwner: string;
  expiresAtLedger: bigint;
}
export interface AlertTransferEvent {
  kind: "alert.transfer";
  schemaVersion: bigint;
  configId: bigint;
  oldOwner: string;
  newOwner: string;
  tagsCleared: boolean;
  snoozeCleared: boolean;
  expiryCleared: boolean;
}
export interface AlertTransferRejectEvent {
  kind: "alert.xfer_rej";
  configId: bigint;
  newOwner: string;
}
export interface AlertTransferCancelEvent {
  kind: "alert.xfer_can";
  configId: bigint;
  caller: string;
}
export interface AlertRemoveAllEvent {
  kind: "alert.rm_all";
  caller: string;
  count: bigint;
}
export interface AlertBumpEvent {
  kind: "alert.bump";
  configId: bigint;
  effectiveTtl: bigint;
}
export interface AlertTagsEvent {
  kind: "alert.tags";
  schemaVersion: bigint;
  configId: bigint;
  caller: string;
  tagsLen: bigint;
}
export interface AlertSnoozeEvent {
  kind: "alert.snooze";
  schemaVersion: bigint;
  configId: bigint;
  caller: string;
  untilLedger: bigint;
}
export interface AlertBulkOffEvent {
  kind: "alert.bulk_off";
  caller: string;
  count: bigint;
}
export interface AlertRetargetEvent {
  kind: "alert.retarget";
  configId: bigint;
  oldTarget: string;
  newTarget: string;
}
export interface AlertRecountEvent {
  kind: "alert.recount";
  owner: string;
  actualActive: bigint;
}
export interface AlertPrunedEvent {
  kind: "alert.pruned";
  owner: string;
  dropped: bigint;
  dangling: bigint;
}

export type AlertRegistryEvent =
  | SchemaMigrateEvent
  | AdminGuardianEvent
  | AdminTransferEvent
  | AdminProposeEvent
  | AdminCancelEvent
  | AdminUpgradeEvent
  | AdminLimitEvent
  | AdminWatchregEvent
  | AlertExpiryEvent
  | AlertRegisterRedactedEvent
  | AlertRegisterFullEvent
  | AlertUpdateEvent
  | AlertActiveSetEvent
  | AlertWebhookEvent
  | AlertWebhookProposeEvent
  | AlertWebhookConfirmEvent
  | AlertWebhookCancelEvent
  | AlertRenewEvent
  | AlertLabelEvent
  | AlertRemoveEvent
  | AlertAdminOffEvent
  | AlertAdminOnEvent
  | AlertTransferProposeEvent
  | AlertTransferEvent
  | AlertTransferRejectEvent
  | AlertTransferCancelEvent
  | AlertRemoveAllEvent
  | AlertBumpEvent
  | AlertTagsEvent
  | AlertSnoozeEvent
  | AlertBulkOffEvent
  | AlertRetargetEvent
  | AlertRecountEvent
  | AlertPrunedEvent;

/**
 * Decode a raw Soroban event (topics + data, both still XDR `ScVal`) into a
 * typed `AlertRegistryEvent`. Returns `undefined` for a topic/data shape
 * this contract does not emit.
 */
export function decodeEvent(
  topics: xdr.ScVal[],
  data: xdr.ScVal,
): AlertRegistryEvent | undefined {
  const [a, b] = decodeTopics(topics);
  const f = decodeData(data);

  switch (`${a}.${b}`) {
    case "schema.migrate":
      return { kind: "schema.migrate", from: toBigInt(f[0]), to: toBigInt(f[1]) };
    case "admin.guardian":
      return {
        kind: "admin.guardian",
        admin: String(f[0]),
        guardian: f[1] == null ? null : String(f[1]),
      };
    case "admin.transfer":
      return { kind: "admin.transfer", oldAdmin: String(f[0]), newAdmin: String(f[1]) };
    case "admin.propose":
      return { kind: "admin.propose", admin: String(f[0]), newAdmin: String(f[1]) };
    case "admin.cancel":
      return { kind: "admin.cancel", admin: String(f[0]) };
    case "admin.upgrade":
      return {
        kind: "admin.upgrade",
        admin: String(f[0]),
        newWasmHash: Buffer.from(f[1] as Uint8Array),
      };
    case "admin.limit":
      return {
        kind: "admin.limit",
        admin: String(f[0]),
        scope: String(f[1]) as "owner" | "contract" | "global",
        limit: toBigInt(f[2]),
      };
    case "admin.watchreg":
      return {
        kind: "admin.watchreg",
        admin: String(f[0]),
        watcherRegistry: f[1] == null ? null : String(f[1]),
      };
    case "alert.expiry":
      return {
        kind: "alert.expiry",
        configId: toBigInt(f[0]),
        caller: String(f[1]),
        activeUntilLedger: toBigInt(f[2]),
      };
    case "alert.register":
      if (f.length <= 2) {
        return {
          kind: "alert.register",
          redacted: true,
          schemaVersion: toBigInt(f[0]),
          id: toBigInt(f[1]),
        };
      }
      return {
        kind: "alert.register",
        redacted: false,
        schemaVersion: toBigInt(f[0]),
        id: toBigInt(f[1]),
        owner: String(f[2]),
        targetContract: String(f[3]),
        label: String(f[4]),
        webhookHash: Buffer.from(f[5] as Uint8Array),
        rules: (f[6] as unknown[]).map(String),
      };
    case "alert.update":
      return {
        kind: "alert.update",
        configId: toBigInt(f[0]),
        owner: String(f[1]),
        active: Boolean(f[2]),
      };
    case "alert.act_set":
      return {
        kind: "alert.act_set",
        configId: toBigInt(f[0]),
        owner: String(f[1]),
        active: Boolean(f[2]),
      };
    case "alert.webhook":
      return { kind: "alert.webhook", configId: toBigInt(f[0]), caller: String(f[1]) };
    case "alert.wh_prop":
      return { kind: "alert.wh_prop", configId: toBigInt(f[0]), caller: String(f[1]) };
    case "alert.wh_conf":
      return { kind: "alert.wh_conf", configId: toBigInt(f[0]), caller: String(f[1]) };
    case "alert.wh_cancel":
      return { kind: "alert.wh_cancel", configId: toBigInt(f[0]), caller: String(f[1]) };
    case "alert.renew":
      return { kind: "alert.renew", configId: toBigInt(f[0]), caller: String(f[1]) };
    case "alert.label":
      return { kind: "alert.label", configId: toBigInt(f[0]), caller: String(f[1]) };
    case "alert.remove":
      return { kind: "alert.remove", configId: toBigInt(f[0]), caller: String(f[1]) };
    case "alert.admin_off":
      return { kind: "alert.admin_off", configId: toBigInt(f[0]), admin: String(f[1]) };
    case "alert.admin_on":
      return { kind: "alert.admin_on", configId: toBigInt(f[0]), admin: String(f[1]) };
    case "alert.xfer_prop":
      return {
        kind: "alert.xfer_prop",
        configId: toBigInt(f[0]),
        caller: String(f[1]),
        newOwner: String(f[2]),
        expiresAtLedger: toBigInt(f[3]),
      };
    case "alert.transfer":
      return {
        kind: "alert.transfer",
        schemaVersion: toBigInt(f[0]),
        configId: toBigInt(f[1]),
        oldOwner: String(f[2]),
        newOwner: String(f[3]),
        tagsCleared: Boolean(f[4]),
        snoozeCleared: Boolean(f[5]),
        expiryCleared: Boolean(f[6]),
      };
    case "alert.xfer_rej":
      return { kind: "alert.xfer_rej", configId: toBigInt(f[0]), newOwner: String(f[1]) };
    case "alert.xfer_can":
      return { kind: "alert.xfer_can", configId: toBigInt(f[0]), caller: String(f[1]) };
    case "alert.rm_all":
      return { kind: "alert.rm_all", caller: String(f[0]), count: toBigInt(f[1]) };
    case "alert.bump":
      return { kind: "alert.bump", configId: toBigInt(f[0]), effectiveTtl: toBigInt(f[1]) };
    case "alert.tags":
      return {
        kind: "alert.tags",
        schemaVersion: toBigInt(f[0]),
        configId: toBigInt(f[1]),
        caller: String(f[2]),
        tagsLen: toBigInt(f[3]),
      };
    case "alert.snooze":
      return {
        kind: "alert.snooze",
        schemaVersion: toBigInt(f[0]),
        configId: toBigInt(f[1]),
        caller: String(f[2]),
        untilLedger: toBigInt(f[3]),
      };
    case "alert.bulk_off":
      return { kind: "alert.bulk_off", caller: String(f[0]), count: toBigInt(f[1]) };
    case "alert.retarget":
      return {
        kind: "alert.retarget",
        configId: toBigInt(f[0]),
        oldTarget: String(f[1]),
        newTarget: String(f[2]),
      };
    case "alert.recount":
      return { kind: "alert.recount", owner: String(f[0]), actualActive: toBigInt(f[1]) };
    case "alert.pruned":
      return {
        kind: "alert.pruned",
        owner: String(f[0]),
        dropped: toBigInt(f[1]),
        dangling: toBigInt(f[2]),
      };
    default:
      return undefined;
  }
}
