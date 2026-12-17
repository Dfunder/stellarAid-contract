/**
 * Normalize wallet errors into a small, stable shape for callers.
 */

export type WalletErrorCode =
  | 'FREIGHTER_NOT_INSTALLED'
  | 'USER_REJECTED'
  | 'NETWORK_ERROR'
  | 'UNKNOWN';

export interface NormalizedWalletError {
  code: WalletErrorCode;
  message: string;
  cause?: unknown;
}

function messageOf(error: unknown): string {
  if (error instanceof Error) return error.message;
  if (typeof error === 'string') return error;
  if (typeof error === 'object' && error !== null && 'message' in error) {
    const message = (error as { message?: unknown }).message;
    if (typeof message === 'string') return message;
  }
  return '';
}

export function normalizeWalletError(error: unknown): NormalizedWalletError {
  const raw = messageOf(error);
  const lower = raw.toLowerCase();

  if (
    lower.includes('not installed') ||
    lower.includes('not available') ||
    lower.includes('not detected')
  ) {
    return {
      code: 'FREIGHTER_NOT_INSTALLED',
      message: 'Freighter wallet is not installed. Install the extension and try again.',
      cause: error,
    };
  }

  if (
    lower.includes('denied') ||
    lower.includes('rejected') ||
    lower.includes('declined') ||
    lower.includes('cancelled') ||
    lower.includes('canceled')
  ) {
    return {
      code: 'USER_REJECTED',
      message: 'The wallet request was rejected or cancelled.',
      cause: error,
    };
  }

  if (
    lower.includes('network') ||
    lower.includes('timeout') ||
    lower.includes('timed out') ||
    lower.includes('fetch')
  ) {
    return {
      code: 'NETWORK_ERROR',
      message: 'The wallet could not reach the network. Check your connection and try again.',
      cause: error,
    };
  }

  return {
    code: 'UNKNOWN',
    message: raw || 'An unknown wallet error occurred.',
    cause: error,
  };
}
