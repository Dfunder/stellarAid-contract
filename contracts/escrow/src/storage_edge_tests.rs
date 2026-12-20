//! Storage edge-case and boundary-value tests (#547).
//!
//! Covers empty values, maximum sizes, invalid ranges, the re-entrancy guard
//! lifecycle (#587), and dispute-TTL configuration defaults/bounds (#586).

extern crate std;

use soroban_sdk::{testutils::Address as _, Address, Bytes, Env};

use crate::cross_contract::{AtomicCommitMarker, AtomicCommitState};
use crate::errors::EscrowError;
use crate::storage::{self, CommissionStatus, EscrowRecord, DEFAULT_DISPUTE_TTL_LEDGERS};
use crate::EscrowContract;
use soroban_sdk::testutils::storage::Persistent as _;

/// SDK 21 requires storage access to run inside a registered contract.
fn with_storage<F, R>(f: F) -> R
where
    F: FnOnce(&Env) -> R,
{
    let env = Env::default();
    let id = env.register_contract(None, EscrowContract);
    env.as_contract(&id, || f(&env))
}

fn make_record(env: &Env, id: &Bytes, amount: i128) -> EscrowRecord {
    EscrowRecord {
        commission_id: id.clone(),
        client: Address::generate(env),
        artist: Address::generate(env),
        amount,
        fee_bps: 500,
        status: CommissionStatus::Locked,
        created_ledger: env.ledger().sequence(),
        released_amount: 0,
    }
}

fn bytes(env: &Env, s: &str) -> Bytes {
    Bytes::from_slice(env, s.as_bytes())
}

// ── Empty values (#547) ─────────────────────────────────────────────────────

/// Reading a key that was never written reports absence.
#[test]
fn escrow_exists_false_for_missing_key() {
    with_storage(|env| {
        assert!(!storage::escrow_exists(env, &bytes(env, "ghost")));
    });
}

/// Missing escrow records return a typed error rather than panicking.
#[test]
fn get_escrow_returns_not_found_for_missing_record() {
    with_storage(|env| {
        assert!(matches!(
            storage::get_escrow(env, &bytes(env, "missing")),
            Err(EscrowError::NotFound)
        ));
    });
}

/// Empty-value guard: zero-length commission ids round-trip like any other.
#[test]
fn empty_commission_id_roundtrip() {
    with_storage(|env| {
        let id = Bytes::new(env);
        let record = make_record(env, &id, 100);

        assert!(!storage::escrow_exists(env, &id));
        storage::save_escrow(env, &record);
        assert!(storage::escrow_exists(env, &id));

        let loaded = storage::get_escrow(env, &id).unwrap();
        assert_eq!(loaded.amount, 100);
        assert_eq!(loaded.status, CommissionStatus::Locked);
    });
}

// ── Maximum sizes (#547) ────────────────────────────────────────────────────

/// i128::MAX survives a save/load cycle unchanged.
#[test]
fn max_i128_amount_roundtrip() {
    with_storage(|env| {
        let id = bytes(env, "max");
        let record = make_record(env, &id, i128::MAX);
        storage::save_escrow(env, &record);

        assert_eq!(storage::get_escrow(env, &id).unwrap().amount, i128::MAX);
    });
}

/// u32::MAX ledger fields are preserved.
#[test]
fn max_u32_fields_roundtrip() {
    with_storage(|env| {
        let id = bytes(env, "max-ledger");
        let mut record = make_record(env, &id, 1);
        record.created_ledger = u32::MAX;
        record.fee_bps = u32::MAX;
        storage::save_escrow(env, &record);

        let loaded = storage::get_escrow(env, &id).unwrap();
        assert_eq!(loaded.created_ledger, u32::MAX);
        assert_eq!(loaded.fee_bps, u32::MAX);
    });
}

/// A long commission id (256 bytes) round-trips correctly.
#[test]
fn long_commission_id_roundtrip() {
    with_storage(|env| {
        let id = Bytes::from_slice(env, &[0xABu8; 256]);
        let record = make_record(env, &id, 42);
        storage::save_escrow(env, &record);
        assert!(storage::escrow_exists(env, &id));
        assert_eq!(storage::get_escrow(env, &id).unwrap().amount, 42);
    });
}

// ── Invalid ranges (#547) ───────────────────────────────────────────────────

/// Negative amounts are storable at the type level but rejected upstream by
/// create_escrow's validation; documents that storage itself is range-neutral.
#[test]
fn negative_amount_roundtrip_documents_upstream_validation() {
    with_storage(|env| {
        let id = bytes(env, "negative");
        let record = make_record(env, &id, -1);
        storage::save_escrow(env, &record);
        assert_eq!(storage::get_escrow(env, &id).unwrap().amount, -1);
    });
}

