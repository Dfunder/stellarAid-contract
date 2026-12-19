import type { WalletAdapter } from "./types";

// Minimal subset of the albedo-link API surface.
interface AlbedoLib {
  publicKey(params?: { token?: string }): Promise<{ pubkey: string }>;
  tx(params: {
    xdr: string;
    network?: string;
    submit?: boolean;
  }): Promise<{ signed_envelope_xdr: string }>;
}

declare const window: Window & { albedo?: AlbedoLib };

export class AlbedoError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "AlbedoError";
  }
}

function isAlbedoLib(value: unknown): value is AlbedoLib {
  if (value === null || typeof value !== "object") {
    return false;
  }
  const candidate = value as { publicKey?: unknown; tx?: unknown };
  return typeof candidate.publicKey === "function" && typeof candidate.tx === "function";
}

// albedo-link is also available as an ES module default export.
let _albedo: AlbedoLib | undefined;

async function loadAlbedoModule() {
  try {
    return await import("albedo-link");
  } catch {
    throw new AlbedoError("albedo-link is not installed. Run: npm install albedo-link");
  }
}

async function getAlbedo(): Promise<AlbedoLib> {
  if (_albedo) return _albedo;
  if (typeof window !== "undefined" && window.albedo) {
    if (!isAlbedoLib(window.albedo)) {
      throw new AlbedoError("window.albedo has an invalid shape: expected publicKey and tx functions");
    }
    _albedo = window.albedo;
    return _albedo;
  }

  const mod = await loadAlbedoModule();
  const candidate: unknown = "default" in mod && mod.default !== undefined ? mod.default : mod;
  if (!isAlbedoLib(candidate)) {
    throw new AlbedoError("albedo-link module has an invalid shape: expected publicKey and tx functions");
  }

  _albedo = candidate;
  return _albedo;
}

export class AlbedoAdapter implements WalletAdapter {
  readonly name = "Albedo";

  private _publicKey: string | null = null;

  isAvailable(): boolean {
    // Albedo works via a popup — no extension required. Always available in a browser.
    return typeof window !== "undefined";
  }

  async connect(): Promise<string> {
    const albedo = await getAlbedo();
    const { pubkey } = await albedo.publicKey();
    this._publicKey = pubkey;
    return pubkey;
  }

  async sign(xdr: string): Promise<string> {
    const albedo = await getAlbedo();
    const { signed_envelope_xdr } = await albedo.tx({ xdr, submit: false });
    return signed_envelope_xdr;
  }

  disconnect(): void {
    this._publicKey = null;
  }
}
