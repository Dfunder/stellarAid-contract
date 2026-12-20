//! Persistent storage helpers for the competitions contract.

use soroban_sdk::{Address, BytesN, Env, Map, Vec};

const COMPETITION_COUNT_KEY: &[u8] = b"CC";
const REPUTATIONS: &[u8] = b"RP";

pub struct Competition {
    pub id: BytesN<32>,
    pub creator: Address,
    pub title: soroban_sdk::Symbol,
    pub entries: Map<Address, u128>,
}

pub fn read_competition_count(env: &Env) -> u32 {
    env.storage().get(COMPETITION_COUNT_KEY).unwrap_or(0)
}

pub fn write_competition_count(env: &Env, count: u32) {
    env.storage().set(COMPETITION_COUNT_KEY, count);
}

fn competition_key(id: &BytesN<32>) -> Vec<u8> {
    let mut key = Vec::with_capacity(33);
    key.push(b'C');
    key.extend_from_slice(id.as_ref());
    key
}

pub fn read_competition(env: &Env, id: &BytesN<32>) -> Option<Competition> {
    env.storage().get(competition_key(id))
}

pub fn write_competition(env: &Env, id: &BytesN<32>, competition: &Competition) {
    env.storage().set(competition_key(id), competition);
}

pub fn read_reputation(env: &Env, voter: &Address) -> u128 {
    env.storage()
        .get(REPUTATIONS)
        .and_then(|m: Map<Address, u128>| m.get(voter))
        .unwrap_or(0)
}

pub fn write_reputation(env: &Env, voter: &Address, reputation: u128) {
    let mut m: Map<Address, u128> =
        env.storage().get(REPUTATIONS).unwrap_or(Map::new(&env));
    m.set(voter.clone(), reputation);
    env.storage().set(REPUTATIONS, m);
}

fn vote_key(voter: &Address, entry: &Address) -> Vec<u8> {
    let mut key = Vec::with_capacity(65);
    key.extend_from_slice(voter.to_string().as_bytes());
    key.extend_from_slice(entry.to_string().as_bytes());
    key
}

pub fn read_vote(env: &Env, voter: &Address, entry: &Address) -> Option<u128> {
    env.storage().get(vote_key(voter, entry))
}

pub fn write_vote(env: &Env, voter: &Address, entry: &Address, weight: u128) {
    env.storage().set(vote_key(voter, entry), weight);
}
