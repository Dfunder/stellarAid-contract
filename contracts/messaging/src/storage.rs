//! Persistent storage helpers for the messaging contract.

use soroban_sdk::{Address, BytesN, Env, Map, Vec};

const CONVERSATION_COUNT_KEY: &[u8] = b"CC";

pub struct Conversation {
    pub id: BytesN<32>,
    pub participant_a: Address,
    pub participant_b: Address,
    pub state: ConversationState,
    pub created_at: u64,
    pub ttl_expires_at: u64,
    pub message_count: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConversationState {
    Proposed,
    Accepted,
    Rejected,
}

pub fn read_conversation_count(env: &Env, address: &Address) -> u32 {
    let key: Vec<u8> = address.to_string().into_bytes();
    env.storage().get(key).unwrap_or(0)
}

pub fn increment_conversation_count(env: &Env, address: &Address) {
    let mut key: Vec<u8> = address.to_string().into_bytes();
    let mut count: u32 = env.storage().get(key.clone()).unwrap_or(0);
    count += 1;
    env.storage().set(key, count);
}

fn conversation_key(id: &BytesN<32>) -> Vec<u8> {
    let mut key = Vec::with_capacity(33);
    key.push(b'M');
    key.extend_from_slice(id.as_ref());
    key
}

pub fn read_conversation(env: &Env, id: &BytesN<32>) -> Option<Conversation> {
    env.storage().get(conversation_key(id))
}

pub fn write_conversation(env: &Env, id: &BytesN<32>, conv: &Conversation) {
    env.storage().set(conversation_key(id), conv);
}
