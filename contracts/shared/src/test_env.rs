//! Shared test support.
//!
//! SDK 21 requires every storage and event access to run inside a registered
//! contract, so shared-module tests wrap their bodies in `with_host`. The
//! instance TTL is extended up front so ledger-advance tests do not read an
//! archived instance entry.

#[cfg(test)]
use soroban_sdk::{contract, contractimpl, Address, Env};

#[cfg(test)]
#[contract]
pub struct Host;

#[cfg(test)]
#[contractimpl]
impl Host {
    pub fn nop(_env: Env) {}
}

/// Run `f` with `env` scoped to a freshly registered host contract.
#[cfg(test)]
pub fn with_host<F>(f: F)
where
    F: FnOnce(&Env, &Address),
{
    let env = Env::default();
    let id = env.register_contract(None, Host);
    env.as_contract(&id, || {
        env.storage().instance().extend_ttl(10_000_000, 10_000_000);
        f(&env, &id);
    });
}
