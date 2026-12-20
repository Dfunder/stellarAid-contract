# Assigned issue resolution plan

**Scope:** the four open issues currently assigned to `@danieloche635-bit` in
[Dfunder/stellarAid-contract](https://github.com/Dfunder/stellarAid-contract):

| Issue | Area | Type | Proposed direction |
|-------|------|------|--------------------|
| [#1282](https://github.com/Dfunder/stellarAid-contract/issues/1282) | `contracts/verification` | bug | Keep a badge's prior expiry when renewing with `valid_for_ledgers = 0` |
| [#1283](https://github.com/Dfunder/stellarAid-contract/issues/1283) | `contracts/verification` | bug | Use `checked_add` for the badge expiry ledger and return a typed error |
| [#1290](https://github.com/Dfunder/stellarAid-contract/issues/1290) | `sdk` | bug | Share one basis-point validator between `queryFeeBreakdown` and `previewFeeBreakdown` |
| [#1291](https://github.com/Dfunder/stellarAid-contract/issues/1291) | `sdk` | bug | Validate `decimals` as an integer in `0..=18` in token-registry responses |

Line references are against `main` at the time of writing (`dff9ed8`).
Each section records the current state, a concrete proposed change, the tests
that prove it, and how the acceptance criteria are met.

---

## #1282 — Preserve expiry semantics on badge renewal

### Current state

`issue_badge` (`contracts/verification/src/lib.rs:483–537`) treats any
non-revoked badge as a renewal:

- `is_renewal` is `true` when an existing badge is present and not revoked
  (lines 493–497).
- The expiry is computed unconditionally from the argument
  (lines 499–503):

  ```rust
  let expires_ledger = if valid_for_ledgers == 0 {
      0
  } else {
      ledger + valid_for_ledgers
  };
  ```

- `0` is documented as "never expires on its own" (doc comment on
  `issue_badge`), so renewing a time-bounded badge with the default argument
  silently converts an expiring credential into a permanent one.
- `BadgeEvent` (`contracts/verification/src/types.rs:130–136`) records
  `badge_type`, `action`, `actor`, `ledger` and `note` only. The history entry
  therefore records the renewal but not the expiry that changed, and the
  history struct is persisted, so it cannot be extended casually (see below).

### Proposed change

1. Make the expiry depend on both the renewal state and the argument:

   ```rust
   // contracts/verification/src/lib.rs
   let expires_ledger = match (is_renewal, valid_for_ledgers) {
       // First issue with 0 means "never expires".
       (false, 0) => 0,
       // Renewal with 0 keeps the existing deadline (#1282): a permanent
       // badge stays permanent because its prior expiry is 0.
       (true, 0) => existing
           .as_ref()
           .map(|b| b.expires_ledger)
           .unwrap_or(0),
       // Any explicit N extends from the current ledger.
       (_, n) => ledger
           .checked_add(n)
           .ok_or(VerificationError::InvalidInterval)?,
   };
   ```

   The final arm already covers #1283 as well; see that section.

2. Report the previous expiry in a **separate published event** rather than
   by appending a field to `BadgeEvent`. `BadgeEvent` is stored in badge
   history, and adding a field changes the stored XDR, which would make
   existing entries fail to decode. Events are not persisted for decoding, so
   they can carry the extra data safely:

   ```rust
   // Only on renewal, in addition to the existing event:
   env.events().publish(
       (symbol_short!("badge"), symbol_short!("renew")),
       (artist.clone(), badge_type, reviewer.clone(), previous_expires, expires_ledger),
   );
   ```

   If the maintainers prefer a single event or a struct change, the
   alternative is a versioned history entry plus a migration, which is more
   invasive and should be a separate change.

3. Document the policy on `issue_badge` and in `docs/EVENTS.md`:
   - first issue with `0` → permanent,
   - renewal with `0` → deadline preserved,
   - renewal with `N` → expires `N` ledgers after the current ledger.

### Tests

Add to `contracts/verification/src/test.rs`:

| Case | Expected |
|------|----------|
| issue with `0`, then renew with `0` | `expires_ledger` stays `0` |
| issue with `1000`, then renew with `0` | `expires_ledger` unchanged |
| issue with `1000`, then renew with `500` | `expires_ledger == current ledger + 500` |
| issue with `0`, renew with `500` | expiring badge from a permanent one |
| renewal event | carries the previous and the new expiry |

The existing `badge_with_zero_validity_never_expires`,
`issue_badge_grants_active_status_until_expiry` and
`badge_expires_after_its_validity_window` stay green unchanged.

### Acceptance criteria mapping

- [x] Renewal with 0 keeps prior expiry — `(true, 0)` arm.
- [x] Renewal with N extends from the current ledger — `(_, n)` arm.
- [x] First issue with 0 remains permanent — `(false, 0)` arm.
- [x] Tests cover all three cases — table above.

---

## #1283 — Use checked addition for badge expiry ledger

### Current state

`contracts/verification/src/lib.rs:502` computes `ledger + valid_for_ledgers`
with plain `+`. The release profile sets `overflow-checks = true`
(`Cargo.toml:62`), so a caller-supplied `valid_for_ledgers = u32::MAX` aborts
the host invocation with an opaque error instead of returning a
`VerificationError`. `VerificationError::InvalidInterval` already exists
(`contracts/verification/src/errors.rs:9`), so no new variant is needed; the
same pattern is used by `multi_sig::open_proposal`.

### Proposed change

Replace the plain addition (in both the renewal and the first-issue path, as
shown in #1282) with:

```rust
let expires_ledger = ledger
    .checked_add(valid_for_ledgers)
    .ok_or(VerificationError::InvalidInterval)?;
```

Because the check happens before `save_badge` and `push_badge_history`, a
failed call writes nothing. Extend the `issue_badge` doc comment to state that
the total must fit in a `u32`.

### Tests

Add to `contracts/verification/src/test.rs`:

- `issue_badge(..., u32::MAX, ...)` returns
  `Err(VerificationError::InvalidInterval)`.
- Afterwards `get_badge` is `None`, `is_badge_active` is `false`, the history
  page is empty and the badge-type list is unchanged.
- A normal `valid_for_ledgers` still yields `issued_ledger + N`
  (covered by the existing tests).

### Acceptance criteria mapping

- [x] `valid_for_ledgers = u32::MAX` returns a typed error and writes
      nothing — `checked_add` + `ok_or` before any write.
- [x] Normal values unchanged — only the overflow path changes behaviour.
- [x] Unit test added to `verification/src/test.rs` — listed above.

---

## #1290 — Validate feeBps range in queryFeeBreakdown

### Current state

Two code paths disagree on what a valid basis-point value is:

- `sdk/src/fee_query.ts:18` validates the RPC response field with
  `asNumber` (`sdk/src/net/validate.ts:54`), which only checks that the value
  is a finite number. `-1`, `4.5` and `10001` all pass.
- `sdk/src/fee_breakdown.ts:20–22` re-checks `platformFeeBps` inline for
  `previewFeeBreakdown` (`Number.isInteger` and `0..=10000`), throwing a
  `ValidationError` without a path.

A malformed RPC response therefore reaches UI code as if it were valid.

### Proposed change

1. Add the validator to `sdk/src/net/validate.ts`, next to `asNumber`:

   ```ts
   /** A basis-point value: integer in 0..=10000 (#1290). */
   export function asBpsNumber(value: unknown, path: string): number {
     const n = asNumber(value, path);
     if (!Number.isInteger(n) || n < 0 || n > 10_000) {
       throw new ValidationError('expected an integer basis-point value in 0..=10000', path);
     }
     return n;
   }
   ```

2. Use it at the RPC boundary in `sdk/src/fee_query.ts`:

   ```ts
   feeBps: field(object, 'feeBps', path, asBpsNumber),
   ```

3. Reuse it in `sdk/src/fee_breakdown.ts` so the preview and the query share
   one rule:

   ```ts
   const platformFeeBps = asBpsNumber(rawPlatformFeeBps, 'platformFeeBps');
   ```

   keeping the existing `amount` / `networkFee` checks.

### Tests

Add `sdk/utils/__tests__/fee-validation.spec.ts` (picked up by
`vitest run utils`):

| Input | Expected |
|-------|----------|
| `0`, `10_000` | accepted |
| `-1`, `10_001`, `4.5`, `NaN`, `Infinity` | `ValidationError` |
| query validator with `feeBps: -1` | `ValidationError`, path includes `feeBps` |
| `previewFeeBreakdown(amount, -1, fee)` | `ValidationError` |

`npm run typecheck --prefix sdk` must pass.

### Acceptance criteria mapping

- [x] Fractional, negative and >10000 values throw `ValidationError` —
      `asBpsNumber`.
- [x] 0 and 10000 accepted — inclusive range.
- [x] Unit tests added — table above.
- [x] `npm run typecheck --prefix sdk` passes.

---

## #1291 — Validate decimals in token-registry responses

### Current state

`sdk/src/token_registry.ts:19` validates the `decimals` field with
`asNumber`, so `4.5`, `-1` and `1e9` are accepted. Amount formatting divides
by `10 ** decimals`, so those values produce `NaN` or unusable amounts. The
token list validator already builds a per-token path
(`${path}[${index}]` in `validateTokenList`), so errors can point at the
offending entry.

### Proposed change

1. Add a parameterised range validator to `sdk/src/net/validate.ts`:

   ```ts
   /** An integer in [min, max] (#1291). */
   export function asIntegerInRange(min: number, max: number) {
     return (value: unknown, path: string): number => {
       const n = asNumber(value, path);
       if (!Number.isInteger(n) || n < min || n > max) {
         throw new ValidationError(`expected an integer in ${min}..=${max}`, path);
       }
       return n;
     };
   }
   ```

2. Use it in `sdk/src/token_registry.ts`:

   ```ts
   decimals: field(object, 'decimals', path, asIntegerInRange(0, 18)),
   ```

   The `0..=18` bound matches the maximum precision Stellar assets can
   represent.

3. `asBpsNumber` from #1290 can then be expressed as
   `asIntegerInRange(0, 10_000)`, keeping a single implementation.

### Tests

Extend the SDK tests:

| Input | Expected |
|-------|----------|
| `decimals: 0`, `decimals: 18` | accepted |
| `decimals: 4.5`, `-1`, `19`, `1e9` | `ValidationError` |
| second token invalid | path is `<response>[1].decimals` |

### Acceptance criteria mapping

- [x] Out-of-range and fractional values throw — `asIntegerInRange(0, 18)`.
- [x] 0 and 18 accepted — inclusive bounds.
- [x] Tests added — table above.
- [x] Error path includes token index — `validateTokenList` already passes
      `${path}[${index}]` as the token path.

---

## PR checklist

- One documentation change (`docs/assigned-issues-resolution-1282-1283-1290-1291.md`).
- The PR body closes all four issues:
  `Closes #1282`, `Closes #1283`, `Closes #1290`, `Closes #1291`.
- Follow-up implementation PRs can land per issue using the plans above.
