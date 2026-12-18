# Resolution plan: assigned verification, multi-sig and rollout issues

This document resolves the four open issues assigned to `davidsoniaudin2-oss`:

| Issue | Title | Area |
| --- | --- | --- |
| [#1281](https://github.com/Dfunder/stellarAid-contract/issues/1281) | Make verification badge checks honor portfolio staleness | `contracts/verification` |
| [#1284](https://github.com/Dfunder/stellarAid-contract/issues/1284) | Use checked addition for next portfolio update ledger | `contracts/verification` |
| [#1285](https://github.com/Dfunder/stellarAid-contract/issues/1285) | Use checked increment for the multi_sig proposal count | `contracts/multi_sig` |
| [#1286](https://github.com/Dfunder/stellarAid-contract/issues/1286) | Reject identical canary and stable addresses | `contracts/shared` |

Each section states the root cause, the exact change to make, the tests to add,
and how every acceptance criterion is met.

---

## #1281 — Badge checks must honor portfolio staleness

**Location:** `contracts/verification/src/lib.rs` (`is_badge_active`, `badge_is_active`, `flag_update_required` docs, `is_verified`).

**Root cause.** `flag_update_required` is documented as moving a stale
portfolio to `UpdateRequired` "so downstream badge checks stop passing", but
`is_badge_active` only consults `Badge.status` and `Badge.expires_ledger` via
`badge_is_active`. A `PortfolioVerified` badge therefore stays active forever,
even after `next_update_ledger` has passed or the portfolio was flagged
`UpdateRequired`. `is_verified` already derives freshness with `is_stale`, but
the badge path does not reuse it.

**Change.**

```rust
pub fn is_badge_active(env: Env, artist: Address, badge_type: BadgeType) -> bool {
    let Some(badge) = load_badge(&env, &artist, badge_type) else {
        return false;
    };
    if !badge_is_active(&env, &badge) {
        return false;
    }
    // A portfolio-backed badge is only as fresh as the portfolio behind it.
    if badge_type == BadgeType::PortfolioVerified {
        return match load_portfolio(&env, &artist) {
            Ok(portfolio) => {
                portfolio.status == PortfolioStatus::Verified && !is_stale(&env, &portfolio)
            }
            Err(_) => false,
        };
    }
    true
}
```

All other badge types keep the current behaviour (`IdVerified`, `TopRated`,
`ProfessionalCertified` are attested by a reviewer and are not tied to the
portfolio). Optionally `badge_is_active` can stay as the pure badge-record
check; the portfolio gate lives in the entry point so the helper keeps its
single responsibility.

**Tests** (in `contracts/verification/src/test.rs`):

1. Issue a `PortfolioVerified` badge, pass `next_update_ledger`, assert
   `is_badge_active` is `false`.
2. Set the portfolio to `UpdateRequired` (via `flag_update_required`) and
   assert the badge is inactive.
3. Re-review the portfolio successfully and assert the badge is active again.
4. Issue an `IdVerified` badge and assert it is unaffected by a stale
   portfolio.

**Acceptance criteria:** all four are covered by the gate above
(`is_stale` for the deadline, the `Verified` status check for
`UpdateRequired`, the re-review test, and the badge-type guard).

---

## #1284 — Checked addition for `next_update_ledger`

**Location:** `contracts/verification/src/lib.rs:365` (`review_portfolio`), setter at `:658` (`set_update_interval`).

**Root cause.** `next_update_ledger` is computed with plain `+` from an
admin-configurable interval. An extreme `update_interval` overflows and aborts
the approval with an opaque host error instead of a typed
`VerificationError`.

**Change.**

```rust
portfolio.next_update_ledger = ledger
    .checked_add(get_u32(&env, &DataKey::UpdateInterval))
    .ok_or(VerificationError::InvalidInterval)?;
```

Because the error is returned before `save_portfolio`, the portfolio is left
untouched (atomicity is inherited from the existing early-return style).

Also bound the setter so an absurd interval cannot be stored in the first
place:

```rust
/// Longest accepted portfolio refresh interval, in ledgers (~1 year at 5s).
pub const MAX_UPDATE_INTERVAL: u32 = 5_000_000;

pub fn set_update_interval(env: Env, update_interval: u32) -> Result<(), VerificationError> {
    require_admin(&env)?;
    if update_interval == 0 || update_interval > MAX_UPDATE_INTERVAL {
        return Err(VerificationError::InvalidInterval);
    }
    env.storage()
        .instance()
        .set(&DataKey::UpdateInterval, &update_interval);
    Ok(())
}
```

**Tests:**

1. Initialise with a huge interval (or write `DataKey::UpdateInterval`
   directly), review a portfolio at a ledger near `u32::MAX`, and assert the
   call returns `InvalidInterval` and the portfolio record is unchanged.
2. `set_update_interval` rejects `0` and `MAX_UPDATE_INTERVAL + 1`, and
   accepts `MAX_UPDATE_INTERVAL`.

**Acceptance criteria:** overflow returns a typed error with unchanged state;
the setter rejects absurd values; both paths are tested.

---

## #1285 — Checked increment for the multi-sig proposal count

**Location:** `contracts/multi_sig/src/lib.rs:264-271` (`open_proposal`); compare `approve` at `:312-315` and expiry at `:258-260`.

**Root cause.** `open_proposal` writes `count + 1` with unchecked `u32`
addition while the rest of the crate uses `checked_add` with typed errors. On
overflow the host aborts opaquely, and because the proposal is saved first,
the failure mode is inconsistent with the crate's atomic-effects policy.

**Change.** Add a typed variant to `MultiSigError`
(`contracts/multi_sig/src/errors.rs`):

```rust
/// The proposal counter reached `u32::MAX`; no further proposals can be opened.
ProposalCountOverflow = 16,
```

and compute the new count before saving anything:

```rust
let count: u32 = env
    .storage()
    .instance()
    .get(&DataKey::ProposalCount)
    .unwrap_or(0u32);
let next_count = count
    .checked_add(1)
    .ok_or(MultiSigError::ProposalCountOverflow)?;

save_proposal(&env, &proposal);
env.storage()
    .instance()
    .set(&DataKey::ProposalCount, &next_count);
```

Add the `Display` arm and a `get_suggestion` arm (e.g. `symbol_short!("CNT_MAX")`),
and pin `ProposalCountOverflow as u32 == 16` in
`contracts/multi_sig/src/test.rs::error_codes_are_stable`.

**Tests:**

1. Seed `DataKey::ProposalCount = u32::MAX`, call `open_proposal`, assert
   `ProposalCountOverflow` and that no `Proposal(proposal_id)` entry was
   saved.
2. A normal `open_proposal` still increments the counter by one.

**Acceptance criteria:** the max-count case returns a typed error with no
proposal saved, and normal increments are unchanged.

---

## #1286 — Reject identical canary and stable addresses

**Location:** `contracts/shared/src/rollout.rs:287-300` (`set_canary_deployment`); `RolloutError` at `:79-93`.

**Root cause.** `set_canary_deployment` validates `canary_bps` but not the
addresses. With `canary == stable`, 100% of traffic goes to the same contract
while the phase still reports `Canary`, making rollout state meaningless and
defeating rollback.

**Change.** Add a variant to `RolloutError`:

```rust
/// The canary and stable addresses are identical, so the split is meaningless.
InvalidCanaryDeployment = 5,
```

and validate before writing any state, mirroring `set_flag_cap`:

```rust
if canary == stable {
    panic_with_error!(env, RolloutError::InvalidCanaryDeployment);
}
if canary_bps > BPS_DENOM {
    panic_with_error!(env, RolloutError::InvalidCanaryBps);
}
```

Add the `Display` arm and a `get_suggestion` arm (e.g. `symbol_short!("SAME_ADDR")`),
and pin the discriminant in `rollout.rs::tests::error_codes_are_stable`.

**Tests** (in `rollout.rs::tests`):

1. `set_canary_deployment(env, a.clone(), a, 5_000)` is rejected and leaves
   the previous rollout state unchanged.
2. Distinct addresses are accepted, persist the state, and publish the
   `canary` event.

**Acceptance criteria:** equal addresses rejected; distinct addresses
accepted with the event; unit test added; error code pinned.