/// Overwriting an existing key replaces the previous record entirely.
#[test]
fn save_escrow_overwrites_existing_key() {
    with_storage(|env| {
        let id = bytes(env, "dup");
        storage::save_escrow(env, &make_record(env, &id, 1));
        let mut updated = make_record(env, &id, 2);
        updated.status = CommissionStatus::Released;
        storage::save_escrow(env, &updated);

        let loaded = storage::get_escrow(env, &id).unwrap();
        assert_eq!(loaded.amount, 2);
        assert_eq!(loaded.status, CommissionStatus::Released);
    });
}

#[test]
fn atomic_marker_missing_and_saved_paths() {
    with_storage(|env| {
        let id = bytes(env, "atomic-marker");
        assert!(!storage::atomic_marker_exists(env, &id));
        assert!(matches!(
            storage::get_atomic_marker(env, &id),
            Err(EscrowError::NotFound)
        ));

        storage::extend_atomic_marker_ttl(env, &id);
        let marker = AtomicCommitMarker {
            commission_id: id.clone(),
            state: AtomicCommitState::InProgress,
            participants: 2,
            confirmed: 0,
            created_ledger: env.ledger().sequence(),
            settled_ledger: None,
        };
        storage::save_atomic_marker(env, &marker);

        assert!(storage::atomic_marker_exists(env, &id));
        assert_eq!(storage::get_atomic_marker(env, &id).unwrap(), marker);
        assert_eq!(storage::get_atomic_marker_refreshed(env, &id).unwrap(), marker);
    });
}

// ── Re-entrancy guard lifecycle (#587) ─────────────────────────────────────

#[test]
fn reentrancy_guard_rejects_nested_call_and_releases_lock() {
    with_storage(|env| {
        assert!(!storage::is_locked(env));

        let outer: Result<(), EscrowError> = storage::with_reentrancy_guard(env, || {
            // Nested call while the lock is held must be rejected.
            let nested: Result<(), EscrowError> = storage::with_reentrancy_guard(env, || Ok(()));
            assert_eq!(nested.unwrap_err(), EscrowError::Reentrant);

            // Lock is visible inside the guarded section…
            assert!(storage::is_locked(env));
            Ok(())
        });

        outer.unwrap();
        // …and released afterwards.
        assert!(!storage::is_locked(env));
    });
}

#[test]
fn reentrancy_guard_releases_on_error_path() {
    with_storage(|env| {
        let result: Result<(), EscrowError> =
            storage::with_reentrancy_guard(env, || Err(EscrowError::InvalidStatus));
        assert!(result.is_err());
        assert!(!storage::is_locked(env), "lock must clear on error paths");

        // The next call can acquire the lock again.
        let ok: Result<(), EscrowError> = storage::with_reentrancy_guard(env, || Ok(()));
        ok.unwrap();
        assert!(!storage::is_locked(env));
    });
}

#[test]
fn reentrant_error_code_value() {
    assert_eq!(EscrowError::Reentrant as u32, 9);
}

// ── Dispute TTL configuration (#586) ───────────────────────────────────────

#[test]
fn dispute_ttl_defaults_when_unconfigured() {
    with_storage(|env| {
        assert_eq!(
            storage::get_dispute_ttl_ledgers(env),
            DEFAULT_DISPUTE_TTL_LEDGERS
        );
        assert_eq!(DEFAULT_DISPUTE_TTL_LEDGERS, 864_000);
    });
}

#[test]
fn dispute_ttl_set_and_get_roundtrip() {
    with_storage(|env| {
        storage::set_dispute_ttl_ledgers(env, 1_200_000);
        assert_eq!(storage::get_dispute_ttl_ledgers(env), 1_200_000);
    });
}

#[test]
fn dispute_ttl_boundary_values_storable() {
    with_storage(|env| {
        storage::set_dispute_ttl_ledgers(env, u32::MAX);
        assert_eq!(storage::get_dispute_ttl_ledgers(env), u32::MAX);
    });
}

#[test]
fn dispute_ttl_default_is_the_shared_cross_contract_source() {
    // #977: escrow and dispute_arbiter must agree on a dispute's time bound, so
    // both source their default from `shared::dispute`. If either drifts back to
    // a private literal, the arbiter's deadline and escrow's TTL diverge — the
    // exact coordination bug the issue describes.
    assert_eq!(
        DEFAULT_DISPUTE_TTL_LEDGERS,
        shared::dispute::DEFAULT_DISPUTE_TTL_LEDGERS
    );
}

// ── Atomic commit marker TTL helpers (#656, #988; closes #1227) ─────────────

use crate::cross_contract::{AtomicCommitMarker, AtomicCommitState, ATOMIC_COMMIT_PARTICIPANTS};
use crate::storage::{atomic_marker_exists as marker_exists, ATOMIC_COMMIT_TTL_LEDGERS};

fn make_marker(env: &Env, id: &Bytes, state: AtomicCommitState) -> AtomicCommitMarker {
    AtomicCommitMarker {
        commission_id: id.clone(),
        state,
        participants: ATOMIC_COMMIT_PARTICIPANTS,
        confirmed: 0,
        created_ledger: env.ledger().sequence(),
        settled_ledger: None,
    }
}

