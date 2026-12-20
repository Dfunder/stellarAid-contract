//! Typed errors for the messaging contract.

use soroban_sdk::{Error, StatusType};

#[derive(Debug, Clone, PartialEq, Eq)]
#[repr(u32)]
pub enum MessagingError {
    NotFound = 1,
    NotProposed = 2,
    NotAccepted = 3,
    NotParticipant = 4,
    ConversationExists = 5,
    CapReached = 6,
    SelfConversation = 7,
    Unauthorized = 8,
}

impl From<MessagingError> for Error {
    fn from(error: MessagingError) -> Self {
        Error::from(StatusType::ContractError).with_code(error as u32)
    }
}
