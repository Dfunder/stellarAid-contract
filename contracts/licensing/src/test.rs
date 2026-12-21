extern crate std;

use crate::{LicensingError, LicensingMarketplace, LicensingMarketplaceClient, LicenseType};
use soroban_sdk::testutils::Address as _;
use soroban_sdk::{Address, Env, String};

fn new_license(env: &Env, client: &LicensingMarketplaceClient, owner: &Address, licensee: &Address) -> u64 {
    client.create_license(
        owner,
        licensee,
        &String::from_str(env, "asset-1"),
        &LicenseType::Commercial,
        &0,
        &false,
        &0,
        &Address::generate(env),
        &0,
    )
}

#[test]
fn second_initialize_is_rejected() {
    let env = Env::default();
    env.mock_all_auths();
    let contract_id = env.register_contract(None, LicensingMarketplace);
    let client = LicensingMarketplaceClient::new(&env, &contract_id);
    let admin = Address::generate(&env);
    let attacker = Address::generate(&env);

    client.initialize(&admin);
    let second = client.try_initialize(&attacker);
    assert_eq!(second, Err(Ok(LicensingError::AlreadyInitialized)));
}

#[test]
fn reinitialize_cannot_reset_counters_or_overwrite_admin() {
    let env = Env::default();
    env.mock_all_auths();
    let contract_id = env.register_contract(None, LicensingMarketplace);
    let client = LicensingMarketplaceClient::new(&env, &contract_id);
    let admin = Address::generate(&env);
    let attacker = Address::generate(&env);
    let owner = Address::generate(&env);
    let licensee = Address::generate(&env);

    client.initialize(&admin);
    let first_id = new_license(&env, &client, &owner, &licensee);
    assert_eq!(first_id, 1);

    // A second initialize from any caller must fail and leave state untouched.
    assert_eq!(
        client.try_initialize(&attacker),
        Err(Ok(LicensingError::AlreadyInitialized))
    );

    // Existing record is still readable.
    let record = client.get_license(&first_id);
    assert_eq!(record.id, 1);

    // The id counter continued instead of resetting to zero.
    let second_id = new_license(&env, &client, &owner, &licensee);
    assert_eq!(second_id, 2);

    // The original admin is still the stored admin.
    let dispute_id = client.raise_dispute(
        &owner,
        &first_id,
        &String::from_str(&env, "misuse"),
    );
    assert_eq!(dispute_id, 1);
    assert_eq!(
        client.try_resolve_dispute(&attacker, &dispute_id, &crate::DisputeOutcome::Settled),
        Err(Ok(LicensingError::Unauthorized))
    );
    client.resolve_dispute(&admin, &dispute_id, &crate::DisputeOutcome::Settled);
}
