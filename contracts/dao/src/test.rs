extern crate std;

use crate::{storage, Dao, DaoClient, DaoError};
use soroban_sdk::testutils::{Address as _, Ledger as _};
use soroban_sdk::{Address, Env};

#[test]
fn second_initialize_is_rejected() {
    let env = Env::default();
    env.mock_all_auths();
    let contract_id = env.register_contract(None, Dao);
    let client = DaoClient::new(&env, &contract_id);
    let admin = Address::generate(&env);
    let attacker = Address::generate(&env);

    client.initialize(&admin);
    assert_eq!(
        client.try_initialize(&attacker),
        Err(Ok(DaoError::AlreadyInitialized))
    );
}

#[test]
fn reinitialize_cannot_reset_counter_or_overwrite_admin() {
    let env = Env::default();
    env.mock_all_auths();
    let contract_id = env.register_contract(None, Dao);
    let client = DaoClient::new(&env, &contract_id);
    let admin = Address::generate(&env);
    let attacker = Address::generate(&env);
    let creator = Address::generate(&env);
    let voter = Address::generate(&env);

    client.initialize(&admin);

    let first = client.create_proposal(&creator, &10, &20);
    let second_before = client.create_proposal(&creator, &10, &20);
    assert_ne!(first, second_before);

    env.ledger().with_mut(|l| l.timestamp = 10);
    env.as_contract(&contract_id, || {
        storage::write_token_balance(&env, &voter, 100);
    });
    client.snapshot_proposal(&first, &voter);
    client.vote(&first, &voter, &true);

    // A second initialize from any caller must fail and leave state untouched.
    assert_eq!(
        client.try_initialize(&attacker),
        Err(Ok(DaoError::AlreadyInitialized))
    );

    // Admin was not overwritten.
    assert_eq!(client.get_admin(), Some(admin));

    // Existing proposal and its vote remain intact.
    let stored = client.get_proposal(&first).unwrap();
    assert_eq!(stored.yes_weight, 100);

    // The proposal counter continued instead of resetting to zero.
    let third = client.create_proposal(&creator, &30, &40);
    assert_ne!(third, first);
    assert_ne!(third, second_before);
    assert!(client.get_proposal(&third).is_some());
}
