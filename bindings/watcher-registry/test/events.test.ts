import { describe, it, expect } from "vitest";
import { nativeToScVal } from "@stellar/stellar-sdk";

import { decodeEvent } from "../src/events.js";

const ADDR_A = "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF";
const ADDR_B = "GBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB4S5";

function topic(a: string, b: string) {
  return [nativeToScVal(a, { type: "symbol" }), nativeToScVal(b, { type: "symbol" })];
}

describe("WatcherRegistry decodeEvent", () => {
  it("decodes admin.remove", () => {
    const data = nativeToScVal([
      nativeToScVal(ADDR_A, { type: "address" }),
      nativeToScVal(ADDR_B, { type: "address" }),
    ]);
    expect(decodeEvent(topic("admin", "remove"), data)).toEqual({
      kind: "admin.remove",
      caller: ADDR_A,
      targetAdmin: ADDR_B,
    });
  });

  it("decodes admin.propose as a transfer proposal when the second field is an address", () => {
    const data = nativeToScVal([
      nativeToScVal(ADDR_A, { type: "address" }),
      nativeToScVal(ADDR_B, { type: "address" }),
    ]);
    expect(decodeEvent(topic("admin", "propose"), data)).toEqual({
      kind: "admin.propose_transfer",
      admin: ADDR_A,
      newAdmin: ADDR_B,
    });
  });

  it("decodes admin.propose as an action proposal when the second field is a number", () => {
    const data = nativeToScVal([
      nativeToScVal(ADDR_A, { type: "address" }),
      nativeToScVal(42, { type: "u32" }),
    ]);
    expect(decodeEvent(topic("admin", "propose"), data)).toEqual({
      kind: "admin.propose_action",
      caller: ADDR_A,
      readyAt: 42n,
    });
  });

  it("decodes watcher.register (1-element tuple)", () => {
    const data = nativeToScVal([nativeToScVal(ADDR_A, { type: "address" })]);
    expect(decodeEvent(topic("watcher", "register"), data)).toEqual({
      kind: "watcher.register",
      watcher: ADDR_A,
    });
  });

  it("decodes schema.migrate", () => {
    const data = nativeToScVal([
      nativeToScVal(1, { type: "u32" }),
      nativeToScVal(2, { type: "u32" }),
    ]);
    expect(decodeEvent(topic("schema", "migrate"), data)).toEqual({
      kind: "schema.migrate",
      from: 1n,
      to: 2n,
    });
  });

  it("returns undefined for an unknown topic pair", () => {
    const data = nativeToScVal([nativeToScVal(ADDR_A, { type: "address" })]);
    expect(decodeEvent(topic("not", "real"), data)).toBeUndefined();
  });
});
