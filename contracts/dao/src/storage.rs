//! Persistent storage helpers for the DAO contract.

use soroban_sdk::{contracttype, Address, BytesN, Env, Map};

const TTL_THRESHOLD: u32 = 100_000;
const TTL_LEDGERS: u32 = 500_000;

#[contracttype]
pub enum DataKey {
    Admin,
    ProposalCount,
    Proposal(BytesN<32>),
    TokenBalances,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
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

#[contracttype]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProposalStatus {
    Open,
    Executed,
}

fn extend_ttl(env: &Env, key: &DataKey) {
    if env.storage().persistent().has(key) {
        env.storage()
            .persistent()
            .extend_ttl(key, TTL_THRESHOLD, TTL_LEDGERS);
    }
}

pub fn read_admin(env: &Env) -> Option<Address> {
    let key = DataKey::Admin;
    let admin = env.storage().persistent().get(&key);
    extend_ttl(env, &key);
    admin
}

pub fn write_admin(env: &Env, admin: &Address) {
    let key = DataKey::Admin;
    env.storage().persistent().set(&key, admin);
    extend_ttl(env, &key);
}

pub fn read_proposal_count(env: &Env) -> u32 {
    let key = DataKey::ProposalCount;
    let count = env.storage().persistent().get(&key).unwrap_or(0);
    extend_ttl(env, &key);
    count
}

pub fn write_proposal_count(env: &Env, count: u32) {
    let key = DataKey::ProposalCount;
    env.storage().persistent().set(&key, &count);
    extend_ttl(env, &key);
}

pub fn read_proposal(env: &Env, id: &BytesN<32>) -> Option<Proposal> {
    let key = DataKey::Proposal(id.clone());
    let proposal = env.storage().persistent().get(&key);
    extend_ttl(env, &key);
    proposal
}

pub fn write_proposal(env: &Env, id: &BytesN<32>, proposal: &Proposal) {
    let key = DataKey::Proposal(id.clone());
    env.storage().persistent().set(&key, proposal);
    extend_ttl(env, &key);
}

/// Read a token balance for testing purposes. In production this would be
/// read from an external token contract; here it is a storage-backed balance
/// that tests can set to model flash-loan scenarios.
pub fn read_token_balance(env: &Env, voter: &Address) -> u128 {
    let key = DataKey::TokenBalances;
    let balances: Option<Map<Address, u128>> = env.storage().persistent().get(&key);
    extend_ttl(env, &key);
    balances.and_then(|m| m.get(voter.clone())).unwrap_or(0)
}

pub fn write_token_balance(env: &Env, voter: &Address, balance: u128) {
    let key = DataKey::TokenBalances;
    let mut m: Map<Address, u128> = env
        .storage()
        .persistent()
        .get(&key)
        .unwrap_or_else(|| Map::new(env));
    m.set(voter.clone(), balance);
    env.storage().persistent().set(&key, &m);
    extend_ttl(env, &key);
}
