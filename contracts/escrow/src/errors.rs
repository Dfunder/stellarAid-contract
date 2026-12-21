use soroban_sdk::{contracterror, symbol_short, Symbol};

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EscrowError {
    AlreadyExists = 1,
    NotFound = 2,
    InvalidStatus = 3,
    Unauthorized = 4,
    InvalidAmount = 5,
    InvalidFeeBps = 6,
    DisputeAlreadyOpen = 7,
    NotExpired = 8,
    Reentrant = 9,
    InvalidAddress = 10,
    InsufficientBalance = 11,
    ArithmeticOverflow = 12,
    InvalidSplit = 13,
    /// Contract is paused — operation not permitted (closes #594).
    ContractPaused = 14,
    /// Atomic commit cannot proceed until all participants confirm (#656).
    AtomicCommitNotReady = 15,
    /// Atomic commit marker is in a state that forbids this operation (#656).
    AtomicCommitStateInvalid = 16,
    /// Cross-contract consistency check with the commission agreement failed (#656).
    CrossContractConsistencyFailed = 17,
    /// Balance invariant violated: released + remaining != amount (#770).
    BalanceMismatch = 18,
    /// State transition is not permitted by the escrow state machine (#770).
    InvalidStateTransition = 19,
    /// Contract token balance does not match escrowed-record accounting (#770).
    TokenBalanceMismatch = 20,
    /// Circuit breaker is tripped; operations are temporarily halted (#771).
    CircuitBreakerTripped = 21,
    /// Dispute TTL is below the minimum allowed value.
    InvalidTtl = 22,
    /// Alert thresholds are inverted, exceed 10000 bps, or use a zero window (#1100).
    InvalidAlertConfig = 23,
    /// Rollback error-rate trigger is zero or above 10000 bps (#1100).
    InvalidRollbackTrigger = 24,
}

impl From<shared::guard::ReentrancyError> for EscrowError {
    fn from(error: shared::guard::ReentrancyError) -> Self {
        match error {
            shared::guard::ReentrancyError::Reentrant => EscrowError::Reentrant,
        }
    }
}

impl core::fmt::Display for EscrowError {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        match self {
            Self::AlreadyExists => write!(f, "escrow already exists"),
            Self::NotFound => write!(f, "escrow not found"),
            Self::InvalidStatus => write!(f, "invalid escrow status for operation"),
            Self::Unauthorized => write!(f, "caller is not authorized"),
            Self::InvalidAmount => write!(f, "amount must be greater than zero"),
            Self::InvalidFeeBps => write!(f, "fee basis points out of allowed range"),
            Self::DisputeAlreadyOpen => write!(f, "a dispute is already open for this escrow"),
            Self::NotExpired => write!(f, "escrow has not expired yet"),
            Self::Reentrant => write!(f, "re-entrant call detected and rejected"),
            Self::InvalidAddress => write!(f, "client and artist addresses must be distinct"),
            Self::InsufficientBalance => write!(f, "client does not hold enough USDC"),
            Self::ArithmeticOverflow => write!(f, "arithmetic operation would overflow"),
            Self::ContractPaused => write!(f, "contract is paused; operation not permitted"),
            Self::InvalidSplit => write!(f, "cancellation split must equal the escrowed amount"),
            Self::AtomicCommitNotReady => {
                write!(f, "atomic commit not ready until all participants confirm")
            }
            Self::AtomicCommitStateInvalid => write!(
                f,
                "atomic commit marker state does not permit this operation"
            ),
            Self::CrossContractConsistencyFailed => write!(
                f,
                "commission agreement total disagrees with the escrowed amount"
            ),
            Self::BalanceMismatch => write!(
                f,
                "balance invariant violated: released + remaining != amount"
            ),
            Self::InvalidStateTransition => write!(f, "escrow status transition is not permitted"),
            Self::TokenBalanceMismatch => write!(
                f,
                "contract token balance does not match escrowed accounting"
            ),
            Self::CircuitBreakerTripped => write!(
                f,
                "circuit breaker is tripped; operations are temporarily halted"
            ),
            Self::InvalidTtl => write!(f, "dispute TTL must be at least ESCROW_TTL_LEDGERS"),
            Self::InvalidAlertConfig => write!(
                f,
                "invalid alert config: bps out of range, inverted, or zero window"
            ),
            Self::InvalidRollbackTrigger => {
                write!(f, "rollback trigger must be between 1 and 10000 bps")
            }
        }
    }
}

pub fn get_suggestion(error: EscrowError) -> Symbol {
    match error {
        EscrowError::AlreadyExists => symbol_short!("DUP"),
        EscrowError::NotFound => symbol_short!("NOT_FOUND"),
        EscrowError::InvalidStatus => symbol_short!("BAD_STS"),
        EscrowError::Unauthorized => symbol_short!("AUTH"),
        EscrowError::InvalidAmount => symbol_short!("BAD_AMT"),
        EscrowError::InvalidFeeBps => symbol_short!("BAD_BPS"),
        EscrowError::DisputeAlreadyOpen => symbol_short!("DUP_DS"),
        EscrowError::NotExpired => symbol_short!("NOT_EXP"),
        EscrowError::Reentrant => symbol_short!("REENTRY"),
        EscrowError::InvalidAddress => symbol_short!("BAD_ADR"),
        EscrowError::InsufficientBalance => symbol_short!("NO_FUND"),
        EscrowError::ArithmeticOverflow => symbol_short!("OVERFL"),
        EscrowError::ContractPaused => symbol_short!("PAUSED"),
        EscrowError::InvalidSplit => symbol_short!("BAD_SPLIT"),
        EscrowError::AtomicCommitNotReady => symbol_short!("NOT_READY"),
        EscrowError::AtomicCommitStateInvalid => symbol_short!("BAD_STS"),
        EscrowError::CrossContractConsistencyFailed => symbol_short!("CONSIST"),
        EscrowError::BalanceMismatch => symbol_short!("INV_BAL"),
        EscrowError::InvalidStateTransition => symbol_short!("BAD_TRS"),
        EscrowError::TokenBalanceMismatch => symbol_short!("BAD_BAL"),
        EscrowError::CircuitBreakerTripped => symbol_short!("CB_TRIP"),
        EscrowError::InvalidTtl => symbol_short!("BAD_TTL"),
        EscrowError::InvalidAlertConfig => symbol_short!("BAD_ALRT"),
        EscrowError::InvalidRollbackTrigger => symbol_short!("BAD_TRIG"),
    }
}
