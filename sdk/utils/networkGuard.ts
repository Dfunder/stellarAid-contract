/**
 * Small guard for checking the Freighter connection in browser and non-browser
 * environments. It never throws when browser globals or Freighter are missing.
 *
 * Network mismatch errors are surfaced as `NetworkMismatchError` so callers
 * can distinguish a wrong-network signature attempt from a transient
 * connection problem. No `process.env` is read here — the expected network is
 * passed in by the caller — so the module stays SSR-safe.
 */

import { isBrowser, isConnected } from '@stellar/freighter-api';

export interface FreighterConnection {
  available: boolean;
  connected: boolean;
  error?: string;
}

/** Thrown when a wallet/network mismatch would lead to signing on the wrong
 *  Stellar network. Callers catch this to fail closed instead of submitting
 *  a transaction to the wrong network. */
export class NetworkMismatchError extends Error {
  constructor(
    public readonly expected: string,
    public readonly actual: string,
  ) {
    super(
      `Stellar network mismatch: expected ${expected}, connected to ${actual}`,
    );
    this.name = 'NetworkMismatchError';
  }
}

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

export function hasBrowserGlobals(): boolean {
  return Boolean(isBrowser) && typeof window !== 'undefined';
}

/** Asserts the connected network matches the expected one, throwing
 *  NetworkMismatchError on mismatch so callers can fail closed. Returns the
 *  normalized actual network on match. `actual` may be omitted when the
 *  network cannot be determined, in which case no error is thrown (fail open
 *  on unknown rather than wrong network). */
export function assertNetwork(
  expected: string,
  actual?: string | null,
): void {
  if (actual === undefined || actual === null) return;
  if (String(actual).toLowerCase() !== String(expected).toLowerCase()) {
    throw new NetworkMismatchError(expected, String(actual));
  }
}

export async function checkFreighterConnection(): Promise<FreighterConnection> {
  if (!hasBrowserGlobals()) {
    return {
      available: false,
      connected: false,
      error: 'Freighter requires a browser environment.',
    };
  }

  try {
    const result = await isConnected();
    if (result.error) {
      return { available: true, connected: false, error: messageOf(result.error) };
    }
    return { available: true, connected: Boolean(result.isConnected) };
  } catch (error: unknown) {
    return { available: true, connected: false, error: messageOf(error) };
  }
}
