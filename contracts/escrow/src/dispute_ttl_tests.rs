//! Dispute-period TTL configuration tests (closes #1226).
//!
//! Covers the default value, the config-admin update path, the invalid and
//! boundary values rejected or accepted by `set_dispute_ttl_ledgers`, and the
//! observable effect of the configured TTL when `open_dispute` extends a
//! disputed escrow record.

extern crate std;
use soroban_sdk::{testutils::Address as _, token, Address, Bytes, Env};

use crate::cancellation_tests::{MockConfig, MockConfigClient};
use crate::errors::EscrowError;
use crate::storage::{self, DataKey};
use crate::{EscrowContract, EscrowContractClient};
use soroban_sdk::testutils::storage::Persistent as _;

const AMOUNT: i128 = 10_000;

struct Fixture<'a> {
    env: Env,
    escrow: EscrowContractClient<'a>,
    config: Address,
    client: Address,
    artist: Address,
    commission_id: Bytes,
}

fn setup<'a>() -> Fixture<'a> {
    let env = Env::default();
    env.mock_all_auths();

    let token_admin = Address::generate(&env);
    let usdc = env
        .register_stellar_asset_contract_v2(token_admin.clone())
        .address();
    let admin = Address::generate(&env);
    let client = Address::generate(&env);
    let artist = Address::generate(&env);
    let platform_wallet = Address::generate(&env);

    token::StellarAssetClient::new(&env, &usdc).mint(&client, &1_000_000);

    let config = env.register_contract(None, MockConfig);
    MockConfigClient::new(&env, &config).init(&admin, &usdc, &platform_wallet);

    let escrow_id = env.register_contract(None, EscrowContract);
    let escrow = EscrowContractClient::new(&env, &escrow_id);

    Fixture {
        commission_id: Bytes::from_slice(&env, b"comm-ttl"),
        env,
        escrow,
        config,
        client,
        artist,
    }
}

impl Fixture<'_> {
    fn escrow_address(&self) -> Address {
        self.escrow.address.clone()
    }

    /// Read the escrow record's live TTL from inside the escrow contract.
    fn record_ttl(&self) -> u32 {
        let id = self.commission_id.clone();
        let env = self.env.clone();
        let address = self.escrow_address();
        env.as_contract(&address, || {
            env.storage()
                .persistent()
                .get_ttl(&DataKey::Escrow(id.clone()))
        })
    }

    fn create(&self) {
        self.escrow.create_escrow(
            &self.commission_id,
            &self.client,
            &self.artist,
            &AMOUNT,
            &self.config,
        );
    }
}

#[test]
fn the_dispute_ttl_defaults_to_the_shared_cross_contract_constant() {
    let f = setup();
    assert_eq!(f.escrow.get_dispute_ttl_ledgers(), 864_000);
    assert_eq!(
        storage::DEFAULT_DISPUTE_TTL_LEDGERS,
        shared::dispute::DEFAULT_DISPUTE_TTL_LEDGERS
    );
}

#[test]
fn the_config_admin_updates_the_dispute_ttl() {
    let f = setup();
    f.escrow.set_dispute_ttl_ledgers(&f.config, &1_200_000);
    assert_eq!(f.escrow.get_dispute_ttl_ledgers(), 1_200_000);

    // The value is persisted in escrow instance storage, not just returned.
    let address = f.escrow_address();
    let env = f.env.clone();
    let stored = env.as_contract(&address, || storage::get_dispute_ttl_ledgers(&env));
    assert_eq!(stored, 1_200_000);
}

#[test]
fn an_updated_dispute_ttl_can_be_changed_again() {
    let f = setup();
    f.escrow.set_dispute_ttl_ledgers(&f.config, &500_000);
    f.escrow.set_dispute_ttl_ledgers(&f.config, &600_000);
    assert_eq!(f.escrow.get_dispute_ttl_ledgers(), 600_000);
}

#[test]
fn invalid_dispute_ttl_values_are_rejected() {
    let f = setup();
    for ledgers in [0u32, 1, 431_999] {
        let err = f
            .escrow
            .try_set_dispute_ttl_ledgers(&f.config, &ledgers)
            .err()
            .unwrap()
            .unwrap();
        assert_eq!(err, EscrowError::InvalidTtl);
    }
    // No rejected value leaked into storage.
    assert_eq!(f.escrow.get_dispute_ttl_ledgers(), 864_000);
    assert_eq!(EscrowError::InvalidTtl as u32, 22);
}

#[test]
fn the_minimum_dispute_ttl_boundary_is_accepted() {
    let f = setup();
    f.escrow.set_dispute_ttl_ledgers(&f.config, &432_000);
    assert_eq!(f.escrow.get_dispute_ttl_ledgers(), 432_000);
}

#[test]
fn the_upper_dispute_ttl_edge_is_accepted() {
    let f = setup();
    f.escrow.set_dispute_ttl_ledgers(&f.config, &u32::MAX);
    assert_eq!(f.escrow.get_dispute_ttl_ledgers(), u32::MAX);
}

#[test]
fn opening_a_dispute_extends_the_record_by_the_configured_ttl() {
    let f = setup();
    f.create();
    let ttl_before = f.record_ttl();

    f.escrow.set_dispute_ttl_ledgers(&f.config, &1_200_000);
    f.escrow.open_dispute(&f.commission_id, &f.client);

    let ttl_after = f.record_ttl();
    assert!(ttl_after > ttl_before);
    // The record was renewed with the configured dispute window, which exceeds
    // both the previous value and the base escrow TTL.
    assert!(ttl_after > 432_000);
}
