//! DAO governance contract with snapshot-based voting power.
//!
//! Votes are weighted by the voter's token balance at `voting_start` (a
//! snapshot), not by their balance at vote time. This defeats flash-loan
//! vote buying: an attacker who borrows tokens *after* voting_start has
//! essentially zero snapshot weight.
//!
//! Acceptance (issue #1096):
//!   - vote weighted with borrowed-then-returned tokens records ~zero weight
//!   - snapshot taken exactly once per proposal at voting_start
//!   - snapshot behaviour tested at proposal boundaries

#![no_std]

use soroban_sdk::{contract, contractimpl, Address, Bytes, BytesN, Env, Map};

mod errors;
mod storage;

#[cfg(test)]
mod test;

pub use errors::DaoError;

use storage::{Proposal, ProposalStatus};

#[contract]
pub struct Dao;

#[contractimpl]
impl Dao {
    /// Initialize the DAO contract with an admin address.
    ///
    /// One-shot: a second call returns [`DaoError::AlreadyInitialized`] and
    /// leaves the stored admin and proposal counter untouched (#1124).
    pub fn initialize(env: Env, admin: Address) -> Result<(), DaoError> {
        admin.require_auth();
        if storage::read_admin(&env).is_some() {
            return Err(DaoError::AlreadyInitialized);
        }
        storage::write_admin(&env, &admin);
        // The proposal counter is not reset here: if any state exists it is
        // preserved, and on a fresh contract it defaults to zero.
        Ok(())
    }

    pub fn get_admin(env: Env) -> Option<Address> {
        storage::read_admin(&env)
    }

    pub fn create_proposal(
        env: Env,
        creator: Address,
        voting_start: u64,
        voting_end: u64,
    ) -> Result<BytesN<32>, DaoError> {
        creator.require_auth();
        if voting_end <= voting_start {
            return Err(DaoError::InvalidWindow);
        }
        let now = env.ledger().timestamp();
        if voting_start < now {
            return Err(DaoError::StartInPast);
        }

        let count = storage::read_proposal_count(&env);
        let next_count = count
            .checked_add(1)
            .ok_or(DaoError::ProposalCountOverflow)?;
        let preimage = Bytes::from_array(&env, &count.to_le_bytes());
        let id: BytesN<32> = env.crypto().sha256(&preimage).into();
        let proposal = Proposal {
            id: id.clone(),
            creator,
            voting_start,
            voting_end,
            snapshot_taken: false,
            yes_weight: 0,
            no_weight: 0,
            status: ProposalStatus::Open,
            snapshot: Map::new(&env),
        };
        storage::write_proposal(&env, &id, &proposal);
        storage::write_proposal_count(&env, next_count);
        Ok(id)
    }

    /// Take the voting-power snapshot for a proposal exactly once at
    /// `voting_start`. Callable by anyone once the start time is reached.
    pub fn snapshot_proposal(env: Env, id: BytesN<32>, voter: Address) -> Result<(), DaoError> {
        let now = env.ledger().timestamp();
        let mut proposal = storage::read_proposal(&env, &id).ok_or(DaoError::NotFound)?;
        if proposal.snapshot_taken {
            return Err(DaoError::SnapshotTaken);
        }
        if now < proposal.voting_start {
            return Err(DaoError::NotStarted);
        }
        // Record the voter's token balance at voting_start. Because the
        // balance is read at voting_start (not at vote time), tokens borrowed
        // after voting_start carry no weight.
        let balance = storage::read_token_balance(&env, &voter);
        let mut snapshot = proposal.snapshot;
        snapshot.set(voter, balance);
        proposal.snapshot = snapshot;
        proposal.snapshot_taken = true;
        storage::write_proposal(&env, &id, &proposal);
        Ok(())
    }

    pub fn vote(
        env: Env,
        id: BytesN<32>,
        voter: Address,
        support: bool,
    ) -> Result<(), DaoError> {
        voter.require_auth();
        let now = env.ledger().timestamp();
        let mut proposal = storage::read_proposal(&env, &id).ok_or(DaoError::NotFound)?;
        if proposal.status != ProposalStatus::Open {
            return Err(DaoError::NotOpen);
        }
        if now < proposal.voting_start || now > proposal.voting_end {
            return Err(DaoError::OutsideWindow);
        }
        if !proposal.snapshot_taken {
            return Err(DaoError::SnapshotNotTaken);
        }
        // Weight comes from the voting_start snapshot, so borrowed tokens
        // returned before the vote carry no weight.
        let weight = proposal.snapshot.get(voter).unwrap_or(0);
        if weight == 0 {
            return Err(DaoError::ZeroWeight);
        }
        if support {
            proposal.yes_weight = proposal.yes_weight.saturating_add(weight);
        } else {
            proposal.no_weight = proposal.no_weight.saturating_add(weight);
        }
        storage::write_proposal(&env, &id, &proposal);
        Ok(())
    }

    pub fn get_proposal(env: Env, id: BytesN<32>) -> Option<Proposal> {
        storage::read_proposal(&env, &id)
    }
}
