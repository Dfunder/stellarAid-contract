import { describe, expect, it } from 'vitest';
import { normalizeWalletError } from '../../wallets/errors';

describe('normalizeWalletError', () => {
  it('maps missing wallet errors', () => {
    expect(normalizeWalletError(new Error('Freighter is not installed')).code).toBe(
      'FREIGHTER_NOT_INSTALLED'
    );
    expect(normalizeWalletError({ message: 'wallet not detected' }).code).toBe(
      'FREIGHTER_NOT_INSTALLED'
    );
  });

  it('maps user rejection errors', () => {
    expect(normalizeWalletError(new Error('User denied access')).code).toBe('USER_REJECTED');
    expect(normalizeWalletError('Transaction rejected')).toMatchObject({
      code: 'USER_REJECTED',
    });
    expect(normalizeWalletError(new Error('Request cancelled')).code).toBe('USER_REJECTED');
  });

  it('maps network errors', () => {
    expect(normalizeWalletError(new Error('Network request failed')).code).toBe('NETWORK_ERROR');
    expect(normalizeWalletError(new Error('Request timed out')).code).toBe('NETWORK_ERROR');
  });

  it('falls back for unknown errors', () => {
    expect(normalizeWalletError(new Error('something strange'))).toMatchObject({
      code: 'UNKNOWN',
      message: 'something strange',
    });
    expect(normalizeWalletError(undefined)).toMatchObject({
      code: 'UNKNOWN',
      message: 'An unknown wallet error occurred.',
    });
  });
});
