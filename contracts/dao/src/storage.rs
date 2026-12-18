//! Persistent storage helpers for the DAO contract.

use soroban_sdk::{Address, BytesN, Env, Map, Vec};

const PROPOSAL_COUNT_KEY: &[u8] = b"PC";
const TOKEN_BALANCES: &[u8] = b"TB";

pub struct Proposal {
    pub id: BytesN<32>,
    pub creator: Address,
    pub voting_start: u64,
    pub voting_end: u64,
    pub snapshot_taken: bool,
    pub yes_weight: u128,
    pub no_weight: u128,
    pub status: ProposalStatus,
    pub snapshot: Map<Address, u128>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProposalStatus {
    Open,
    Executed,
}

pub fn read_proposal_count(env: &Env) -> u32 {
    env.storage().get(PROPOSAL_COUNT_KEY).unwrap_or(0)
}

pub fn write_proposal_count(env: &Env, count: u32) {
    env.storage().set(PROPOSAL_COUNT_KEY, count);
}

fn proposal_key(id: &BytesN<32>) -> Vec<u8> {
    let mut key = Vec::with_capacity(33);
    key.push(b'P');
    key.extend_from_slice(id.as_ref());
    key
}

pub fn read_proposal(env: &Env, id: &BytesN<32>) -> Option<Proposal> {
    env.storage().get(proposal_key(id))
}

pub fn write_proposal(env: &Env, id: &BytesN<32>, proposal: &Proposal) {
    env.storage().set(proposal_key(id), proposal);
}

/// Read a token balance for testing purposes. In production this would be
/// read from an external token contract; here it is a storage-backed balance
/// that tests can set to model flash-loan scenarios.
pub fn read_token_balance(env: &Env, voter: &Address) -> u128 {
    env.storage().get(TOKEN_BALANCES).and_then(|m: Map<Address, u128>| m.get(voter)).unwrap_or(0)
}

pub fn write_token_balance(env: &Env, voter: &Address, balance: u128) {
    let mut m: Map<Address, u128> = env.storage().get(TOKEN_BALANCES).unwrap_or(Map::new(&env));
    m.set(voter.clone(), balance);
    env.storage().set(TOKEN_BALANCES, m);
}
