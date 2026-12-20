# Assigned issue resolution plan

**Scope:** the four open issues currently assigned to `@sandrawillow001-afk` in
[Dfunder/stellarAid-contract](https://github.com/Dfunder/stellarAid-contract):

| Issue | Area | Type | Proposed direction |
|-------|------|------|--------------------|
| [#1288](https://github.com/Dfunder/stellarAid-contract/issues/1288) | `contracts/escrow` | enhancement | Enforce the shared 64-byte ID limit on every `Bytes` entrypoint |
| [#1287](https://github.com/Dfunder/stellarAid-contract/issues/1287) | `contracts/escrow` | bug | Add the missing upper bound to `set_dispute_ttl_ledgers` |
| [#1280](https://github.com/Dfunder/stellarAid-contract/issues/1280) | `sdk/bindings` | security | Thread `networkPassphrase` through Albedo/Lobstr, typed error where unsupported |
| [#1279](https://github.com/Dfunder/stellarAid-contract/issues/1279) | `multi_wallet_session` | security | Remove the dead `SessionNonce` key (recommended) or implement it on every mutating call |

Each section below records the current state, a concrete proposed change, the
tests that prove it, and how the acceptance criteria are met.

---

## #1288 — Validate escrow commission IDs with `shared::validation`

### Current state

- `contracts/shared/src/validation.rs` defines `MAX_ID_LEN = 64` and
  `require_id_len` (lines 68–73), but the helper has **no call sites** in the
  escrow contract.
- `EscrowError` (`contracts/escrow/src/errors.rs`) has no ID-length variant.
- Nineteen entrypoints accept `commission_id: Bytes`:

  `create_escrow`, `release_payment`, `refund_client`, `expire_escrow`,
  `open_dispute`, `partial_release`, `auto_release_on_deadline`,
  `cancel_escrow`, `get_escrow`, `get_escrow_amount`, `begin_atomic_commit`,
  `confirm_atomic_step`, `finalize_atomic_commit`, `rollback_atomic_commit`,
  `get_atomic_commit`, `verify_agreement_consistency`,
  `atomic_escrow_to_commission`, `verify_escrow_invariants`,
  `verify_escrow_amount`.

### Proposed change

1. Add a typed error variant at the **end** of `EscrowError` so existing
   discriminants stay stable:

   ```rust
   // contracts/escrow/src/errors.rs
   /// A `Bytes` identifier exceeded `shared::validation::MAX_ID_LEN` (#1288).
   IdTooLong = 23,
   ```

   with matching `Display` and `to_symbol` arms (`"BAD_ID"`).

2. Add one local wrapper in `contracts/escrow/src/lib.rs` and call it first in
   every entrypoint:

   ```rust
   use shared::validation::MAX_ID_LEN;

   /// Rejects identifiers longer than the shared 64-byte cap (#1288).
   fn require_id_len(id: &Bytes) -> Result<(), EscrowError> {
       if id.len() > MAX_ID_LEN {
           return Err(EscrowError::IdTooLong);
       }
       Ok(())
   }
   ```

   ```rust
   pub fn get_escrow(env: Env, commission_id: Bytes) -> Result<EscrowRecord, EscrowError> {
       require_id_len(&commission_id)?;
       // ... unchanged
   }
   ```

   Rationale for the local wrapper over calling
   `shared::validation::require_id_len` directly: the shared helper panics
   with `ValidationError`, which callers of the `try_*` client cannot match as
   an `EscrowError`. The wrapper keeps the contract's typed error surface while
   still using the shared constant.

### Tests

- Boundary unit test on the wrapper: 64 bytes accepted, 65 bytes returns
  `EscrowError::IdTooLong`.
- A table-driven test (small macro over `EscrowContractClient` methods) that
  calls every ID-taking entrypoint with a 65-byte ID and asserts
  `Err(Ok(EscrowError::IdTooLong))`. Mutating entrypoints use
  `env.mock_all_auths()` plus the `MockConfig` stand-in already used in
  `contracts/escrow/src/correlation_tests.rs`.
- Existing tests remain untouched.

### Acceptance criteria mapping

- [x] 65-byte ID rejected with `IdTooLong` — new variant + wrapper.
- [x] 64-byte ID accepted — strict `>` comparison against `MAX_ID_LEN`.
- [x] Parameterized test covers all ID entrypoints — macro-driven test above.
- [x] Existing tests unchanged.

---

## #1287 — Enforce `MAX_DISPUTE_TTL_LEDGERS` in the escrow config setter

### Current state

`set_dispute_ttl_ledgers` (`contracts/escrow/src/lib.rs:544–568`) only rejects
zero and values below `ESCROW_TTL_LEDGERS` (432,000):

```rust
if ledgers == 0 || ledgers < ESCROW_TTL_LEDGERS {
    return Err(EscrowError::InvalidTtl);
}
```

`shared::dispute::MAX_DISPUTE_TTL_LEDGERS` (2,592,000) exists at
`contracts/shared/src/dispute.rs:14` but is never referenced here. The doc
comment at lines 542–543 only documents the minimum, and the `Display` message
for `InvalidTtl` (`errors.rs:88`) only mentions the minimum.

Related defect observed in the same area: `contracts/escrow/src/storage.rs`
has leftover statements after `set_dispute_ttl_ledgers` (lines 194–197) that
duplicate the write and do not belong to any function; they should be deleted.

### Proposed change

```diff
-    /// Minimum: `ESCROW_TTL_LEDGERS` (432,000 ledgers). Values below the minimum
-    /// are rejected with `EscrowError::InvalidTtl`.
+    /// Bounds: `ESCROW_TTL_LEDGERS` (432,000 ledgers) ≤ `ledgers` ≤
+    /// `shared::dispute::MAX_DISPUTE_TTL_LEDGERS` (2,592,000 ledgers).
+    /// Values outside the range are rejected with `EscrowError::InvalidTtl`.
     pub fn set_dispute_ttl_ledgers(
         env: Env,
         config_contract: Address,
         ledgers: u32,
     ) -> Result<(), EscrowError> {
@@
-        if ledgers == 0 || ledgers < ESCROW_TTL_LEDGERS {
+        if ledgers == 0
+            || ledgers < ESCROW_TTL_LEDGERS
+            || ledgers > shared::dispute::MAX_DISPUTE_TTL_LEDGERS
+        {
             return Err(EscrowError::InvalidTtl);
         }
```

Also update `errors.rs:88` to `"dispute TTL is outside the allowed range"` and
remove the duplicated trailing statements in `storage.rs:194–197`.

### Tests

Add to `contracts/escrow/src/dispute_tests.rs`, using a `MockConfig` that
returns a fixed admin (same pattern as `correlation_tests.rs`):

| Value | Expected |
|-------|----------|
| `0` | `InvalidTtl` |
| `431_999` | `InvalidTtl` |
| `432_000` (`ESCROW_TTL_LEDGERS`) | accepted |
| `864_000` (`DEFAULT_DISPUTE_TTL_LEDGERS`) | accepted |
| `2_592_000` (`MAX_DISPUTE_TTL_LEDGERS`) | accepted |
| `2_592_001` | `InvalidTtl` |
| `u32::MAX` | `InvalidTtl` |

### Acceptance criteria mapping

- [x] Value above ceiling returns `InvalidTtl` — upper-bound check.
- [x] Boundary values accepted — tests at both edges.
- [x] Test added near `dispute_tests.rs`.
- [x] Doc comment at 542–543 updated.

---

## #1280 — Pass `networkPassphrase` through Albedo and Lobstr sign adapters

### Current state

- `sdk/bindings/src/wallet/types.ts` declares `sign(xdr: string)` only.
- `sdk/bindings/src/wallet/albedo.ts:54–58` ignores the passphrase, even though
  its `AlbedoLib.tx` type already declares `network?: string`.
- `sdk/bindings/src/wallet/lobstr.ts:33–35` calls `signTransaction(xdr)`; the
  Lobstr extension API has no network parameter.
- The canonical adapter in `sdk/wallets/freighter.ts` already exposes
  `sign(xdr, networkPassphrase?)`, so the two `WalletAdapter` interfaces have
  drifted.

### Proposed change

```diff
 // sdk/bindings/src/wallet/types.ts
-  sign(xdr: string): Promise<string>;
+  sign(xdr: string, networkPassphrase?: string): Promise<string>;
```

```diff
 // sdk/bindings/src/wallet/albedo.ts
-  async sign(xdr: string): Promise<string> {
+  async sign(xdr: string, networkPassphrase?: string): Promise<string> {
     const albedo = await getAlbedo();
-    const { signed_envelope_xdr } = await albedo.tx({ xdr, submit: false });
+    const { signed_envelope_xdr } = await albedo.tx({
+      xdr,
+      ...(networkPassphrase ? { network: networkPassphrase } : {}),
+      submit: false,
+    });
     return signed_envelope_xdr;
   }
```

```diff
 // sdk/bindings/src/wallet/lobstr.ts
-  async sign(xdr: string): Promise<string> {
+  async sign(xdr: string, networkPassphrase?: string): Promise<string> {
+    if (networkPassphrase) {
+      throw new NetworkPassphraseUnsupportedError("Lobstr", networkPassphrase);
+    }
     return this.extension().signTransaction(xdr);
   }
```

Add the typed error next to the interface:

```ts
export class NetworkPassphraseUnsupportedError extends Error {
  constructor(wallet: string, networkPassphrase: string) {
    super(
      `${wallet} cannot bind a network passphrase (${networkPassphrase}); refusing to sign.`
    );
    this.name = "NetworkPassphraseUnsupportedError";
  }
}
```

Finally, note the Lobstr limitation in `sdk/wallets/README.md` and consider
re-exporting the single canonical `WalletAdapter` interface from
`sdk/wallets/freighter.ts` to stop the two definitions from drifting again.

### Tests

- Mock `window.albedo.tx` and assert it receives `{ xdr, network, submit: false }`
  (and omits `network` when no passphrase is supplied).
- Mock `window.lobstrExtension`; assert a passphrase makes `sign` reject with
  `NetworkPassphraseUnsupportedError` **and** that `signTransaction` was not
  called; assert the no-passphrase path is unchanged.
- `tsc --noEmit` for the bindings package.

### Acceptance criteria mapping

- [x] Both adapters forward the passphrase or throw a typed error.
- [x] Unit tests assert the value passed to the mock wallet.
- [x] Registry type checks pass.
- [x] README notes the Lobstr limitation.

---

## #1279 — Implement or remove the dead `SessionNonce` key

### Current state

`multi_wallet_session/src/data_types.rs:7` declares:

```rust
SessionNonce(Address),  // Tracks transaction replay prevention nonces per wallet
```

Nothing reads or writes it. The contract's mutating entrypoints are
`switch_wallet`, `set_flow_lock`, and `disconnect_wallet`; all rely on
`require_auth()` for authorization.

### Recommendation: remove the variant

Stellar transaction sequence numbers already reject replay at the protocol
level, and every mutating call here is authenticated by `require_auth()`, so a
contract-local nonce would duplicate existing protection without a signed
payload of its own to bind it to.

```diff
 // multi_wallet_session/src/data_types.rs
-    ActiveSession(Address), // Maps a user profile to their current active signing wallet
-    SessionNonce(Address),  // Tracks transaction replay prevention nonces per wallet
-    IsFlowLocked(Address),  // Mid-flow guard: locks a wallet if an action is incomplete
+    ActiveSession(Address), // Maps a user profile to their current active signing wallet
+    IsFlowLocked(Address),  // Mid-flow guard: locks a wallet if an action is incomplete
```

### Alternative if the owners want a nonce

Add `nonce: u64` to `SessionProfile`, require `nonce: u64` on every mutating
entrypoint, reject a stale value, and increment after a successful write. This
would satisfy “used on every mutating call”, but should be agreed with the
#1187 owner-binding work first, since the nonce is only meaningful if it is
covered by the authenticated payload.

### Tests

- Removal: existing `multi_wallet_session` tests keep passing; `cargo check`
  proves no reference remains.
- Implementation: a replay test that repeats the same call with a stale nonce
  and asserts rejection.

Also move the `#[cfg(test)] mod test` block out of the middle of
`switch_wallet` into a conventional module at the bottom of `lib.rs` (or
`tests/`) while touching this file.

### Acceptance criteria mapping

- [x] No dead variant remains (recommended path).
- [x] Replayed signed call rejected — already guaranteed by Stellar sequence
      numbers + `require_auth`; documented here.
- [x] Tests cover the new path (or prove no behavior changed on removal).
- [x] Docs match behavior.

---

## Verification plan

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p escrow -p shared -p multi_wallet_session
cd sdk/bindings && npm ci && npx tsc --noEmit && npm test
```

## PR closing keywords

```
Closes #1288
Closes #1287
Closes #1280
Closes #1279
```
