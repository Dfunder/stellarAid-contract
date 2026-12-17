/**
 * Small guard for checking the Freighter connection in browser and non-browser
 * environments. It never throws when browser globals or Freighter are missing.
 */

import { isBrowser, isConnected } from '@stellar/freighter-api';

export interface FreighterConnection {
  available: boolean;
  connected: boolean;
  error?: string;
}

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

export function hasBrowserGlobals(): boolean {
  return Boolean(isBrowser) && typeof window !== 'undefined';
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
