// Smoke tests for the contract-interaction bindings (issue #866).
//
// The transaction-building client talks to Horizon/RPC over the network, so
// it is not exercisable here without a live network. What *is* testable, and
// what actually breaks in practice, is the argument encoding: `toScVal` is the
// seam between a JS application and every Soroban contract, and the event
// decoder the seam back.

import { scValToNative } from "@stellar/stellar-sdk";
import { describe, expect, it, vi } from "vitest";

import * as bindings from "../src/index";
import { EscrowClient, decodeRawEvents, subscribeTransaction, toScVal } from "../src/contracts";

describe("contract client exports", () => {
  it("exports EscrowClient and omits clients for contracts absent from the workspace", () => {
    expect(EscrowClient).toBeDefined();
    expect("CommissionClient" in bindings).toBe(false);
    expect("DisputeClient" in bindings).toBe(false);
    expect("CampaignClient" in bindings).toBe(false);
  });
});

describe("toScVal", () => {
  it("encodes a plain i128 amount as an i128 ScVal that round-trips", () => {
    const encoded = toScVal({ type: "i128", value: 250000000n });
    expect(scValToNative(encoded)).toBe(250000000n);
  });

  it("leaves values without an explicit type to nativeToScVal", () => {
    // A plain number maps to an i64 by default; EscrowClient passes
    // {"type":"i128"} to be explicit about amount widths.
    const encoded = toScVal(7);
    expect(encoded).toBeDefined();
  });
});

describe("decodeRawEvents", () => {
  it("returns an empty list for garbage input", () => {
    expect(decodeRawEvents(null)).toEqual([]);
    expect(decodeRawEvents("not-an-array")).toEqual([]);
  });

  it("extracts decoded events and drops undecodable entries", () => {
    const raw = [
      { decoded: { topic: ["deposit"], data: { amount: 42 } } },
      { undecoded: true },
      null,
      42,
    ];
    expect(decodeRawEvents(raw)).toEqual([{ topic: ["deposit"], data: { amount: 42 } }]);
  });
});

describe("subscribeTransaction", () => {
  it("decodes events from getTransaction on terminal SUCCESS and filters malformed entries", async () => {
    const getTransactionStatus = vi
      .fn()
      .mockResolvedValueOnce({ status: "NOT_FOUND" })
      .mockResolvedValueOnce({ status: "SUCCESS" });
    const getTransaction = vi.fn().mockResolvedValue({
      events: [
        { decoded: { topic: ["escrow_created"], data: { amount: "100" } } },
        { undecoded: true },
        null,
      ],
    });

    const result = await subscribeTransaction(
      { getTransactionStatus, getTransaction },
      "txhash-1",
      { pollIntervalMs: 0, maxPolls: 5 },
    );

    expect(result).toEqual({
      hash: "txhash-1",
      finalStatus: "SUCCESS",
      events: [{ topic: ["escrow_created"], data: { amount: "100" } }],
    });
    expect(getTransaction).toHaveBeenCalledWith("txhash-1");
  });

  it("decodes events from getTransaction on terminal FAILED", async () => {
    const getTransactionStatus = vi.fn().mockResolvedValue({ status: "FAILED" });
    const getTransaction = vi.fn().mockResolvedValue({
      events: [{ decoded: { topic: ["error"], data: { code: 1 } } }],
    });

    const result = await subscribeTransaction(
      { getTransactionStatus, getTransaction },
      "txhash-2",
      { pollIntervalMs: 0, maxPolls: 2 },
    );

    expect(result).toEqual({
      hash: "txhash-2",
      finalStatus: "FAILED",
      events: [{ topic: ["error"], data: { code: 1 } }],
    });
  });

  it("falls back to [] when getTransaction is omitted or returns no events", async () => {
    const statusOnly = await subscribeTransaction(
      { getTransactionStatus: vi.fn().mockResolvedValue({ status: "SUCCESS" }) },
      "txhash-3",
      { pollIntervalMs: 0, maxPolls: 2 },
    );
    expect(statusOnly).toEqual({ hash: "txhash-3", finalStatus: "SUCCESS", events: [] });

    const emptyEvents = await subscribeTransaction(
      {
        getTransactionStatus: vi.fn().mockResolvedValue({ status: "SUCCESS" }),
        getTransaction: vi.fn().mockResolvedValue({}),
      },
      "txhash-4",
      { pollIntervalMs: 0, maxPolls: 2 },
    );
    expect(emptyEvents).toEqual({ hash: "txhash-4", finalStatus: "SUCCESS", events: [] });
  });
});