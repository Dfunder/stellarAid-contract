//! Persistent storage helpers for the competitions contract.

use soroban_sdk::{contracttype, Address, BytesN, Env, Map, Symbol};

/// Maximum number of entrants one competition can hold.
///
/// The entrant map is stored as one persistent record, so its size grows with
/// every join. Capping it keeps the record bounded and rent predictable.
pub const MAX_ENTRANTS: u32 = 100;

/// Persistent entries are extended to this many ledgers from the current one.
///
/// 2,000,000 ledgers is more than 90 days at 5 seconds per ledger (1,555,200)
/// and at 6 seconds per ledger (1,296,000).
pub const PERSISTENT_TTL_LEDGERS: u32 = 2_000_000;

/// Renew an entry when less than this many ledgers remain.
pub const PERSISTENT_TTL_THRESHOLD: u32 = 100_000;

#[contracttype]
pub enum DataKey {
    CompetitionCount,
    Competition(BytesN<32>),
    Reputations,
    Vote(Address, Address),
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Competition {
    pub id: BytesN<32>,
    pub creator: Address,
    pub title: Symbol,
    pub entries: Map<Address, u128>,
}

/// Bump the contract instance TTL so calls remain possible across long gaps.
pub fn extend_instance_ttl(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(PERSISTENT_TTL_THRESHOLD, PERSISTENT_TTL_LEDGERS);
}

fn extend_ttl(env: &Env, key: &DataKey) {
    if env.storage().persistent().has(key) {
        env.storage()
            .persistent()
            .extend_ttl(key, PERSISTENT_TTL_THRESHOLD, PERSISTENT_TTL_LEDGERS);
    }
}

pub fn read_competition_count(env: &Env) -> u32 {
    let key = DataKey::CompetitionCount;
    let count = env.storage().persistent().get(&key).unwrap_or(0);
    extend_ttl(env, &key);
    count
}

pub fn write_competition_count(env: &Env, count: u32) {
    let key = DataKey::CompetitionCount;
    env.storage().persistent().set(&key, &count);
    extend_ttl(env, &key);
}

pub fn read_competition(env: &Env, id: &BytesN<32>) -> Option<Competition> {
    let key = DataKey::Competition(id.clone());
    let competition = env.storage().persistent().get(&key);
    extend_ttl(env, &key);
    competition
}

pub fn write_competition(env: &Env, id: &BytesN<32>, competition: &Competition) {
    let key = DataKey::Competition(id.clone());
    env.storage().persistent().set(&key, competition);
    extend_ttl(env, &key);
}

pub fn read_reputation(env: &Env, voter: &Address) -> u128 {
    let key = DataKey::Reputations;
    let map: Option<Map<Address, u128>> = env.storage().persistent().get(&key);
    extend_ttl(env, &key);
    map.and_then(|m| m.get(voter.clone())).unwrap_or(0)
}

pub fn write_reputation(env: &Env, voter: &Address, reputation: u128) {
    let key = DataKey::Reputations;
    let mut map: Map<Address, u128> = env
        .storage()
        .persistent()
        .get(&key)
        .unwrap_or_else(|| Map::new(env));
    map.set(voter.clone(), reputation);
    env.storage().persistent().set(&key, &map);
    extend_ttl(env, &key);
}

pub fn read_vote(env: &Env, voter: &Address, entry: &Address) -> Option<u128> {
    let key = DataKey::Vote(voter.clone(), entry.clone());
    let vote = env.storage().persistent().get(&key);
    extend_ttl(env, &key);
    vote
}

pub fn write_vote(env: &Env, voter: &Address, entry: &Address, weight: u128) {
    let key = DataKey::Vote(voter.clone(), entry.clone());
    env.storage().persistent().set(&key, &weight);
    extend_ttl(env, &key);
}
