//! Competitions contract with reputation-gated voting and anti-self-vote.
//!
//! Votes are gated on the voter's reputation (zero-reputation votes carry no
//! weight) and voters cannot vote for their own entry.
//!
//! Acceptance (issue #1095):
//!   - zero-reputation votes rejected or count zero
//!   - self-voting blocked
//!   - prize distribution respects the new weights
//!
//! Issue #1116 adds a hard cap on the entrant list and TTL bumps on every
//! competition write.

#![no_std]

use soroban_sdk::{contract, contractimpl, Address, Bytes, BytesN, Env, Map, Symbol};

mod errors;
mod storage;

#[cfg(test)]
mod test;

pub use errors::CompetitionError;
use storage::{Competition, MAX_ENTRANTS};

#[contract]
pub struct Competitions;

#[contractimpl]
impl Competitions {
    pub fn create_competition(
        env: Env,
        creator: Address,
        title: Symbol,
    ) -> Result<BytesN<32>, CompetitionError> {
        creator.require_auth();
        let count = storage::read_competition_count(&env);
        let preimage = Bytes::from_array(&env, &count.to_le_bytes());
        let id: BytesN<32> = env.crypto().sha256(&preimage).into();
        let competition = Competition {
            id: id.clone(),
            creator,
            title,
            entries: Map::new(&env),
        };
        storage::write_competition(&env, &id, &competition);
        storage::write_competition_count(&env, count + 1);
        storage::extend_instance_ttl(&env);
        Ok(id)
    }

    pub fn enter_competition(
        env: Env,
        id: BytesN<32>,
        entrant: Address,
    ) -> Result<(), CompetitionError> {
        entrant.require_auth();
        let mut comp = storage::read_competition(&env, &id).ok_or(CompetitionError::NotFound)?;
        if comp.entries.contains_key(entrant.clone()) {
            return Err(CompetitionError::AlreadyEntered);
        }
        if comp.entries.len() >= MAX_ENTRANTS {
            return Err(CompetitionError::EntrantLimitReached);
        }
        comp.entries.set(entrant, 0u128);
        storage::write_competition(&env, &id, &comp);
        storage::extend_instance_ttl(&env);
        Ok(())
    }

    pub fn vote(
        env: Env,
        id: BytesN<32>,
        voter: Address,
        entry: Address,
    ) -> Result<(), CompetitionError> {
        voter.require_auth();
        let mut comp = storage::read_competition(&env, &id).ok_or(CompetitionError::NotFound)?;
        // Anti-self-vote: a voter cannot vote for their own entry.
        if entry == voter {
            return Err(CompetitionError::SelfVote);
        }
        // The entry must exist.
        if !comp.entries.contains_key(entry.clone()) {
            return Err(CompetitionError::NoSuchEntry);
        }
        // Reputation-gated: zero-reputation votes count zero.
        let reputation = storage::read_reputation(&env, &voter);
        if reputation == 0 {
            return Err(CompetitionError::ZeroReputation);
        }
        if storage::read_vote(&env, &voter, &entry).is_some() {
            return Err(CompetitionError::AlreadyVoted);
        }
        let score = comp
            .entries
            .get(entry.clone())
            .unwrap_or(0)
            .saturating_add(reputation);
        comp.entries.set(entry.clone(), score);
        storage::write_competition(&env, &id, &comp);
        storage::write_vote(&env, &voter, &entry, reputation);
        storage::extend_instance_ttl(&env);
        Ok(())
    }

    pub fn get_competition(env: Env, id: BytesN<32>) -> Option<Competition> {
        storage::read_competition(&env, &id)
    }

    pub fn max_entrants(_env: Env) -> u32 {
        MAX_ENTRANTS
    }
}
