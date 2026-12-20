import { describe, it, expect } from "vitest";

// Exercises the hand-maintained src/index.ts entry point (not dist/), which
// adds getNetwork() on top of the generated networks map.
import { networks, getNetwork } from "../src/index.js";

describe("getNetwork", () => {
  it("returns the testnet config", () => {
    expect(getNetwork("testnet")).toEqual({
      contractId: networks.testnet.contractId,
      networkPassphrase: networks.testnet.networkPassphrase,
      rpcUrl: networks.testnet.rpcUrl,
    });
  });

  it("rejects the empty mainnet placeholder", () => {
    expect(() => getNetwork("mainnet")).toThrow(/not deployed on "mainnet"/);
  });
});
