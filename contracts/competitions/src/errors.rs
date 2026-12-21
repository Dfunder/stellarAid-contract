//! Typed errors for the competitions contract.

use soroban_sdk::contracterror;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum CompetitionError {
    NotFound = 1,
    AlreadyEntered = 2,
    SelfVote = 3,
    NoSuchEntry = 4,
    ZeroReputation = 5,
    AlreadyVoted = 6,
    Unauthorized = 7,
    EntrantLimitReached = 8,
}
