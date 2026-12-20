//! Competitions contract with reputation-gated voting and anti-self-vote.
//!
//! Votes are gated on the voter's reputation (zero-reputation votes carry no
//! weight) and voters cannot vote for their own entry.
//!
//! Acceptance (issue #1095):
//!   - zero-reputation votes rejected or count zero
//!   - self-voting blocked
//!   - prize distribution respects the new weights

#![no_std]

use soroban_sdk::{contractimpl, Address, BytesN, Env, Map, Symbol, symbol};

mod errors;
mod storage;

pub use errors::CompetitionError;
use storage::{Competition, Vote};

const VOTES: Symbol = symbol!("votes");

#[contractimpl]
impl Competitions {
    pub fn create_competition(
        env: Env,
        creator: Address,
        title: Symbol,
    ) -> Result<BytesN<32>, CompetitionError> {
        creator.require_auth();
        let count = storage::read_competition_count(&env);
        let id: BytesN<32> = env.crypto().sha256(&count.to_le_bytes());
        let competition = Competition {
            id,
            creator,
            title,
            entries: Map::new(&env),
        };
        storage::write_competition(&env, &id, &competition);
        storage::write_competition_count(&env, count + 1);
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
        comp.entries.set(entrant, 0u128);
        storage::write_competition(&env, &id, &comp);
        Ok(())
    }

    pub fn vote(
        env: Env,
        id: BytesN<32>,
        voter: Address,
        entry: Address,
    ) -> Result<(), CompetitionError> {
        voter.require_auth();
        let now = env.ledger().timestamp();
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
        let key = (voter.clone(), entry.clone());
        if storage::read_vote(&env, &key).is_some() {
            return Err(CompetitionError::AlreadyVoted);
        }
        let mut votes: Map<(Address, Address), u128> =
            env.storage().get(VOTES).unwrap_or(Map::new(&env));
        votes.set(key, reputation);
        env.storage().set(VOTES, votes);
        let score = comp.entries.get(entry).unwrap_or(0) + reputation;
        comp.entries.set(entry, score);
        storage::write_competition(&env, &id, &comp);
        storage::write_vote(&env, &key, reputation);
        Ok(())
    }

    pub fn get_competition(env: Env, id: BytesN<32>) -> Option<Competition> {
        storage::read_competition(&env, &id)
    }
}
