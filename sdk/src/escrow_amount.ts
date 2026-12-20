/**
 * Typed SDK binding for the escrow amount view (closes #1093).
 *
 * The contract exposes `get_escrow_amount(commission_id) -> i128`. This helper
 * keeps the method name in one place and converts the RPC string to bigint.
 */

import { asBigIntString, ValidationError } from './net/validate.js';

export const GET_ESCROW_AMOUNT_METHOD = 'get_escrow_amount' as const;

export type ViewInvoker = (
  contract: string,
  method: string,
  args: readonly string[]
) => Promise<unknown>;

/** @deprecated Catch `ValidationError` from `./net/validate.js` or `EscrowAmountValidationError`. */
export class EscrowAmountValidationError extends Error {
  constructor(message: string) {
    super(message);
    this.name = 'EscrowAmountValidationError';
  }
}

/** Read the amount escrowed for one commission, never the contract balance. */
export async function getEscrowAmount(
  invoke: ViewInvoker,
  escrowContract: string,
  commissionId: string
): Promise<bigint> {
  const value = await invoke(escrowContract, GET_ESCROW_AMOUNT_METHOD, [commissionId]);
  try {
    return asBigIntString(value, `${GET_ESCROW_AMOUNT_METHOD}(${commissionId})`);
  } catch (error: unknown) {
    if (error instanceof ValidationError) {
      throw new EscrowAmountValidationError(error.message);
    }
    throw error;
  }
}
