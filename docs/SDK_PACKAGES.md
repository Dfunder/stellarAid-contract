# TypeScript SDK packages

The repository has two TypeScript package contexts under `sdk/`. They have
different purposes and separate `package.json` files.

| Package | Path | Purpose |
|---|---|---|
| SDK utilities | `sdk/` | Utility modules and wallet helpers, including `donation-service.ts`, `src/`, `utils/`, and `wallets/`. |
| Bindings package | `sdk/bindings/` | `@stellaraid/wallet-adapters`: wallet adapters and contract-interaction bindings. |

## Commands for `sdk/`

Run from `sdk/`:

```bash
npm ci
npm test
npm run typecheck
```

## Commands for `sdk/bindings/`

Run from `sdk/bindings/`:

```bash
npm ci
npm run typecheck
npm run lint
npm test
npm run build
```

Use `sdk/bindings/` when you work on wallet adapters or contract bindings. Use
`sdk/` for shared utilities and helpers.
