//! Pause/unpause admin gating and paused-state blocking (closes #1225).
//!
//! Regression coverage for the #594 pause controls: only the admin stored by
//! `initialize` may toggle the pause flag, and while the flag is set the two
//! guarded entry points (`create_escrow`, `refund_client`) reject calls with
//! `EscrowError::ContractPaused` before any state or funds change.

extern crate std;
use soroban_sdk::{testutils::Address as _, token, Address, Bytes, Env};

use crate::cancellation_tests::{MockConfig, MockConfigClient};
use crate::errors::EscrowError;
use crate::storage::CommissionStatus;
use crate::{EscrowContract, EscrowContractClient};

const AMOUNT: i128 = 10_000;

struct Fixture<'a> {
    env: Env,
    escrow: EscrowContractClient<'a>,
    config: Address,
    usdc: Address,
    admin: Address,
    attacker: Address,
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
    let attacker = Address::generate(&env);
    let client = Address::generate(&env);
    let artist = Address::generate(&env);
    let platform_wallet = Address::generate(&env);

    token::StellarAssetClient::new(&env, &usdc).mint(&client, &1_000_000);

    let config = env.register_contract(None, MockConfig);
    MockConfigClient::new(&env, &config).init(&admin, &usdc, &platform_wallet);

    let escrow_id = env.register_contract(None, EscrowContract);
    let escrow = EscrowContractClient::new(&env, &escrow_id);
    escrow.initialize(&admin);

    Fixture {
        commission_id: Bytes::from_slice(&env, b"comm-pause"),
        env,
        escrow,
        config,
        usdc,
        admin,
        attacker,
        client,
        artist,
    }
}

impl Fixture<'_> {
    fn create(&self) {
        self.escrow.create_escrow(
            &self.commission_id,
            &self.client,
            &self.artist,
            &AMOUNT,
            &self.config,
        );
    }

    fn balance(&self, account: &Address) -> i128 {
        token::Client::new(&self.env, &self.usdc).balance(account)
    }

    fn unauthorized_toggle_error(&self, caller: &Address) -> EscrowError {
        self.escrow.try_pause(caller).err().unwrap().unwrap()
    }
}

#[test]
fn admin_pause_and_unpause_toggle_the_pause_flag() {
    let f = setup();
    assert!(!f.escrow.is_paused());

    f.escrow.pause(&f.admin);
    assert!(f.escrow.is_paused());

    f.escrow.unpause(&f.admin);
    assert!(!f.escrow.is_paused());
}

#[test]
fn a_non_admin_cannot_pause_the_contract() {
    let f = setup();
    assert_eq!(
        f.unauthorized_toggle_error(&f.attacker),
        EscrowError::Unauthorized
    );
}

#[test]
fn a_non_admin_cannot_unpause_the_contract() {
    let f = setup();
    f.escrow.pause(&f.admin);
    let err = f.escrow.try_unpause(&f.attacker).err().unwrap().unwrap();
    assert_eq!(err, EscrowError::Unauthorized);
    // The pause flag survives the rejected toggle attempt.
    assert!(f.escrow.is_paused());
}

#[test]
fn pause_is_unavailable_before_initialize_stores_an_admin() {
    let env = Env::default();
    env.mock_all_auths();
    let escrow_id = env.register_contract(None, EscrowContract);
    let escrow = EscrowContractClient::new(&env, &escrow_id);

    assert!(!escrow.is_paused());
    let err = escrow
        .try_pause(&Address::generate(&env))
        .err()
        .unwrap()
        .unwrap();
    assert_eq!(err, EscrowError::Unauthorized);
}

#[test]
fn initialize_can_only_store_an_admin_once() {
    let f = setup();
    let err = f.escrow.try_initialize(&f.attacker).err().unwrap().unwrap();
    assert_eq!(err, EscrowError::AlreadyExists);
    // The original admin still owns the pause controls afterwards.
    f.escrow.pause(&f.admin);
    assert!(f.escrow.is_paused());
}

#[test]
fn a_paused_contract_rejects_create_escrow() {
    let f = setup();
    f.escrow.pause(&f.admin);
    let err = f
        .escrow
        .try_create_escrow(&f.commission_id, &f.client, &f.artist, &AMOUNT, &f.config)
        .err()
        .unwrap()
        .unwrap();
    assert_eq!(err, EscrowError::ContractPaused);
    // Nothing was persisted by the rejected call.
    let err = f
        .escrow
        .try_get_escrow(&f.commission_id)
        .err()
        .unwrap()
        .unwrap();
    assert_eq!(err, EscrowError::NotFound);
}

#[test]
fn a_paused_contract_rejects_refund_client() {
    let f = setup();
    f.create();
    f.escrow.pause(&f.admin);

    let err = f
        .escrow
        .try_refund_client(&f.commission_id, &f.config)
        .err()
        .unwrap()
        .unwrap();
    assert_eq!(err, EscrowError::ContractPaused);
    assert_eq!(
        f.escrow.get_escrow(&f.commission_id).status,
        CommissionStatus::Locked
    );
}

#[test]
fn unpausing_restores_create_and_refund_operations() {
    let f = setup();
    f.create();
    f.escrow.pause(&f.admin);
    f.escrow.unpause(&f.admin);

    let second_id = Bytes::from_slice(&f.env, b"comm-after-pause");
    let before = f.balance(&f.client);
    f.escrow
        .create_escrow(&second_id, &f.client, &f.artist, &AMOUNT, &f.config);
    f.escrow.refund_client(&f.commission_id, &f.config);
    f.escrow.refund_client(&second_id, &f.config);

    assert_eq!(f.balance(&f.client), before + AMOUNT);
    assert_eq!(
        f.escrow.get_escrow(&f.commission_id).status,
        CommissionStatus::Refunded
    );
    assert_eq!(
        f.escrow.get_escrow(&second_id).status,
        CommissionStatus::Refunded
    );
}
