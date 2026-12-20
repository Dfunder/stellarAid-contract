//! Typed errors for the DAO contract.

use soroban_sdk::{Error, StatusType};

#[derive(Debug, Clone, PartialEq, Eq)]
#[repr(u32)]
pub enum DaoError {
    NotFound = 1,
    NotOpen = 2,
    OutsideWindow = 3,
    NotStarted = 4,
    SnapshotTaken = 5,
    SnapshotNotTaken = 6,
    ZeroWeight = 7,
    InvalidWindow = 8,
    StartInPast = 9,
    Unauthorized = 10,
}

impl From<DaoError> for Error {
    fn from(error: DaoError) -> Self {
        Error::from(StatusType::ContractError).with_code(error as u32)
    }
}
