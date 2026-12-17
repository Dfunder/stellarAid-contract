# Escrow contract

Escrow is the workspace's most complex contract: it locks USDC for a commission,
runs the release/refund/dispute/expiry state machine over the locked funds, and
coordinates an atomic escrow→commission migration with the commission agreement
contract.

Architecture references:

- [ADR-0002 — escrow architecture and state machine](../../docs/ADRs/0002-escrow-architecture-and-state-machine.md)
- [ADR-0007 — storage data model and TTL management](../../docs/ADRs/0007-storage-data-model-and-ttl-management.md)
- [Contract inventory](../../docs/CONTRACTS.md)
- [Event schemas](../../docs/EVENTS.md)

## Lifecycle

An escrow record is created in `Locked` state by `create_escrow`, which pulls
the fee basis points, the USDC token address and (for later settlement paths)
the admin and platform wallet from the platform config contract. Every mutating
entry point follows checks → effects → interactions ordering, runs under a
re-entrancy guard, and publishes a domain event.

| Entry point | From states | To state | Funds movement |
| --- | --- | --- | --- |
| `create_escrow` | none | `Locked` | client → contract |
| `release_payment` | `Locked` | `Released` | artist payout, platform fee |
| `partial_release` | `Locked`, `PartiallyReleased` | `PartiallyReleased` or `Released` | artist payout, platform fee |
| `auto_release_on_deadline` | `Locked`, `PartiallyReleased` | `Released` | artist payout, platform fee |
| `refund_client` | `Locked`, `Disputed` | `Refunded` | full amount back to client |
| `open_dispute` | `Locked` | `Disputed` | none; extends the record TTL |
| `expire_escrow` | `Locked` | `Expired` | none |
| `cancel_escrow` | `Locked`, `Disputed`, `PartiallyReleased` | `Cancelled` | artist share and client refund |

Settlement splits are overflow-safe (`fee = amount * fee_bps / 10_000`), the
platform fee is charged only on the artist's share, and cancellation splits must
account for the escrowed total exactly so no dust can be stranded.

State-transition and balance invariants are enforced in
[`src/invariants.rs`](src/invariants.rs) and validated by the dedicated test
modules in [`src/invariant_tests.rs`](src/invariant_tests.rs) and
[`src/tests.rs`](src/tests.rs).

## Atomic escrow-to-commission flow

The begin/confirm/finalize/rollback marker flow in
[`src/cross_contract.rs`](src/cross_contract.rs) coordinates a fund migration
with the commission agreement contract across transactions:

1. `begin_atomic_commit` opens an `InProgress` marker for a funded escrow.
2. Each participant calls `confirm_atomic_step` to record readiness.
3. `finalize_atomic_commit` or the single-transaction
   `atomic_escrow_to_commission` moves the escrowed balance and marks the flow
   `Settled`.
4. `rollback_atomic_commit` abandons the flow before any funds move; an
   `InProgress` marker that outlives its bounded lifetime resolves to
   `RolledBack` on the next read.

## Admin controls

The escrow admin is stored once by `initialize` and gates every operator
surface. Admin-gated entry points reject any other caller with
`EscrowError::Unauthorized`:

- `pause` / `unpause` — set or clear the pause flag. While paused,
  `create_escrow` and `refund_client` reject calls with
  `EscrowError::ContractPaused` before any state or funds change.
- `transfer_admin` / `accept_admin` / `cancel_admin_transfer` — two-step admin
  key rotation; only the proposed successor can complete the handover.
- `halt` / `resume` / `set_circuit_breaker_config` — circuit-breaker controls
  that block all mutating entry points while tripped.
- `set_dispute_ttl_ledgers` — configure the dispute-period TTL window (see
  below). The admin is resolved from the platform config contract, so the
  platform admin and the escrow operator identity stay in sync.

Pause gating and the dispute-TTL configuration paths are regression-tested in
[`src/pause_tests.rs`](src/pause_tests.rs) and
[`src/dispute_ttl_tests.rs`](src/dispute_ttl_tests.rs).

## Storage and TTL notes

Records live in persistent storage keyed by commission id; configuration flags
(the pause flag, admin, pending admin, re-entrancy lock, dispute TTL) live in
instance storage.

- Escrow records are renewed with `ESCROW_TTL_LEDGERS` (432,000 ledgers,
  roughly 30 days at 6s per ledger) on create and on release paths.
- A disputed record is renewed with the configurable dispute-period TTL
  instead, so arbitration cannot race record expiration. The default (864,000
  ledgers) is sourced from `shared::dispute` so the dispute arbiter and the
  escrow agree on the deadline; updates must be at least `ESCROW_TTL_LEDGERS`
  and are rejected with `EscrowError::InvalidTtl` otherwise.
- Atomic commit markers carry their own TTL window, renewed on every read of the
  refreshed path and on every write, so a multi-transaction commit sequence
  cannot expire mid-flight.

The storage-layer TTL helpers, including the atomic-marker refresh and the
missing-marker-safe extend path, are covered by
[`src/storage_edge_tests.rs`](src/storage_edge_tests.rs).

## Error surface

Typed errors are defined in [`src/errors.rs`](src/errors.rs). The
machine-readable suggestion symbols returned alongside them are exercised by
[`src/integration_tests.rs`](src/integration_tests.rs).

## Running the tests

From the repository root:

```sh
cargo test -p escrow
```

The full workspace gate (`cargo fmt --all`, `cargo clippy --workspace
--all-targets -- -D warnings`, `cargo test --workspace`) mirrors what CI runs;
see the root [CONTRIBUTING.md](../../CONTRIBUTING.md) for the local commands.
