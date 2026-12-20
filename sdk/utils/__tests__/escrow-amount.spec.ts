import { describe, expect, it, vi } from 'vitest';

import {
  EscrowAmountValidationError,
  GET_ESCROW_AMOUNT_METHOD,
  getEscrowAmount,
} from '../../src/escrow_amount.js';

describe('getEscrowAmount', () => {
  it('parses a valid decimal string returned by the view invoker', async () => {
    const invoke = vi.fn().mockResolvedValue('250000000');
    await expect(getEscrowAmount(invoke, 'CESCROW', 'comm-42')).resolves.toBe(250000000n);
    expect(invoke).toHaveBeenCalledWith('CESCROW', GET_ESCROW_AMOUNT_METHOD, ['comm-42']);
  });

  it('throws EscrowAmountValidationError with path on malformed values', async () => {
    for (const bad of ['12.34', '01', '', 'abc', 100, null]) {
      const invoke = vi.fn().mockResolvedValue(bad);
      await expect(getEscrowAmount(invoke, 'CESCROW', 'comm-99')).rejects.toThrow(
        EscrowAmountValidationError
      );
      await expect(getEscrowAmount(invoke, 'CESCROW', 'comm-99')).rejects.toThrow(
        /get_escrow_amount\(comm-99\):/
      );
    }
  });
});
