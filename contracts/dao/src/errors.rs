//! Typed errors for the DAO contract.

use soroban_sdk::contracterror;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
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
    AlreadyInitialized = 11,
    ProposalCountOverflow = 12,
}
