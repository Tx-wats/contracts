import { describe, it, expect } from "vitest";

import { WATCHER_ERROR_CODES, decodeError } from "../src/errors.js";

describe("WatcherRegistry error code map", () => {
  it("decodes every documented code to its variant name", () => {
    expect(decodeError(1)).toBe("AlreadyInitialized");
    expect(decodeError(9)).toBe("ActionAlreadyPending");
    expect(decodeError(16)).toBe("AdminTransferExpired");
  });

  it("covers exactly the unambiguous discriminant range 1-16", () => {
    const codes = Object.keys(WATCHER_ERROR_CODES).map(Number).sort((a, b) => a - b);
    expect(codes).toEqual(Array.from({ length: 16 }, (_, i) => i + 1));
  });

  it("returns undefined for codes the contract's enum assigns ambiguously", () => {
    // contracts/watcher-registry/src/lib.rs currently assigns 18 to five
    // different variant names (AdminAlreadyExists, BatchTooLarge,
    // GuardianNotSet, InvalidScopeTarget, LabelTooLong) — a pre-existing bug,
    // out of scope here. There is no single correct name to decode it to.
    expect(decodeError(18)).toBeUndefined();
    expect(decodeError(17)).toBeUndefined();
    expect(decodeError(19)).toBeUndefined();
  });

  it("returns undefined for unknown codes", () => {
    expect(decodeError(9999)).toBeUndefined();
  });
});
