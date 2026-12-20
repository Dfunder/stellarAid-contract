import { describe, expect, it, vi } from "vitest";

import { EscrowClient } from "../src/contracts/contracts";
import type { ContractClient, Simulation } from "../src/contracts/client";

function createMockClient(): {
  client: ContractClient;
  simulate: ReturnType<typeof vi.fn>;
} {
  const simulate = vi.fn().mockResolvedValue({
    minResourceFee: "100",
    events: [],
    result: undefined,
  } satisfies Simulation);

  return {
    client: { simulate } as unknown as ContractClient,
    simulate,
  };
}

describe("EscrowClient", () => {
  it("pins create_escrow argument count and order", async () => {
    const { client, simulate } = createMockClient();
    const escrow = new EscrowClient(client);

    await escrow.simulateCreateEscrow("commission-1", "GCLIENT", "GARTIST", 1000, "CCONFIG");

    expect(simulate).toHaveBeenCalledWith("create_escrow", [
      "commission-1",
      "GCLIENT",
      "GARTIST",
      { type: "i128", value: 1000 },
      "CCONFIG",
    ]);
  });

  it("pins release_payment argument count and order", async () => {
    const { client, simulate } = createMockClient();
    const escrow = new EscrowClient(client);

    await escrow.simulateRelease("commission-1", "CCONFIG");

    expect(simulate).toHaveBeenCalledWith("release_payment", ["commission-1", "CCONFIG"]);
  });

  it("pins refund_client argument count and order", async () => {
    const { client, simulate } = createMockClient();
    const escrow = new EscrowClient(client);

    await escrow.simulateRefund("commission-1", "CCONFIG");

    expect(simulate).toHaveBeenCalledWith("refund_client", ["commission-1", "CCONFIG"]);
  });
});
