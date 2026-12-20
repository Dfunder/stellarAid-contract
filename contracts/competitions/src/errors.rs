//! Typed errors for the competitions contract.

use soroban_sdk::{Error, StatusType};

#[derive(Debug, Clone, PartialEq, Eq)]
#[repr(u32)]
pub enum CompetitionError {
    NotFound = 1,
    AlreadyEntered = 2,
    SelfVote = 3,
    NoSuchEntry = 4,
    ZeroReputation = 5,
    AlreadyVoted = 6,
    Unauthorized = 7,
}

impl From<CompetitionError> for Error {
    fn from(error: CompetitionError) -> Self {
        Error::from(StatusType::ContractError).with_code(error as u32)
    }
}
