//! Shared initialization guards (`require_initialized` /
//! `ensure_not_initialized`).
//!
//! Every contract that gates its entry points on having been initialized asks
//! the same question — "has the admin key been written to instance storage?" —
//! and the only thing that differs between them is the contract's own error
//! type. This module centralises that lookup so it is written once and a future
//! change to where the marker lives is made in a single place.
//!
//! The caller supplies both the storage key and the error to return, so each
//! contract keeps its own typed `NotInitialized` / `AlreadyInitialized` variant
//! while sharing the lookup and the branch.

use soroban_sdk::{Env, IntoVal, Val};

/// Returns `Ok(())` if instance storage holds `admin_key`, otherwise `err`.
///
/// The key is generic so a contract can pass its own `DataKey` variant, and the
/// error is generic so the contract keeps its own `Error::NotInitialized`
/// variant.
///
/// ```ignore
/// shared::initialization::require_initialized(&env, &DataKey::Admin, FundError::NotInitialized)?;
/// ```
pub fn require_initialized<K, E>(env: &Env, admin_key: &K, err: E) -> Result<(), E>
where
    K: IntoVal<Env, Val>,
{
    if env.storage().instance().has(admin_key) {
        Ok(())
    } else {
        Err(err)
    }
}

/// Returns `Ok(())` if instance storage holds no `admin_key`, otherwise `err`.
///
/// The write half of the initialization pair above: `initialize` calls this
/// before writing the admin so a second bootstrap cannot overwrite the stored
/// owner. Call it *after* `admin.require_auth()` — the auth check must be the
/// first statement of every `initialize` so a front-runner without the admin's
/// signature can never claim the contract (issue #1123).
///
/// ```ignore
/// admin.require_auth();
/// shared::initialization::ensure_not_initialized(&env, &DataKey::Admin, FundError::AlreadyInitialized)?;
/// ```
pub fn ensure_not_initialized<K, E>(env: &Env, admin_key: &K, err: E) -> Result<(), E>
where
    K: IntoVal<Env, Val>,
{
    if env.storage().instance().has(admin_key) {
        Err(err)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq)]
    enum TestError {
        NotInitialized,
    }

    #[test]
    fn ok_when_the_key_is_present() {
        let env = Env::default();
        env.storage().instance().set(&7u32, &true);
        let result: Result<(), TestError> =
            require_initialized(&env, &7u32, TestError::NotInitialized);
        assert_eq!(result, Ok(()));
    }

    #[test]
    fn err_when_the_key_is_absent() {
        let env = Env::default();
        let result: Result<(), TestError> =
            require_initialized(&env, &7u32, TestError::NotInitialized);
        assert_eq!(result, Err(TestError::NotInitialized));
    }

    #[derive(Debug, PartialEq)]
    enum SecondError {
        AlreadyInitialized,
    }

    #[test]
    fn ensure_not_initialized_ok_while_the_key_is_absent() {
        let env = Env::default();
        let result: Result<(), SecondError> =
            ensure_not_initialized(&env, &7u32, SecondError::AlreadyInitialized);
        assert_eq!(result, Ok(()));
    }

    #[test]
    fn ensure_not_initialized_err_once_the_key_is_written() {
        let env = Env::default();
        env.storage().instance().set(&7u32, &true);
        let result: Result<(), SecondError> =
            ensure_not_initialized(&env, &7u32, SecondError::AlreadyInitialized);
        assert_eq!(result, Err(SecondError::AlreadyInitialized));
    }
}
