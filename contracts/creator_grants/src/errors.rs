//! Typed errors for the creator grants contract. Every failure path returns
//! one of these instead of panicking or unwrapping.

use soroban_sdk::{Error, StatusType};

#[derive(Debug, Clone, PartialEq, Eq)]
#[repr(u32)]
pub enum GrantError {
    NotInitialized = 1,
    AlreadyInitialized = 2,
    Unauthorized = 3,
    NotFound = 4,
    NotOpen = 5,
    NotAwarded = 6,
    NotExpired = 7,
    Expired = 8,
    InvalidAmount = 9,
    DeadlinePassed = 10,
}

impl From<GrantError> for Error {
    fn from(error: GrantError) -> Self {
        Error::from(StatusType::ContractError).with_code(error as u32)
    }
}
