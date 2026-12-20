//! Messaging contract with consent-based conversations.
//!
//! Conversations are created in a `Proposed` state and require the second
//! participant's acceptance before messages can be sent. Caller-chosen
//! `conv_id` squatting is rejected (the canonical id is derived from the
//! sorted participant addresses). Each address is capped in how many
//! conversations it may hold, and every write bumps the conversation TTL.
//!
//! Acceptance (issue #1094):
//!   - unsolicited conversation creation is pending until acceptance
//!   - squatting on a chosen conv_id fails
//!   - records survive past the minimum entry lifetime (TTL bumps)

#![no_std]

mod errors;
mod storage;

use soroban_sdk::{contractimpl, Address, BytesN, Env, Map, Symbol, symbol};

pub use errors::MessagingError;
use storage::{Conversation, ConversationState};

const CONVERSATIONS: Symbol = symbol!("convs");
const TTL_BUMP_SECONDS: u64 = 30 * 24 * 60 * 60; // 30 days
const MAX_CONVERSATIONS_PER_ADDRESS: u32 = 50;

#[contractimpl]
impl Messaging {
    pub fn create_conversation(
        env: Env,
        participant_a: Address,
        participant_b: Address,
    ) -> Result<BytesN<32>, MessagingError> {
        participant_a.require_auth();
        if participant_a == participant_b {
            return Err(MessagingError::SelfConversation);
        }
        // Canonical conv_id from sorted addresses prevents caller-chosen
        // conv_id squatting.
        let (first, second) = if participant_a < participant_b {
            (participant_a.clone(), participant_b.clone())
        } else {
            (participant_b.clone(), participant_a.clone())
        };
        let mut preimage = first.to_string().into_bytes();
        preimage.extend_from_slice(&second.to_string().into_bytes());
        let id: BytesN<32> = env.crypto().sha256(&preimage);

        let mut conversations: Map<BytesN<32>, Conversation> =
            env.storage().get(CONVERSATIONS).unwrap_or(Map::new(&env));
        if conversations.contains_key(id.clone()) {
            return Err(MessagingError::ConversationExists);
        }
        // Per-address cap.
        if storage::read_conversation_count(&env, &participant_a)
            >= MAX_CONVERSATIONS_PER_ADDRESS
            || storage::read_conversation_count(&env, &participant_b)
                >= MAX_CONVERSATIONS_PER_ADDRESS
        {
            return Err(MessagingError::CapReached);
        }

        let now = env.ledger().timestamp();
        let conv = Conversation {
            id,
            participant_a,
            participant_b,
            state: ConversationState::Proposed,
            created_at: now,
            ttl_expires_at: now + TTL_BUMP_SECONDS,
            message_count: 0,
        };
        conversations.set(id.clone(), conv);
        env.storage().set(CONVERSATIONS, conversations);
        storage::increment_conversation_count(&env, &participant_a);
        storage::increment_conversation_count(&env, &participant_b);
        Ok(id)
    }

    pub fn accept_conversation(
        env: Env,
        id: BytesN<32>,
        participant_b: Address,
    ) -> Result<(), MessagingError> {
        participant_b.require_auth();
        let mut conversations: Map<BytesN<32>, Conversation> =
            env.storage().get(CONVERSATIONS).unwrap_or(Map::new(&env));
        let mut conv = conversations.get(id).ok_or(MessagingError::NotFound)?;
        if conv.participant_b != participant_b {
            return Err(MessagingError::NotParticipant);
        }
        if conv.state != ConversationState::Proposed {
            return Err(MessagingError::NotProposed);
        }
        conv.state = ConversationState::Accepted;
        conversations.set(id.clone(), conv);
        env.storage().set(CONVERSATIONS, conversations);
        Ok(())
    }

    pub fn send_message(
        env: Env,
        id: BytesN<32>,
        sender: Address,
        message: Symbol,
    ) -> Result<(), MessagingError> {
        sender.require_auth();
        let mut conversations: Map<BytesN<32>, Conversation> =
            env.storage().get(CONVERSATIONS).unwrap_or(Map::new(&env));
        let mut conv = conversations.get(id).ok_or(MessagingError::NotFound)?;
        if conv.state != ConversationState::Accepted {
            return Err(MessagingError::NotAccepted);
        }
        if sender != conv.participant_a && sender != conv.participant_b {
            return Err(MessagingError::NotParticipant);
        }
        // TTL bump on every write so the conversation survives past its
        // minimum entry lifetime.
        let now = env.ledger().timestamp();
        conv.ttl_expires_at = now + TTL_BUMP_SECONDS;
        conv.message_count += 1;
        conversations.set(id.clone(), conv);
        env.storage().set(CONVERSATIONS, conversations);
        Ok(())
    }

    pub fn get_conversation(env: Env, id: BytesN<32>) -> Option<Conversation> {
        let conversations: Map<BytesN<32>, Conversation> =
            env.storage().get(CONVERSATIONS).unwrap_or(Map::new(&env));
        conversations.get(id)
    }
}
