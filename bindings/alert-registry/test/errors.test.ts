import { describe, it, expect } from "vitest";

import { ALERT_ERROR_CODES, decodeError } from "../src/errors.js";

describe("AlertRegistry error code map", () => {
  it("decodes every documented code to its variant name", () => {
    expect(decodeError(1)).toBe("Unauthorized");
    expect(decodeError(23)).toBe("NoopWebhookRotation");
    expect(decodeError(33)).toBe("InvalidSchemaVersion");
  });

  it("omits every discriminant the contract's enum assigns ambiguously", () => {
    // contracts/alert-registry/src/lib.rs currently declares several
    // variant names twice with different values (AdminTransferExpired,
    // NotAGuardian, TooManyTags) and reuses several discriminants across
    // unrelated variants (24, 25, 26, 34) — a pre-existing bug, out of scope
    // here. There is no single correct name to decode any of these to.
    for (const code of [24, 25, 26, 27, 28, 34, 35, 36]) {
      expect(decodeError(code)).toBeUndefined();
    }
  });

  it("returns undefined for unknown codes", () => {
    expect(decodeError(9999)).toBeUndefined();
  });

  it("every exported code maps to a non-empty variant name", () => {
    for (const name of Object.values(ALERT_ERROR_CODES)) {
      expect(typeof name).toBe("string");
      expect(name.length).toBeGreaterThan(0);
    }
  });
});
