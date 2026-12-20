# Wallet Sign Timeout Contract

`wallet_sign_timeout` implements ledger-based signature execution timeouts, allowing intent pre-authorization and clean retry loops if transactions expire before being signed.

## Status

- **Status**: Work in Progress / Experimental. Not audited; do not deploy to mainnet.
- **Manifest**: Restored and standardized with Soroban SDK 21 and workspace conventions (closes #1145).
- **Logic & Security**: Open defects and hardening work are listed under [Limitations](#limitations).

## Public API

| Method | Auth required | Behaviour |
|--------|---------------|-----------|
| `initiate_action(user)` | `user` | Replaces any pending action for `user` with a new `DelayedState { value: 1, initiator: user }` in temporary storage. |
| `execute_with_timeout(user, max_ledger_sequence)` | `user` | Completes the pending action if the current ledger is at or before `max_ledger_sequence` and a pending action exists. Completing it removes the pending action. |

## States

Each user has at most one pending action, stored under `DataKey::PendingExecution(user)`:

```text
(none) --initiate_action--> Pending --execute_with_timeout (in time)--> (none)
Pending --initiate_action--> Pending            (previous state replaced: clean retry)
Pending --execute_with_timeout (too late)--> panic "Signing timed out"
(none)  --execute_with_timeout--> panic "No pending action ..."
```

## Timeout semantics

- Time is measured in **ledger sequence numbers**, not wall-clock time. The deadline is the `max_ledger_sequence` argument that the caller passes to `execute_with_timeout`.
- The check is `env.ledger().sequence() > max_ledger_sequence`. Executing exactly on `max_ledger_sequence` is still allowed.
- Ledgers close roughly every 5 seconds, so a 60-second window is about 12 ledgers. The contract does not enforce this and it is only a sizing guide for clients.
- The pending state lives in **temporary** storage, so an entry that is never executed expires with the ledger's temporary-entry TTL.

## Limitations

- The deadline is not stored at `initiate_action`; the caller supplies it at execution time, so the contract does not enforce a window set at initiation. Tracked in [#1192](https://github.com/Dfunder/stellarAid-contract/issues/1192).
- The timeout path removes the pending entry and then panics. A panic reverts the invocation, so that removal does not persist. Tracked in [#1188](https://github.com/Dfunder/stellarAid-contract/issues/1188) and [#1190](https://github.com/Dfunder/stellarAid-contract/issues/1190).
- Failures are panics with free-text messages rather than typed errors. Tracked in [#1188](https://github.com/Dfunder/stellarAid-contract/issues/1188).
- There is no explicit TTL or cleanup policy. Tracked in [#1190](https://github.com/Dfunder/stellarAid-contract/issues/1190).
- No events are emitted for lifecycle transitions. Tracked in [#1191](https://github.com/Dfunder/stellarAid-contract/issues/1191).
- The stored `value` is a placeholder (`1`) and nothing ties an action to a specific payload, so replay and confused execution are possible. Tracked in [#1192](https://github.com/Dfunder/stellarAid-contract/issues/1192).
- There are no unit tests yet. Tracked in [#1189](https://github.com/Dfunder/stellarAid-contract/issues/1189).

## Build

```bash
cargo check -p wallet_sign_timeout --target wasm32-unknown-unknown
cargo build -p wallet_sign_timeout --target wasm32-unknown-unknown --release
```
