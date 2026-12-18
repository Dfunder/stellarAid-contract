# Campaign Factory

Deploys campaign instance contracts. Admin-gated; stores the admin, an
initialized flag, the campaign registry, and the campaign Wasm hash.

## Errors

| Code | Variant | Meaning |
|------|---------|---------|
| 1 | `AlreadyInitialized` | The factory has already been initialized; `initialize` may only run once. |
| 2 | `NotInitialized` | The factory has not been initialized yet; admin-gated entry points fail until `initialize` has been called. |
| 3 | `WasmHashNotSet` | The campaign Wasm hash has not been set, so no campaign can be deployed. |
| 4 | `Unauthorized` | The caller is not the factory admin. |

Each variant carries a short doc comment on its declaration in
`contracts/campaign_factory/src/lib.rs`.
