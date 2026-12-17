import { describe, expect, it, vi } from 'vitest';
import {
  DonationValidationError,
  classifySorobanRejection,
  donationMinimumHint,
  submitDonationPreflight,
} from '../../donation-service';

describe('donation-service validation', () => {
  it('runs the contract call for a valid positive amount', async () => {
    const call = vi.fn().mockResolvedValue('ok');
    await expect(submitDonationPreflight(1_000_000n, 'XLM', call)).resolves.toBe('ok');
    expect(call).toHaveBeenCalledOnce();
  });

  it('rejects zero and negative amounts as invalid', async () => {
    const call = vi.fn();
    await expect(submitDonationPreflight(0n, 'XLM', call)).rejects.toMatchObject({
      code: 'INVALID_AMOUNT',
    });
    await expect(submitDonationPreflight(-1n, 'USDC', call)).rejects.toMatchObject({
      code: 'INVALID_AMOUNT',
    });
    expect(call).not.toHaveBeenCalled();
  });

  it('rejects an amount below the per-asset minimum hint', async () => {
    const call = vi.fn();
    await expect(
      submitDonationPreflight(99n, 'USDC', call, { minimumByAsset: { USDC: 100n } })
    ).rejects.toBeInstanceOf(DonationValidationError);
    expect(call).not.toHaveBeenCalled();
  });

  it('returns undefined when no minimum hint exists for the asset', () => {
    expect(donationMinimumHint({}, 'XLM')).toBeUndefined();
    expect(donationMinimumHint({ minimumByAsset: { XLM: 1n } }, 'USDC')).toBeUndefined();
  });

  it('maps ledger amount-too-low and invalid-asset errors', async () => {
    await expect(
      submitDonationPreflight(10n, 'XLM', () => Promise.reject(new Error('amount too low')))
    ).rejects.toMatchObject({ code: 'AMOUNT_TOO_LOW' });

    await expect(
      submitDonationPreflight(10n, 'XLM', () => Promise.reject(new Error('invalid asset')))
    ).rejects.toMatchObject({ code: 'INVALID_ASSET' });
  });

  it('rethrows other contract errors unchanged', async () => {
    const error = new Error('boom');
    await expect(
      submitDonationPreflight(10n, 'XLM', () => Promise.reject(error))
    ).rejects.toBe(error);
  });

  it('classifies unknown rejection values', () => {
    expect(classifySorobanRejection(new Error('invalid asset'))).toEqual({
      kind: 'invalid_asset',
      detail: 'invalid asset',
    });
    expect(classifySorobanRejection('oops')).toEqual({ kind: 'unknown', cause: 'oops' });
  });
});
