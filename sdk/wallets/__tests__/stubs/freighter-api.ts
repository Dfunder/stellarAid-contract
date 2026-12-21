// Lightweight stand-in for @stellar/freighter-api so detection tests run
// without installing the real extension SDK.
export const isBrowser = true;

export async function isConnected(): Promise<{ isConnected: boolean; error?: never }> {
  return { isConnected: true };
}

export async function requestAccess(): Promise<{ address?: string; error?: never }> {
  return { address: "GCUSTOMTESTADDRESS" };
}

export async function signTransaction(): Promise<{ signedTxXdr?: string; error?: never }> {
  return { signedTxXdr: "TEST_XDR" };
}
