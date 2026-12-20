/**
 * Typed decoders for every event the WatcherRegistry contract emits.
 *
 * Each `env.events().publish((topic_a, topic_b), data)` call in
 * contracts/watcher-registry/src/lib.rs becomes one shape below, hand-traced
 * against that file (not generated, and not guessed). The Soroban SDK
 * serializes a Rust tuple topic as one XDR topic entry per tuple element,
 * and a Rust tuple `data` payload as a single `Vec`-shaped `ScVal` — so after
 * `scValToNative`, `topics` decodes to one JS value per tuple element and
 * `data` decodes to a JS array with one entry per tuple element (including
 * 1-element tuples, which still decode to a 1-element array, not a bare
 * scalar).
 *
 * `(admin, propose)` is published from two different functions with two
 * different payload shapes: `propose_admin_transfer` publishes
 * `(admin: Address, new_admin: Address)` and `propose_admin_action`
 * publishes `(caller: Address, ready_at: u32)`. The topic pair alone cannot
 * distinguish them — both are 2-element tuples — so `decodeEvent` inspects
 * the type of the second field (a Soroban address string vs. a number) to
 * tell them apart. This is a real ambiguity in the contract's event design,
 * not an artifact of this decoder; it is flagged here rather than silently
 * picked one way.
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

function isAddressLike(value: unknown): value is string {
  return typeof value === "string" && /^[CG][A-Z2-7]{55}$/.test(value);
}

export interface AdminRemoveEvent {
  kind: "admin.remove";
  caller: string;
  targetAdmin: string;
}
export interface AdminCancelEvent {
  kind: "admin.cancel";
  caller: string;
}
export interface AdminProposeTransferEvent {
  kind: "admin.propose_transfer";
  admin: string;
  newAdmin: string;
}
export interface AdminProposeActionEvent {
  kind: "admin.propose_action";
  caller: string;
  readyAt: bigint;
}
export interface WatcherRegisterEvent {
  kind: "watcher.register";
  watcher: string;
}
export interface WatcherRemoveEvent {
  kind: "watcher.remove";
  watcher: string;
}
export interface WatcherReplaceEvent {
  kind: "watcher.replace";
  oldWatcher: string;
  newWatcher: string;
}
export interface WatcherScopeEvent {
  kind: "watcher.scope";
  watcher: string;
  scope: string[];
}
export interface WatcherInfoEvent {
  kind: "watcher.info";
  watcher: string;
  label: string;
  operator: string;
}
export interface AdminGuardianEvent {
  kind: "admin.guardian";
  admin: string;
  guardian: string;
}
export interface AdminUnpauseEvent {
  kind: "admin.unpause";
  caller: string;
}
export interface SchemaMigrateEvent {
  kind: "schema.migrate";
  from: bigint;
  to: bigint;
}
export interface AdminUpgradeEvent {
  kind: "admin.upgrade";
  caller: string;
  newWasmHash: Buffer;
}
export interface AdminQueueEvent {
  kind: "admin.queue";
  caller: string;
  readyAt: bigint;
  action: unknown;
}
export interface AdminExecuteEvent {
  kind: "admin.execute";
  caller: string;
}
export interface AdminTimelockEvent {
  kind: "admin.timelock";
  caller: string;
  delayLedgers: bigint;
}
export interface AdminAddEvent {
  kind: "admin.add";
  caller: string;
  newAdmin: string;
}
export interface AdminTransferEvent {
  kind: "admin.transfer";
  oldAdmins: string[];
  newAdmin: string;
}

export type WatcherRegistryEvent =
  | AdminRemoveEvent
  | AdminCancelEvent
  | AdminProposeTransferEvent
  | AdminProposeActionEvent
  | WatcherRegisterEvent
  | WatcherRemoveEvent
  | WatcherReplaceEvent
  | WatcherScopeEvent
  | WatcherInfoEvent
  | AdminGuardianEvent
  | AdminUnpauseEvent
  | SchemaMigrateEvent
  | AdminUpgradeEvent
  | AdminQueueEvent
  | AdminExecuteEvent
  | AdminTimelockEvent
  | AdminAddEvent
  | AdminTransferEvent;

/**
 * Decode a raw Soroban event (topics + data, both still XDR `ScVal`) into a
 * typed `WatcherRegistryEvent`. Returns `undefined` for a topic/data shape
 * this contract does not emit.
 */
export function decodeEvent(
  topics: xdr.ScVal[],
  data: xdr.ScVal,
): WatcherRegistryEvent | undefined {
  const [a, b] = decodeTopics(topics);
  const fields = decodeData(data);

  switch (`${a}.${b}`) {
    case "admin.remove":
      return { kind: "admin.remove", caller: String(fields[0]), targetAdmin: String(fields[1]) };
    case "admin.cancel":
      return { kind: "admin.cancel", caller: String(fields[0]) };
    case "admin.propose":
      // Disambiguate the two publishers of this topic pair (see module doc).
      if (isAddressLike(fields[1])) {
        return {
          kind: "admin.propose_transfer",
          admin: String(fields[0]),
          newAdmin: String(fields[1]),
        };
      }
      return {
        kind: "admin.propose_action",
        caller: String(fields[0]),
        readyAt: BigInt(fields[1] as bigint | number),
      };
    case "watcher.register":
      return { kind: "watcher.register", watcher: String(fields[0]) };
    case "watcher.remove":
      return { kind: "watcher.remove", watcher: String(fields[0]) };
    case "watcher.replace":
      return {
        kind: "watcher.replace",
        oldWatcher: String(fields[0]),
        newWatcher: String(fields[1]),
      };
    case "watcher.scope":
      return {
        kind: "watcher.scope",
        watcher: String(fields[0]),
        scope: (fields[1] as unknown[]).map(String),
      };
    case "watcher.info":
      return {
        kind: "watcher.info",
        watcher: String(fields[0]),
        label: String(fields[1]),
        operator: String(fields[2]),
      };
    case "admin.guardian":
      return { kind: "admin.guardian", admin: String(fields[0]), guardian: String(fields[1]) };
    case "admin.unpause":
      return { kind: "admin.unpause", caller: String(fields[0]) };
    case "schema.migrate":
      return {
        kind: "schema.migrate",
        from: BigInt(fields[0] as bigint | number),
        to: BigInt(fields[1] as bigint | number),
      };
    case "admin.upgrade":
      return {
        kind: "admin.upgrade",
        caller: String(fields[0]),
        newWasmHash: Buffer.from(fields[1] as Uint8Array),
      };
    case "admin.queue":
      return {
        kind: "admin.queue",
        caller: String(fields[0]),
        readyAt: BigInt(fields[1] as bigint | number),
        action: fields[2],
      };
    case "admin.execute":
      return { kind: "admin.execute", caller: String(fields[0]) };
    case "admin.timelock":
      return {
        kind: "admin.timelock",
        caller: String(fields[0]),
        delayLedgers: BigInt(fields[1] as bigint | number),
      };
    case "admin.add":
      return { kind: "admin.add", caller: String(fields[0]), newAdmin: String(fields[1]) };
    case "admin.transfer":
      return {
        kind: "admin.transfer",
        oldAdmins: (fields[0] as unknown[]).map(String),
        newAdmin: String(fields[1]),
      };
    default:
      return undefined;
  }
}
