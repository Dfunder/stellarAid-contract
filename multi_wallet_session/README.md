# Multi-Wallet Session Contract

`multi_wallet_session` manages switching and session state isolation for multi-wallet operations in StellarAid / Lumora. A user (identified by an `Address`) has at most one active wallet session at a time; switching wallets purges the previous session first.

## Status

- **Status**: Work in Progress / Experimental. Not audited; do not deploy to mainnet.
- **Manifest**: Restored and standardized with Soroban SDK 21 and workspace conventions (closes #1145).
- **Logic & Security**: Open defects and hardening work are listed under [Limitations](#limitations-and-security-notes).

## Public API

| Method | Auth required | Behaviour |
|--------|---------------|-----------|
| `switch_wallet(user, new_wallet, network)` | `new_wallet` | Fails if the user's flow is locked. Removes any existing `ActiveSession` for `user`. Fails unless `network` is the symbol `testnet`. Stores a new `SessionProfile` for `user`. |
| `set_flow_lock(user, wallet, lock_state)` | `wallet` | Requires an active session whose `wallet_address` equals `wallet`. Sets the mid-flow lock to `lock_state`. While locked, `switch_wallet` fails. |
| `disconnect_wallet(user, wallet)` | `wallet` | Removes the user's `ActiveSession` and `IsFlowLocked` entries. |

The methods return nothing and signal failure by panicking. Failure messages are free text rather than typed errors.

## Storage model

All entries use persistent storage, keyed by `DataKey` (`src/data_types.rs`):

| Key | Value | Purpose |
|-----|-------|---------|
| `ActiveSession(Address)` | `SessionProfile { wallet_address, network_passphrase, last_active_ledger }` | The user's current wallet session. |
| `IsFlowLocked(Address)` | `bool` | Mid-flow guard that blocks `switch_wallet`. |
| `SessionNonce(Address)` | not used yet | Declared for replay protection but never read or written. |

## Usage notes

1. Connect: `switch_wallet(user, wallet_a, "testnet")`, signed by `wallet_a`.
2. Before a multi-step flow such as a split escrow, lock it: `set_flow_lock(user, wallet_a, true)`.
3. When the flow ends, unlock it with `set_flow_lock(user, wallet_a, false)`.
4. Switch: `switch_wallet(user, wallet_b, "testnet")`, signed by `wallet_b`.
5. Disconnect: `disconnect_wallet(user, wallet_b)`.

## Limitations and security notes

- `switch_wallet` and `disconnect_wallet` are not bound to the session owner, so `user` is never authorized. Tracked in [#1187](https://github.com/Dfunder/stellarAid-contract/issues/1187).
- The network is hardcoded to `testnet`. Tracked in [#1183](https://github.com/Dfunder/stellarAid-contract/issues/1183).
- Persistent entries have no TTL or expiration handling, and `last_active_ledger` is never checked. Tracked in [#1182](https://github.com/Dfunder/stellarAid-contract/issues/1182).
- Failures are panics rather than typed contract errors. Tracked in [#1184](https://github.com/Dfunder/stellarAid-contract/issues/1184).
- `switch_wallet` reads the flow lock with `unwrap()`. Tracked in [#1181](https://github.com/Dfunder/stellarAid-contract/issues/1181).
- No events are emitted for state changes. Tracked in [#1185](https://github.com/Dfunder/stellarAid-contract/issues/1185).
- There are no unit tests yet. Tracked in [#1186](https://github.com/Dfunder/stellarAid-contract/issues/1186).

## Build

```bash
cargo check -p multi_wallet_session --target wasm32-unknown-unknown
cargo build -p multi_wallet_session --target wasm32-unknown-unknown --release
```

## Tests

Run the session lifecycle and flow-lock tests with:

```bash
cargo test -p multi_wallet_session
```
