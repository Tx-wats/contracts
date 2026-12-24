import { describe, it, expect } from "vitest";
import { nativeToScVal } from "@stellar/stellar-sdk";

import { decodeEvent } from "../src/events.js";

const OWNER = "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF";
const TARGET = "CBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBAWU";
const HASH = Buffer.alloc(32, 7);

function topic(a: string, b: string) {
  return [nativeToScVal(a, { type: "symbol" }), nativeToScVal(b, { type: "symbol" })];
}

describe("AlertRegistry decodeEvent", () => {
  it("decodes the redacted alert.register shape (watcher-gating enabled)", () => {
    const data = nativeToScVal([
      nativeToScVal(3, { type: "u32" }),
      nativeToScVal(42n, { type: "u64" }),
    ]);
    expect(decodeEvent(topic("alert", "register"), data)).toEqual({
      kind: "alert.register",
      redacted: true,
      schemaVersion: 3n,
      id: 42n,
    });
  });

  it("decodes the full alert.register shape (ungated)", () => {
    const data = nativeToScVal([
      nativeToScVal(3, { type: "u32" }),
      nativeToScVal(42n, { type: "u64" }),
      nativeToScVal(OWNER, { type: "address" }),
      nativeToScVal(TARGET, { type: "address" }),
      nativeToScVal("my alert", { type: "string" }),
      nativeToScVal(HASH, { type: "bytes" }),
      nativeToScVal(["rule:transfer"], { type: ["string"] }),
    ]);
    const decoded = decodeEvent(topic("alert", "register"), data);
    expect(decoded).toMatchObject({
      kind: "alert.register",
      redacted: false,
      schemaVersion: 3n,
      id: 42n,
      owner: OWNER,
      targetContract: TARGET,
      label: "my alert",
      rules: ["rule:transfer"],
    });
    expect((decoded as { webhookHash: Buffer }).webhookHash.equals(HASH)).toBe(true);
  });

  it("decodes admin.guardian with a null guardian (cleared)", () => {
    const data = nativeToScVal([
      nativeToScVal(OWNER, { type: "address" }),
      nativeToScVal(null, { type: "void" }),
    ]);
    expect(decodeEvent(topic("admin", "guardian"), data)).toEqual({
      kind: "admin.guardian",
      admin: OWNER,
      guardian: null,
    });
  });

  it("decodes alert.transfer", () => {
    const data = nativeToScVal([
      nativeToScVal(3, { type: "u32" }),
      nativeToScVal(1n, { type: "u64" }),
      nativeToScVal(OWNER, { type: "address" }),
      nativeToScVal(TARGET, { type: "address" }),
      nativeToScVal(true, { type: "bool" }),
      nativeToScVal(false, { type: "bool" }),
      nativeToScVal(true, { type: "bool" }),
    ]);
    expect(decodeEvent(topic("alert", "transfer"), data)).toEqual({
      kind: "alert.transfer",
      schemaVersion: 3n,
      configId: 1n,
      oldOwner: OWNER,
      newOwner: TARGET,
      tagsCleared: true,
      snoozeCleared: false,
      expiryCleared: true,
    });
  });

  it("returns undefined for an unknown topic pair", () => {
    const data = nativeToScVal([nativeToScVal(OWNER, { type: "address" })]);
    expect(decodeEvent(topic("not", "real"), data)).toBeUndefined();
  });
});
