// Typed bindings for the core StellarAid contracts (issue #866).
//
// Each binding is a thin wrapper over `ContractClient` that pins the method
// names and argument shapes of the on-chain function signatures, so callers
// get editor-completion and type checking over their contract interactions
// instead of passing magic strings around. The signatures below mirror the
// Rust contracts in `contracts/`.

import { ContractClient, type Simulation } from "./client";
import type { ContractClientConfig, ScAddress } from "./types";

export type Status = "Locked" | "Released" | "Refunded" | "Disputed" | "Expired" | "Cancelled";

export interface EscrowRecord {
  commission_id: ScAddress;
  client: ScAddress;
  artist: ScAddress;
  amount: bigint;
  status: Status;
  created_ledger: number;
}

/** Type of an escrow invocation from `contracts/escrow`. */
export class EscrowClient {
  constructor(private readonly client: ContractClient) {}

  static async for(config: ContractClientConfig): Promise<EscrowClient> {
    return new EscrowClient(await ContractClient.for(config));
  }

  simulateCreateEscrow(
    commissionId: string,
    client: ScAddress,
    artist: ScAddress,
    amount: number,
    configContract: ScAddress,
  ): Promise<Simulation> {
    return this.client.simulate("create_escrow", [
      commissionId,
      client,
      artist,
      { type: "i128", value: amount },
      configContract,
    ]);
  }

  simulateOpenDispute(commissionId: string, by: ScAddress): Promise<Simulation> {
    return this.client.simulate("open_dispute", [commissionId, by]);
  }

  simulateRelease(commissionId: string, configContract: ScAddress): Promise<Simulation> {
    return this.client.simulate("release_payment", [commissionId, configContract]);
  }

  simulateRefund(commissionId: string, configContract: ScAddress): Promise<Simulation> {
    return this.client.simulate("refund_client", [commissionId, configContract]);
  }

  /** Read-only: fetch an escrow record. */
  async getEscrow(commissionId: string): Promise<EscrowRecord | undefined> {
    const simulation = await this.client.simulate("get_escrow", [commissionId]);
    return simulation.result as EscrowRecord | undefined;
  }
}