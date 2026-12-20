declare module "albedo-link" {
  export interface AlbedoModule {
    publicKey(params?: { token?: string }): Promise<{ pubkey: string }>;
    tx(params: {
      xdr: string;
      network?: string;
      submit?: boolean;
    }): Promise<{ signed_envelope_xdr: string }>;
  }

  export const publicKey: AlbedoModule["publicKey"] | undefined;
  export const tx: AlbedoModule["tx"] | undefined;
  const albedo: AlbedoModule | undefined;
  export default albedo;
}
