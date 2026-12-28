//! Onboarding examples for StellarAid.
//!
//! Kept as a standalone crate (`cargo check --manifest-path examples/Cargo.toml`)
//! so a clean machine can verify the examples independently of the contracts.

/// Validate a G... Stellar public key with the same strkey version as the SDK.
pub fn is_valid_public_key(value: &str) -> bool {
    value.parse::<stellar_strkey::ed25519::PublicKey>().is_ok()
}

/// Default maximum number of polls for [`send_and_listen`].
///
/// Bounds the wait for a submitted transaction to appear on-chain so a stuck
/// pending transaction cannot spin forever.
pub const DEFAULT_MAX_POLLS: u32 = 40;

/// First backoff delay in milliseconds.
pub const BASE_BACKOFF_MS: u64 = 250;

/// Ceiling for the exponential backoff delay in milliseconds.
pub const MAX_BACKOFF_MS: u64 = 8_000;

/// Knobs that bound the polling loop in [`send_and_listen`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PollPolicy {
    /// Maximum number of listen attempts before giving up.
    pub max_polls: u32,
    /// Delay after the first attempt, in milliseconds.
    pub base_backoff_ms: u64,
    /// Maximum delay between attempts, in milliseconds.
    pub max_backoff_ms: u64,
}

impl Default for PollPolicy {
    fn default() -> Self {
        Self {
            max_polls: DEFAULT_MAX_POLLS,
            base_backoff_ms: BASE_BACKOFF_MS,
            max_backoff_ms: MAX_BACKOFF_MS,
        }
    }
}

/// Error returned by [`send_and_listen`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ListenError<E> {
    /// The transaction was still not visible after `max_polls` listen attempts.
    NotFound { polls: u32 },
    /// The send or listen step itself failed.
    Transport(E),
}

/// Exponential backoff with a cap, for the attempt at zero-based `attempt`.
///
/// The delay is `base_backoff_ms * 2^attempt`, capped at `max_backoff_ms`.
pub fn backoff_delay_ms(policy: &PollPolicy, attempt: u32) -> u64 {
    let shift = attempt.min(20);
    let multiplier = 1u64 << shift;
    policy
        .base_backoff_ms
        .saturating_mul(multiplier)
        .min(policy.max_backoff_ms)
}

/// Send a transaction and listen for its result with bounded polling.
///
/// `send` submits the transaction once. `listen` is called up to
/// `policy.max_polls` times with `(poll_number, backoff_ms)` where `poll_number`
/// is zero-based and `backoff_ms` is the delay that follows a miss.
///
/// Returns:
/// - `Ok(value)` as soon as `listen` returns `Ok(Some(value))`.
/// - `Err(ListenError::NotFound { polls })` when the cap is reached without a
///   result.
/// - `Err(ListenError::Transport(error))` when `send` or `listen` fails.
///
/// With the default policy this waits at most 40 polls with a capped
/// exponential backoff starting at 250 ms (capped at 8 s).
pub fn send_and_listen<T, E, S, L>(
    policy: PollPolicy,
    send: S,
    mut listen: L,
) -> Result<T, ListenError<E>>
where
    S: FnOnce() -> Result<(), E>,
    L: FnMut(u32, u64) -> Result<Option<T>, E>,
{
    send().map_err(ListenError::Transport)?;

    if policy.max_polls == 0 {
        return Err(ListenError::NotFound { polls: 0 });
    }

    for attempt in 0..policy.max_polls {
        let delay = backoff_delay_ms(&policy, attempt);
        match listen(attempt, delay).map_err(ListenError::Transport)? {
            Some(value) => return Ok(value),
            None => continue,
        }
    }

    Err(ListenError::NotFound {
        polls: policy.max_polls,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_result_when_listen_finds_it() {
        let policy = PollPolicy::default();
        let mut calls = 0;

        let result = send_and_listen::<u32, (), _, _>(
            policy,
            || Ok(()),
            |attempt, _delay| {
                calls += 1;
                if attempt == 1 {
                    Ok(Some(42))
                } else {
                    Ok(None)
                }
            },
        );

        assert_eq!(result, Ok(42));
        assert_eq!(calls, 2);
    }

    #[test]
    fn errors_out_after_max_polls_instead_of_looping() {
        let policy = PollPolicy {
            max_polls: 3,
            ..PollPolicy::default()
        };
        let mut calls = 0;

        let result = send_and_listen::<u32, (), _, _>(
            policy,
            || Ok(()),
            |_attempt, _delay| {
                calls += 1;
                Ok(None)
            },
        );

        assert_eq!(result, Err(ListenError::NotFound { polls: 3 }));
        assert_eq!(calls, 3);
    }

    #[test]
    fn propagates_transport_errors() {
        let policy = PollPolicy::default();
        let send_result = send_and_listen::<u32, &str, _, _>(
            policy,
            || Err("rpc down"),
            |_attempt, _delay| Ok(None),
        );
        assert_eq!(send_result, Err(ListenError::Transport("rpc down")));

        let listen_result = send_and_listen::<u32, &str, _, _>(
            policy,
            || Ok(()),
            |_attempt, _delay| Err("timeout"),
        );
        assert_eq!(listen_result, Err(ListenError::Transport("timeout")));
    }

    #[test]
    fn backoff_doubles_and_stops_at_the_cap() {
        let policy = PollPolicy::default();
        assert_eq!(backoff_delay_ms(&policy, 0), 250);
        assert_eq!(backoff_delay_ms(&policy, 1), 500);
        assert_eq!(backoff_delay_ms(&policy, 2), 1_000);
        assert_eq!(backoff_delay_ms(&policy, 10), MAX_BACKOFF_MS);
        assert_eq!(backoff_delay_ms(&policy, u32::MAX), MAX_BACKOFF_MS);
    }
}
