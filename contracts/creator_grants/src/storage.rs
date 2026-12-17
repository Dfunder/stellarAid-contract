//! Persistent storage helpers for the creator grants contract.

use soroban_sdk::{Address, BytesN, Env, Vec};

const ADMIN_KEY: &[u8] = b"ADMIN";
const GRANT_COUNT_KEY: &[u8] = b"GRANT_COUNT";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grant {
    pub id: BytesN<32>,
    pub creator: Address,
    pub title: soroban_sdk::Symbol,
    pub description: soroban_sdk::Symbol,
    pub amount: i128,
    pub token: Address,
    pub status: GrantStatus,
    pub created_at: u64,
    pub deadline: u64,
    pub awarded_to: Option<Address>,
    pub awarded_at: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GrantStatus {
    Open,
    Awarded,
    Claimed,
    Expired,
}

pub fn read_admin(env: &Env) -> Option<Address> {
    env.storage().get(ADMIN_KEY)
}

pub fn write_admin(env: &Env, admin: &Address) {
    env.storage().set(ADMIN_KEY, admin);
}

pub fn read_grant_count(env: &Env) -> u32 {
    env.storage().get(GRANT_COUNT_KEY).unwrap_or(0)
}

pub fn write_grant_count(env: &Env, count: u32) {
    env.storage().set(GRANT_COUNT_KEY, count);
}

fn grant_key(id: &BytesN<32>) -> Vec<u8> {
    let mut key = Vec::with_capacity(33);
    key.push(b'G');
    key.extend_from_slice(id.as_ref());
    key
}

pub fn read_grant(env: &Env, id: &BytesN<32>) -> Option<Grant> {
    env.storage().get(grant_key(id))
}

pub fn write_grant(env: &Env, id: &BytesN<32>, grant: &Grant) {
    env.storage().set(grant_key(id), grant);
}

impl Grant {
    pub fn is_open(&self) -> bool {
        matches!(self.status, GrantStatus::Open)
    }
}
