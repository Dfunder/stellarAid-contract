# @stellaraid/wallet-adapters

Unified wallet-adapter interface plus contract-interaction bindings for the
StellarAid contracts.

## Wallet adapters (`src/wallet`)

One `WalletAdapter` interface implemented for Freighter, Albedo and Lobstr, so
application code never touches a wallet vendor's API directly:

```ts
import { getDefaultAdapter } from "../src/index";

const wallet = getDefaultAdapter();
if (!wallet) {
  // Outside a browser (Node, SSR, tests) no adapter is available.
  throw new Error("No Stellar wallet available in this environment");
}
const publicKey = await wallet.connect();
const signedXdr = await wallet.sign(unsignedEnvelopeXdr);
```

* `connect()`: prompts for the user's `G...` public key.
* `sign(xdr)`: signs a base64 envelope and returns the signed XDR.
* `disconnect()`, `isAvailable()`: session and detection helpers.

`getDefaultAdapter()` returns `WalletAdapter | null`. It picks the first
available adapter in registry order (Freighter, Albedo, Lobstr) and returns
`null` when none is available, so always check the result before using it.

Albedo is popup-based and reports itself available whenever `window` exists.
In any browser without Freighter installed, `getDefaultAdapter()` therefore
returns Albedo, never Lobstr. Don't treat a non-null result as proof that a
wallet extension is installed. To use a specific wallet, select it by name and
check `isAvailable()` yourself:

```ts
import { getAdapterByName } from "../src/index";

const lobstr = getAdapterByName("Lobstr");
if (!lobstr?.isAvailable()) {
  throw new Error("Lobstr is not available");
}
```
* `connect()` — prompt for the user's `G...` public key.
* `sign(xdr)` — sign a base64 envelope and return the signed XDR.
* `disconnect()`, `isAvailable()` — session and detection helpers.

## Contract-interaction bindings (`src/contracts`, issue #866)

The adapters sign; `ContractClient` turns a method name and arguments into a
Soroban invocation and reads the result:

```ts
import {
  ContractClient,
  EscrowClient,
  TESTNET,
  getDefaultAdapter,
  type ContractClientConfig,
} from "../src/index";

const wallet = getDefaultAdapter();
if (!wallet) throw new Error("No Stellar wallet available");

const config: ContractClientConfig = {
  contractId: "C...",
  network: TESTNET,
  source: "G...",
  wallet, // must be a WalletAdapter, never null
};

// Simulate without paying, to see cost and events. Nothing is submitted.
const escrow = await EscrowClient.for(config);
const sim = await escrow.simulateCreateEscrow("commission-1", from, to, 1_000_000_000, configContract);
console.log(sim.minResourceFee, sim.events);

// Dry-run a dispute. simulate* methods NEVER submit a transaction.
const disputeSim = await escrow.simulateOpenDispute("commission-1", from);
if (disputeSim.error) throw new Error(disputeSim.error);

// Submit for real with ContractClient.send: build, sign through the wallet,
// submit, then poll until the transaction settles.
const client = await ContractClient.for(config);
const receipt = await client.send("open_dispute", ["commission-1", from]);
console.log(receipt.value); // { hash, status: "SUCCESS" | "FAILED" }
import { ContractClient, EscrowClient, TESTNET, type ContractClientConfig } from "../src/index";

const client = await EscrowClient.for({
  contractId: "C...",
  network: TESTNET,
  source: "G...",
  wallet: getDefaultAdapter(),
});

// simulate without paying, to show cost + events:
const sim = await client.simulateCreateEscrow("commission-1", from, to, 1_000_000_000, configContract);
console.log(sim.minResourceFee, sim.events);

// or build + sign + submit + poll to a terminal state:
const receipt = await client.simulateOpenDispute("commission-1", from);
```

Per-contract typed clients ([`contracts.ts`](src/contracts/contracts.ts)) pin the
on-chain signatures for supported workspace contracts:

* `EscrowClient` (`contracts/escrow`) — `simulateCreateEscrow`, `simulateOpenDispute`,
  `simulateRelease`, `simulateRefund`, and `getEscrow`.

For other registered workspace contracts (`contracts/verification`,
`contracts/multi_sig`, `contracts/campaign_factory`), use `ContractClient`
directly with `simulate(method, args)` / `send(method, args)`. Bindings for
absent crates (`commission_agreement`, `dispute_arbiter`, `campaign`) are not
exported.

Typed clients expose only `simulate*` methods and read-only getters. To submit
a transaction, call `ContractClient.send(method, args)` with the same method
name and arguments:

* `simulate` fetches the source account from Horizon, builds a single invoke
  transaction and simulates it to report the result, events and fee. It never
  signs or submits.
* `send` builds the invoke transaction, signs it through the wallet adapter,
  submits it and polls `getTransactionStatus` until it reaches a terminal state.

## Security & Dependency Auditing

`@stellaraid/wallet-adapters` dependencies are audited in CI via `npm audit --omit=dev` and verified against `audit-allowlist.json`.

* `npm run audit` — validates production dependencies against allowlisted exceptions.
* `npm run audit:strict` — fails on any unmitigated vulnerability with high/critical severity.
* See `docs/STORAGE.md` §9.6 for the full exception process and policy rationale.
`getTransactionStatus`.

### Argument encoding

`toScVal` converts JS values to Soroban `ScVal`s. StellarAid amounts are
`i128`, so they are passed explicitly:

```ts
client.simulate("deposit", [subscriber, { type: "i128", value: 10_0000000n }]);
```

### Events (`events.ts`)

`subscribeTransaction` is the "listening for events" surface — a polling loop
over `getTransactionStatus` matching the worker's lifecycle handling. When the
transaction reaches a terminal `SUCCESS` or `FAILED` status, it calls
`getTransaction(hash)` (when provided by the `RpcClient`) and decodes the raw
events with `decodeRawEvents`, falling back to `[]` when the RPC omits
`events`. `decodeRawEvents` converts the RPC's raw event fragments into
`ParsedEvent`s and filters out malformed entries.

## Checks

```bash
npm run check   # typecheck + lint + test + build
```
## Typecheck

The package has an explicit typecheck script that uses `tsc --noEmit` with
`sdk/bindings/tsconfig.json`:

```bash
cd sdk/bindings
npm run typecheck
```

This checks types without writing to `dist/`. Use `npm run build` when you need
the emitted files.
