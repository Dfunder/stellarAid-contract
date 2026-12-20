# Assigned issue resolution plan

**Scope:** the four open issues currently assigned to `@simonfrvr` in
[Dfunder/stellarAid-contract](https://github.com/Dfunder/stellarAid-contract):

| Issue | Area | Type | Proposed direction |
|-------|------|------|--------------------|
| [#1289](https://github.com/Dfunder/stellarAid-contract/issues/1289) | `contracts/verification` | enhancement | Bound `metadata_uri`, `note` and `revoke_reason` with the shared length limits |
| [#1292](https://github.com/Dfunder/stellarAid-contract/issues/1292) | `sdk` | bug | Reject non-finite `deadlineMs` and document the expiry boundary |
| [#1309](https://github.com/Dfunder/stellarAid-contract/issues/1309) | `sdk/bindings` | bug | Introduce a branded `HexBytes` type for byte IDs instead of `ScAddress`/`string` |
| [#1310](https://github.com/Dfunder/stellarAid-contract/issues/1310) | `sdk/bindings` | bug | Make every i128 binding parameter a `bigint` |

Line references are against `main` at the time of writing
(`dff9ed8`). Each section records the current state, a concrete proposed
change, the tests that prove it, and how the acceptance criteria are met.

---

## #1289 — Apply shared string-length validation to verification inputs

### Current state

- `contracts/shared/src/validation.rs` already defines the limits and helpers:
  - `MAX_DESCRIPTION_LEN = 512` (line 35),
  - `MAX_MEMO_LEN = 256` (line 38),
  - `require_string_len` (lines 51–56) which panics with
    `ValidationError::StringTooLong`,
  - `is_string_len_valid` (lines 60–62) which returns a `bool` instead.
- `contracts/verification/Cargo.toml` already depends on `shared`, so no new
  dependency is needed.
- Five entrypoints persist caller-supplied strings with no bound:
  - `submit_portfolio` (`contracts/verification/src/lib.rs:236–272`) stores
    `metadata_uri` on the `Portfolio` record.
  - `update_portfolio` (lines 276–321) replaces `metadata_uri`.
  - `review_portfolio` (lines 345–400) stores `note` in the history record.
  - `issue_badge` (lines 483–537) stores `note` in the badge history.
  - `revoke_badge` (lines 541–575) stores `reason` on the badge and in its
    history.
- `VerificationError` (`contracts/verification/src/errors.rs:6–21`) has no
  length-related variant.

### Proposed change

1. Add a typed error variant at the **end** of `VerificationError` so the
   existing discriminants stay stable:

   ```rust
   // contracts/verification/src/errors.rs
   /// A string argument exceeded the shared length limit (#1289).
   StringTooLong = 13,
   ```

   Add the matching `Display` arm (`"string too long"`) and
   `get_suggestion` arm (`symbol_short!("TOO_LONG")`).

2. Add one small local helper in `contracts/verification/src/lib.rs` that uses
   the shared predicate but keeps the contract's typed-error surface
   (`require_string_len` would panic with `ValidationError`, which `try_*`
   callers cannot match against `VerificationError`):

   ```rust
   use shared::validation::{is_string_len_valid, MAX_DESCRIPTION_LEN, MAX_MEMO_LEN};

   /// Rejects a string longer than the shared limit (#1289).
   fn require_str_len(s: &String, max_len: u32) -> Result<(), VerificationError> {
       if is_string_len_valid(s, max_len) {
           Ok(())
       } else {
           Err(VerificationError::StringTooLong)
       }
   }
   ```

3. Call it before any storage write, right after the authorization checks:

   ```rust
   // submit_portfolio / update_portfolio
   require_str_len(&metadata_uri, MAX_DESCRIPTION_LEN)?;

   // review_portfolio / issue_badge
   require_str_len(&note, MAX_MEMO_LEN)?;

   // revoke_badge
   require_str_len(&reason, MAX_MEMO_LEN)?;
   ```

4. Document the limits on the affected entrypoints (`metadata_uri` ≤ 512 bytes,
   `note`/`reason` ≤ 256 bytes) and in the verification contract README.

### Tests

Add to `contracts/verification/src/test.rs`, for each of the five entrypoints:

| Case | Expected |
|------|----------|
| empty string | accepted |
| exactly the limit (512 or 256 bytes) | accepted |
| limit + 1 byte | `Err(VerificationError::StringTooLong)` |
| multi-byte UTF-8 string whose byte length exceeds the limit | rejected (the limit is bytes, not chars) |

Also assert that a rejected call leaves no persistent state behind (no
portfolio created/updated, no badge issued/revoked, no history entry).

### Acceptance criteria mapping

- [x] Oversized strings rejected with `StringTooLong` — new variant + helper.
- [x] Boundary values accepted — `is_string_len_valid` uses `<=`.
- [x] Tests for each affected entrypoint — table above.
- [x] Limits documented — entrypoint docs + README.

---

## #1292 — Validate `deadlineMs` in `computeCampaignProgress`

### Current state

`sdk/src/campaign_progress.ts:17–49`:

- `deadlineMs` is a `number` parameter (line 20) that is copied into the result
  unchanged (line 46).
- `now` is guarded (`Number.isFinite(now) ? now : Date.now()`, line 39), but
  `deadlineMs` is not.
- `isExpired` is computed as `currentTime > deadlineMs` (line 47). With a bad
  deadline the result is silently wrong: `NaN` and `Infinity` always compare
  `false` (never expired), while `-Infinity` always compares `true`.
- `sdk/src/net/validate.ts` already exports a `ValidationError` class
  (`path`-aware), so no new error type is needed.

### Proposed change

```diff
+import { ValidationError } from "./net/validate";
+
 export function computeCampaignProgress(
   targetAmount: bigint,
   raisedAmount: bigint,
   deadlineMs: number,
   campaignId: string,
   now: number = Date.now()
 ): CampaignProgress {
+  if (!Number.isFinite(deadlineMs)) {
+    throw new ValidationError("deadlineMs must be a finite number", "deadlineMs");
+  }
   // ... unchanged
 }
```

Keep the existing `>` comparison (no behavior change for valid inputs) and
document the boundary convention in the function's JSDoc: a campaign is
**not** expired at exactly `now === deadlineMs`; expiry starts one millisecond
after the deadline. Also document that `deadlineMs` is an epoch-millisecond
timestamp and that `0` is a valid "already passed" deadline, distinct from a
missing one.

### Tests

Add `sdk/src/campaign_progress.spec.ts` (and widen the `sdk` test script from
`vitest run utils` to `vitest run utils src` so it runs):

| Case | Expected |
|------|----------|
| `deadlineMs = NaN` | throws `ValidationError` with path `deadlineMs` |
| `deadlineMs = Infinity` | throws |
| `deadlineMs = -Infinity` | throws |
| `now < deadlineMs` | `isExpired === false` |
| `now === deadlineMs` | `isExpired === false` (boundary) |
| `now === deadlineMs + 1` | `isExpired === true` |
| normal case | progress fields unchanged from today's output |

### Acceptance criteria mapping

- [x] `NaN`/`Infinity` deadline throws — finite check above.
- [x] Finite deadlines produce correct `isExpired` — boundary table.
- [x] Boundary convention documented and tested — JSDoc + `===` case.
- [x] Typecheck passes — `npm run typecheck` in `sdk`.

---

## #1309 — Model `commission_id` as a hex/bytes string, not `ScAddress`

### Current state

- `sdk/bindings/src/contracts/types.ts:33` defines `ScAddress` as a plain
  string alias, so a Stellar StrKey (`G...`/`C...`) and a hex byte id are
  interchangeable to the compiler.
- The records declare `commission_id: ScAddress`:
  - `EscrowRecord` (`contracts.ts:14–21`),
  - `AgreementRecord` (`contracts.ts:54–62`),
  - `DisputeRecord` (`contracts.ts:97–102`).
- Entrypoint parameters are plain `commissionId: string` at lines 31, 35, 39,
  43 and 48 (escrow), 72, 83, 87 and 91 (agreement), and 112, 113 and 124
  (dispute); `milestoneId` is a plain string at line 87.
- On the Rust side the id is raw bytes, not an address:
  `EscrowRecord.commission_id: Bytes` (`contracts/escrow/src/storage.rs:24`),
  and `DataKey::Escrow(Bytes)` keys storage by the same bytes. Passing a
  StrKey makes `toScVal` encode an address `ScVal` where `Bytes` is expected.

### Proposed change

1. Add a branded byte-string type next to `ScAddress` in
   `sdk/bindings/src/contracts/types.ts`:

   ```ts
   declare const hexBytesBrand: unique symbol;

   /** Even-length hex encoding of a Soroban `Bytes` value (ids, not addresses). */
   export type HexBytes = string & { readonly [hexBytesBrand]: "HexBytes" };

   const HEX_BYTES = /^(?:[0-9a-fA-F]{2})+$/;

   /** Runtime boundary for values decoded from JSON or entered by users. */
   export function asHexBytes(value: string, field = "id"): HexBytes {
     if (!HEX_BYTES.test(value)) {
       throw new TypeError(`${field} must be a non-empty, even-length hex string`);
     }
     return value as HexBytes;
   }
   ```

2. Use `HexBytes` for every byte-id field and parameter:
   - `commission_id` in `EscrowRecord`, `AgreementRecord`, `DisputeRecord`;
   - every `commissionId` parameter (escrow, agreement and dispute clients);
   - `milestoneId` in `simulateApproveMilestone`.

3. Validate external input at the boundary: call `asHexBytes` when reading
   records returned from simulation and in any UI/CLI parsing path, so a
   malformed value fails with a clear message instead of being encoded.

4. Document the distinction in `sdk/bindings/README.md`:
   `ScAddress` is a StrKey (account/contract address), `HexBytes` is the hex
   form of a Soroban `Bytes` id.

### Tests

Add to `sdk/bindings/test/bindings.test.ts`:

- Runtime: `asHexBytes("00ff")` accepted; `"abc"` (odd length), `"zz"`,
  `"GABC..."` (StrKey) and `""` rejected with `TypeError`.
- Compile-time, with `// @ts-expect-error` so `tsc` fails if the types ever
  widen again:

  ```ts
  const strkey = "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF";
  // @ts-expect-error a StrKey is not a byte id
  client.simulateCreateEscrow(strkey, clientAddr, artistAddr, 1n);
  ```

### Acceptance criteria mapping

- [x] Types distinguish addresses from byte IDs — branded `HexBytes`.
- [x] A StrKey passed as `commission_id` fails typecheck — `@ts-expect-error`
      test.
- [x] Runtime validator test added — `asHexBytes` table.
- [x] Docs updated — bindings README.

---

## #1310 — Change SDK binding amount parameters to `bigint`

### Current state

Every i128 wrapper takes a `number`, so values above
`Number.MAX_SAFE_INTEGER` (2^53 − 1) are silently rounded before
`nativeToScVal` ever sees them:

- `sdk/bindings/src/contracts/contracts.ts`:
  - `simulateCreateEscrow(..., amount: number)` (lines 31–33),
  - `simulateCreateAgreement(..., budgetUsdc: number, ...)` (lines 72–80),
  - `simulateResolve(..., clientAmount: number, artistAmount: number)`
    (lines 116–121),
  - `simulateCreateCampaign(..., goal: number, ...)` (lines 146–147),
  - `simulateDonate(..., amount: number, ...)` (lines 150–152).
- `sdk/bindings/src/contracts/client.ts:103–110`: `toScVal` accepts
  `{ type: "i128", value: bigint | string }`; the doc comment already says
  `bigint`, but the union keeps other call shapes legal and nothing rejects a
  `number` at runtime.

### Proposed change

1. Add a named alias in `sdk/bindings/src/contracts/types.ts`:

   ```ts
   /** A Soroban i128 amount. Always bigint: numbers lose precision above 2^53. */
   export type I128 = bigint;
   ```

2. Change all five amount parameters to `I128` (`bigint`) and pass them
   straight into the `{ type: "i128", value }` wrapper.

3. Tighten `toScVal` so the runtime matches the type:

   ```ts
   export function toScVal(value: unknown): ReturnType<typeof nativeToScVal> {
     if (value !== null && typeof value === "object" && "type" in value && value.type === "i128") {
       const amount = (value as { value: unknown }).value;
       if (typeof amount !== "bigint") {
         throw new TypeError(
           "i128 values must be bigint; numbers lose precision above 2^53"
         );
       }
       return nativeToScVal(amount, { type: "i128" });
     }
     return nativeToScVal(value);
   }
   ```

4. Update every caller and existing test/fixture that passes a numeric
   amount (`1` → `1n`, etc.).

### Tests

Add to `sdk/bindings/test/bindings.test.ts`:

- Round-trip a value above 2^53:

  ```ts
  const large = 9_007_199_254_740_993n; // 2^53 + 1
  expect(scValToNative(toScVal({ type: "i128", value: large }))).toBe(large);
  ```

- Negative and i128-boundary values (`-1n`, `i128::MIN`, `i128::MAX`) round
  trip.
- Runtime guard: `toScVal({ type: "i128", value: 1 as unknown as number })`
  throws `TypeError`.
- Compile-time guard with `// @ts-expect-error` on a wrapper call that passes
  a `number`, so widening a signature back to `number` breaks `tsc`.

### Acceptance criteria mapping

- [x] All i128 binding params are `bigint` — `I128` alias applied to the five
      wrappers.
- [x] A value above 2^53 round-trips through `toScVal` — round-trip test.
- [x] Existing tests updated — numeric literals become bigint literals.
- [x] Typecheck passes — `npm run typecheck` in `sdk/bindings`.

---

## Verification plan

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p verification -p shared

cd sdk/bindings && npm ci && npm run typecheck && npm test
cd .. && npm run typecheck && npm test
```

## PR closing keywords

```
Closes #1289
Closes #1292
Closes #1309
Closes #1310
```
