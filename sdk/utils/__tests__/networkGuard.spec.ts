import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => ({
  isBrowser: true,
  isConnected: vi.fn(),
}));

vi.mock('@stellar/freighter-api', () => ({
  get isBrowser() {
    return mocks.isBrowser;
  },
  isConnected: mocks.isConnected,
}));

import { checkFreighterConnection } from '../networkGuard';

describe('checkFreighterConnection', () => {
  beforeEach(() => {
    mocks.isBrowser = true;
    mocks.isConnected.mockReset();
    vi.stubGlobal('window', {});
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('reports unavailable when there is no browser environment', async () => {
    mocks.isBrowser = false;
    const result = await checkFreighterConnection();
    expect(result).toMatchObject({ available: false, connected: false });
    expect(mocks.isConnected).not.toHaveBeenCalled();
  });

  it('reports unavailable when window is missing', async () => {
    vi.unstubAllGlobals();
    const result = await checkFreighterConnection();
    expect(result).toMatchObject({ available: false, connected: false });
    expect(mocks.isConnected).not.toHaveBeenCalled();
  });

  it('reports connected when Freighter is connected', async () => {
    mocks.isConnected.mockResolvedValue({ isConnected: true });
    await expect(checkFreighterConnection()).resolves.toEqual({
      available: true,
      connected: true,
    });
  });

  it('reports disconnected when Freighter is not connected', async () => {
    mocks.isConnected.mockResolvedValue({ isConnected: false });
    await expect(checkFreighterConnection()).resolves.toEqual({
      available: true,
      connected: false,
    });
  });

  it('returns the Freighter error message', async () => {
    mocks.isConnected.mockResolvedValue({ isConnected: false, error: 'not ready' });
    await expect(checkFreighterConnection()).resolves.toEqual({
      available: true,
      connected: false,
      error: 'not ready',
    });
  });

  it('catches errors thrown by the Freighter API', async () => {
    mocks.isConnected.mockRejectedValue(new Error('api failed'));
    await expect(checkFreighterConnection()).resolves.toEqual({
      available: true,
      connected: false,
      error: 'api failed',
    });
  });
});