/// A marker id with no stored marker reports absence.
#[test]
fn atomic_marker_missing_reports_absence() {
    with_storage(|env| {
        assert!(!marker_exists(env, &bytes(env, "no-marker")));
    });
}

/// Extending the TTL of a missing marker is a safe no-op (#988): the host's
/// `extend_ttl` traps on absent keys, so the guarded path must not panic.
#[test]
fn atomic_marker_extend_ttl_is_safe_for_missing_marker() {
    with_storage(|env| {
        let id = bytes(env, "absent");
        storage::extend_atomic_marker_ttl(env, &id);
        assert!(!marker_exists(env, &id));
    });
}

/// The unrefreshed read path (`get_atomic_marker`) has no documented fallback,
/// so a missing marker surfaces as the storage panic callers must guard with
/// `atomic_marker_exists`.
#[test]
#[should_panic(expected = "called `Option::unwrap()` on a `None` value")]
fn atomic_marker_plain_get_panics_when_missing() {
    with_storage(|env| {
        let _ = storage::get_atomic_marker(env, &bytes(env, "never-saved"));
    });
}

/// Save → plain get round-trips the marker without changing its fields.
#[test]
fn atomic_marker_save_then_plain_get_roundtrips() {
    with_storage(|env| {
        let id = bytes(env, "marker-a");
        let marker = make_marker(env, &id, AtomicCommitState::InProgress);
        storage::save_atomic_marker(env, &marker);

        let loaded = storage::get_atomic_marker(env, &id);
        assert_eq!(loaded.commission_id, marker.commission_id);
        assert_eq!(loaded.state, AtomicCommitState::InProgress);
        assert_eq!(loaded.participants, ATOMIC_COMMIT_PARTICIPANTS);
        assert_eq!(loaded.confirmed, 0);
        assert_eq!(loaded.settled_ledger, None);
    });
}

/// The refreshed read (`get_atomic_marker_refreshed`) returns the stored marker
/// and renews its TTL in the same access (#988, closes #1227).
#[test]
fn atomic_marker_refreshed_get_returns_marker_and_renews_ttl() {
    with_storage(|env| {
        let id = bytes(env, "marker-b");
        let marker = make_marker(env, &id, AtomicCommitState::InProgress);
        let key = storage::DataKey::AtomicCommit(id.clone());

        // Write the marker through raw storage so the entry starts at its
        // default TTL, distinct from the renewed window.
        env.storage().persistent().set(&key, &marker);
        let ttl_before = env.storage().persistent().get_ttl(&key);

        let loaded = storage::get_atomic_marker_refreshed(env, &id);
        assert_eq!(loaded.state, AtomicCommitState::InProgress);
        assert_eq!(loaded.commission_id, marker.commission_id);

        let ttl_after = env.storage().persistent().get_ttl(&key);
        assert!(
            ttl_after > ttl_before,
            "refreshed read must renew the marker TTL ({ttl_after} > {ttl_before})"
        );
    });
}

/// The plain read (`get_atomic_marker`) deliberately leaves the TTL alone; only
/// the refreshed read and the write path renew it.
#[test]
fn atomic_marker_plain_get_does_not_renew_ttl() {
    with_storage(|env| {
        let id = bytes(env, "marker-c");
        let marker = make_marker(env, &id, AtomicCommitState::Settled);
        let key = storage::DataKey::AtomicCommit(id.clone());

        env.storage().persistent().set(&key, &marker);
        let ttl_before = env.storage().persistent().get_ttl(&key);

        let loaded = storage::get_atomic_marker(env, &id);
        assert_eq!(loaded.state, AtomicCommitState::Settled);

        let ttl_after = env.storage().persistent().get_ttl(&key);
        assert_eq!(ttl_after, ttl_before);
    });
}

/// Saving a marker renews its TTL, so a written marker never carries the raw
/// default entry TTL forward (#988).
#[test]
fn atomic_marker_save_renews_ttl() {
    with_storage(|env| {
        let id = bytes(env, "marker-d");
        let marker = make_marker(env, &id, AtomicCommitState::InProgress);
        let key = storage::DataKey::AtomicCommit(id.clone());

        env.storage().persistent().set(&key, &marker);
        let ttl_before = env.storage().persistent().get_ttl(&key);

        let mut updated = marker;
        updated.confirmed = ATOMIC_COMMIT_PARTICIPANTS;
        updated.state = AtomicCommitState::Settled;
        storage::save_atomic_marker(env, &updated);

        let ttl_after = env.storage().persistent().get_ttl(&key);
        assert!(
            ttl_after > ttl_before,
            "saving a marker must renew its TTL ({ttl_after} > {ttl_before})"
        );
        assert_eq!(
            storage::get_atomic_marker(env, &id).state,
            AtomicCommitState::Settled
        );
    });
}

/// The marker TTL matches the escrow record TTL window it is documented against.
#[test]
fn atomic_marker_ttl_constant_matches_the_escrow_window() {
    assert_eq!(ATOMIC_COMMIT_TTL_LEDGERS, 432_000);
}
