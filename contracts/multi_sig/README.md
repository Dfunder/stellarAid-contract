# Multi-sig contract

M-of-N approval for sensitive StellarAid actions (for example releasing escrow funds).

## Configuration

`initialize(admin)` runs once. The admin then calls
`configure(admin, signers, threshold, expiry_ledgers)`, which replaces the whole set at once.

| Rule | Error |
|---|---|
| 1 to 10 signers (`MAX_SIGNERS`), no duplicates | `InvalidSigners` |
| `threshold` between 2 (`MIN_THRESHOLD`) and the number of signers | `InvalidThreshold` |
| `expiry_ledgers` between 1 and 120,960 (`MAX_EXPIRY_LEDGERS`) | `InvalidExpiry` |
| Caller must be the stored admin | `Unauthorized` |

## Approval flow

1. **Open** - `open_proposal(creator, proposal_id, action)` creates a `Pending` proposal that
   expires at `created_ledger + expiry_ledgers`. Empty actions and reused ids are rejected.
2. **Approve** - each signer calls `approve(proposal_id, signer)`. The signer's own auth is
   the signature. Non-signers get `NotASigner`; a second approval from the same signer gets
   `DuplicateSigner` and is not counted.
3. **Finalize** - `finalize(proposal_id, executor)` marks the proposal `Approved` once
   `signature_count >= threshold`, otherwise returns `ThresholdNotMet` and leaves it open.

## Expiry

- At or after the expiry ledger, `approve` and `finalize` fail with `ProposalExpired`.
- `expire_proposal` closes an elapsed proposal as `Expired`; before the deadline it returns
  `NotExpired`. Expired proposals are terminal and are never approved later.
- Approvals are kept for audit after expiry.

## Statuses

`Pending -> Approved` or `Pending -> Expired`. Acting on a closed proposal returns `ProposalClosed`.

## Reads

`get_config`, `is_signer`, `get_proposal`, `has_approved`, `get_signature_count`,
`is_expired`, `ledgers_until_expiry`, `is_approved`, `get_proposal_count`.

## Admin rotation

Two-step: `transfer_admin` -> `accept_admin` by the new admin; `cancel_admin_transfer` aborts it.
