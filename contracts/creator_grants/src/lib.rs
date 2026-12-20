//! Creator Grants contract.
//!
//! Lifecycle:
//!   1. `initialize` sets the admin.
//!   2. `create_grant` lets a creator open a grant with a deadline (TTL).
//!   3. `award_grant` (admin only, before the deadline) awards it to a recipient.
//!   4. `claim_grant` (recipient, after award, before the deadline) claims the funds.
//!   5. `expire_grant` (anyone, after the deadline) marks an unawarded grant expired.
//!
//! All failure paths return typed `GrantError` results (no panics/unwraps), and
//! every grant carries a `deadline` so funds are not locked indefinitely
//! (TTL discipline).
//!
//! Promotes the orphan creator-grants logic into a real workspace contract
//! (issue #1110).

#![no_std]

use soroban_sdk::{contractimpl, Address, BytesN, Env, Symbol, symbol};

mod errors;
mod storage;
mod test;

pub use errors::GrantError;
use storage::{Grant, GrantStatus};

const ADMIN: Symbol = symbol!("ADMIN");
const GRANT_COUNT: Symbol = symbol!("GRANT_COUNT");

#[contractimpl]
impl CreatorGrants {
    pub fn initialize(env: Env, admin: Address) -> Result<(), GrantError> {
        admin.require_auth();
        if storage::read_admin(&env).is_some() {
            return Err(GrantError::AlreadyInitialized);
        }
        storage::write_admin(&env, &admin);
        storage::write_grant_count(&env, 0);
        Ok(())
    }

    pub fn create_grant(
        env: Env,
        creator: Address,
        title: Symbol,
        description: Symbol,
        amount: i128,
        deadline: u64,
    ) -> Result<BytesN<32>, GrantError> {
        creator.require_auth();
        if amount <= 0 {
            return Err(GrantError::InvalidAmount);
        }
        let now = env.ledger().timestamp();
        if deadline <= now {
            return Err(GrantError::DeadlinePassed);
        }

        let count = storage::read_grant_count(&env);
        let id: BytesN<32> = env.crypto().sha256(&count.to_le_bytes());
        let grant = Grant {
            id,
            creator: creator.clone(),
            title,
            description,
            amount,
            token: Address::native(&env),
            status: GrantStatus::Open,
            created_at: now,
            deadline,
            awarded_to: None,
            awarded_at: None,
        };
        storage::write_grant(&env, &id, &grant);
        storage::write_grant_count(&env, count + 1);
        Ok(id)
    }

    pub fn award_grant(
        env: Env,
        admin: Address,
        id: BytesN<32>,
        recipient: Address,
    ) -> Result<(), GrantError> {
        admin.require_auth();
        let expected_admin = storage::read_admin(&env).ok_or(GrantError::NotInitialized)?;
        if admin != expected_admin {
            return Err(GrantError::Unauthorized);
        }

        let now = env.ledger().timestamp();
        let mut grant = storage::read_grant(&env, &id).ok_or(GrantError::NotFound)?;
        if grant.status != GrantStatus::Open {
            return Err(GrantError::NotOpen);
        }
        if now >= grant.deadline {
            grant.status = GrantStatus::Expired;
            storage::write_grant(&env, &id, &grant);
            return Err(GrantError::Expired);
        }

        grant.status = GrantStatus::Awarded;
        grant.awarded_to = Some(recipient.clone());
        grant.awarded_at = Some(now);
        storage::write_grant(&env, &id, &grant);
        Ok(())
    }

    pub fn claim_grant(
        env: Env,
        recipient: Address,
        id: BytesN<32>,
    ) -> Result<(), GrantError> {
        recipient.require_auth();
        let now = env.ledger().timestamp();
        let mut grant = storage::read_grant(&env, &id).ok_or(GrantError::NotFound)?;
        let awarded_to = grant
            .awarded_to
            .clone()
            .ok_or(GrantError::NotAwarded)?;
        if awarded_to != recipient {
            return Err(GrantError::Unauthorized);
        }
        if grant.status != GrantStatus::Awarded {
            return Err(GrantError::NotAwarded);
        }
        if now >= grant.deadline {
            grant.status = GrantStatus::Expired;
            storage::write_grant(&env, &id, &grant);
            return Err(GrantError::Expired);
        }

        grant.status = GrantStatus::Claimed;
        storage::write_grant(&env, &id, &grant);
        Ok(())
    }

    pub fn expire_grant(env: Env, id: BytesN<32>) -> Result<(), GrantError> {
        let now = env.ledger().timestamp();
        let mut grant = storage::read_grant(&env, &id).ok_or(GrantError::NotFound)?;
        if grant.status != GrantStatus::Open {
            return Err(GrantError::NotOpen);
        }
        if now < grant.deadline {
            return Err(GrantError::NotExpired);
        }
        grant.status = GrantStatus::Expired;
        storage::write_grant(&env, &id, &grant);
        Ok(())
    }

    pub fn get_grant(env: Env, id: BytesN<32>) -> Option<Grant> {
        storage::read_grant(&env, &id)
    }

    pub fn admin(env: Env) -> Option<Address> {
        storage::read_admin(&env)
    }
}
