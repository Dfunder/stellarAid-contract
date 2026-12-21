import { beforeEach, describe, expect, it } from "vitest";
import { isFreighterInstalled } from "../freighter";

describe("Issue #1317: Freighter detection across SDK versions", () => {
  beforeEach(() => {
    delete window.freighterApi;
    delete window.freighter;
  });

  it("detects the SDK v3 provider shape (window.freighterApi)", () => {
    window.freighterApi = { isConnected: async () => ({ isConnected: true }) };

    expect(isFreighterInstalled()).toBe(true);
  });

  it("detects the legacy provider shape (window.freighter)", () => {
    window.freighter = { isConnected: async () => ({ isConnected: true }) };

    expect(isFreighterInstalled()).toBe(true);
  });

  it("reports unavailable when no Freighter provider is injected", () => {
    expect(isFreighterInstalled()).toBe(false);
  });
});
