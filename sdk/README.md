# StellarAid SDK

Utilities and wallet helpers for StellarAid clients.

## Folders

| Path | Purpose |
|---|---|
| `utils/` | Small helpers shared by clients, such as SEP-0007 payment links (`sep7.ts`). Tests live in `utils/__tests__/`. |
| `wallets/` | Wallet adapter code, including the Freighter adapter (`freighter.ts`). |
| `src/` | TypeScript SDK modules for contract amounts, fees, pagination, status, and network validation (`src/net/`). |
| `bindings/` | Separate package (`@stellaraid/wallet-adapters`) for wallet adapters and generated contract bindings. It has its own `package.json`. |
| `donation-service.ts` | Donation preflight checks and typed donation errors. |

## Development commands

Run these from `sdk/`:

```bash
npm ci        # install dependencies
npm test      # run utility tests with vitest
npm run typecheck  # typecheck with tsc --noEmit
```

For the bindings package, run these from `sdk/bindings/`:

```bash
npm ci
npm run typecheck  # tsc --noEmit
npm run lint
npm test
npm run build
```

See `bindings/README.md` for wallet adapter and contract binding usage.
