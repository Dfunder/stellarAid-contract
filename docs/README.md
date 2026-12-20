# Documentation

Index of StellarAid project documentation, grouped by topic. For the contribution workflow see [CONTRIBUTING.md](../CONTRIBUTING.md).

## Setup and environment

- [Developer environment](DEVELOPER_ENVIRONMENT.md) — toolchain, targets and local setup.
- [Environment reference](ENV_REFERENCE.md) — environment variables used by scripts and the SDK.
- [Token setup](TOKEN_SETUP.md) — preparing test assets and tokens.
- [Benchmarking](BENCHMARKING.md) — how to measure contract cost.

## Contracts

- [Contract specification](CONTRACTS.md) — contract interfaces, events, and errors.
- [Architecture](architecture.md) — how the contracts and services fit together.
- [Storage](STORAGE.md) — storage layout and keys.
- [Events](EVENTS.md) and [event schemas](event_schemas.md) — emitted events and payload shapes.
- [Versioning](VERSIONING.md) — contract and storage-schema versioning.
- [Workspace status](WORKSPACE_STATUS.md) and [top-level crate disposition](CONTRACTS_TOP_LEVEL_DISPOSITION.md) — which crates are built and why.
- [Donation contract decision](DONATION_CONTRACT_DECISION.md).
- [SDK packages](SDK_PACKAGES.md) — `sdk/` vs `sdk/bindings/` responsibilities and commands.

## Security

- [Security hardening notes](SECURITY_HARDENING_NOTES.md).
- [Dispute arbiter hardening](DISPUTE_ARBITER_HARDENING.md).
- [Security policy for contributors](../CONTRIBUTING.md#local-security-and-tooling-prerequisites) — local audit and lint tooling.

## Deployment and CI

- [Deployment](DEPLOYMENT.md) — testnet and mainnet deployment steps.
- [WASM size budget](WASM_SIZE_BUDGET.md) — size limits enforced in CI.
- [CI baseline](CI_BASELINE.md) and [compile issues status](COMPILE_ISSUES_STATUS.md).

## Architecture decision records

- [ADR-0006: Structured event emission for off-chain indexing](ADRs/0006-event-driven-architecture.md)

## Audits

There are no audit reports in this folder yet. Hardening notes live under [Security](#security).
