import { afterEach, describe, expect, it, vi } from "vitest";

describe("AlbedoAdapter dynamic import", () => {
  afterEach(() => {
    vi.resetModules();
    vi.doUnmock("albedo-link");
  });

  it("connects and signs when albedo-link exports a valid default object", async () => {
    const publicKey = vi.fn().mockResolvedValue({ pubkey: "GALBEDO123" });
    const tx = vi.fn().mockResolvedValue({ signed_envelope_xdr: "SIGNED_XDR" });

    vi.doMock("albedo-link", () => ({
      default: { publicKey, tx },
    }));

    const { AlbedoAdapter } = await import("../src/wallet/albedo");
    const adapter = new AlbedoAdapter();

    await expect(adapter.connect()).resolves.toBe("GALBEDO123");
    await expect(adapter.sign("UNSIGNED_XDR")).resolves.toBe("SIGNED_XDR");
    expect(publicKey).toHaveBeenCalledTimes(1);
    expect(tx).toHaveBeenCalledWith({ xdr: "UNSIGNED_XDR", submit: false });
  });

  it("supports named publicKey and tx exports from albedo-link", async () => {
    const publicKey = vi.fn().mockResolvedValue({ pubkey: "GALBEDO456" });
    const tx = vi.fn().mockResolvedValue({ signed_envelope_xdr: "SIGNED_XDR_2" });

    vi.doMock("albedo-link", () => ({
      publicKey,
      tx,
    }));

    const { AlbedoAdapter } = await import("../src/wallet/albedo");
    const adapter = new AlbedoAdapter();

    await expect(adapter.connect()).resolves.toBe("GALBEDO456");
    await expect(adapter.sign("RAW_XDR")).resolves.toBe("SIGNED_XDR_2");
  });

  it("throws AlbedoError when albedo-link has an invalid shape", async () => {
    vi.doMock("albedo-link", () => ({
      default: { publicKey: "not-a-function" },
    }));

    const { AlbedoAdapter, AlbedoError } = await import("../src/wallet/albedo");
    const adapter = new AlbedoAdapter();

    await expect(adapter.connect()).rejects.toThrow(AlbedoError);
    await expect(adapter.connect()).rejects.toThrow(/invalid shape/);
  });

  it("throws AlbedoError when albedo-link cannot be imported", async () => {
    vi.doMock("albedo-link", () => {
      throw new Error("Cannot find module 'albedo-link'");
    });

    const { AlbedoAdapter, AlbedoError } = await import("../src/wallet/albedo");
    const adapter = new AlbedoAdapter();

    await expect(adapter.connect()).rejects.toThrow(AlbedoError);
    await expect(adapter.connect()).rejects.toThrow(/not installed/);
  });
});
