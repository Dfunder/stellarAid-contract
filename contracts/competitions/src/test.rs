extern crate std;

use crate::storage::{MAX_ENTRANTS, PERSISTENT_TTL_LEDGERS};
use crate::{CompetitionError, Competitions, CompetitionsClient};
use soroban_sdk::testutils::{Address as _, Ledger as _};
use soroban_sdk::{Address, Env, Symbol};

#[test]
fn enter_is_capped_at_max_entrants() {
    let env = Env::default();
    env.mock_all_auths();
    let contract_id = env.register_contract(None, Competitions);
    let client = CompetitionsClient::new(&env, &contract_id);
    let creator = Address::generate(&env);
    let id = client.create_competition(&creator, &Symbol::new(&env, "cup"));

    for _ in 0..MAX_ENTRANTS {
        let entrant = Address::generate(&env);
        client.enter_competition(&id, &entrant);
    }

    let extra = Address::generate(&env);
    assert_eq!(
        client.try_enter_competition(&id, &extra),
        Err(Ok(CompetitionError::EntrantLimitReached))
    );

    let comp = client.get_competition(&id).unwrap();
    assert_eq!(comp.entries.len(), MAX_ENTRANTS);
}

#[test]
fn host_limit_accepts_exactly_max_entrants() {
    let env = Env::default();
    env.mock_all_auths();
    let contract_id = env.register_contract(None, Competitions);
    let client = CompetitionsClient::new(&env, &contract_id);
    let creator = Address::generate(&env);
    let id = client.create_competition(&creator, &Symbol::new(&env, "cup"));

    let mut last = Address::generate(&env);
    for _ in 0..MAX_ENTRANTS {
        last = Address::generate(&env);
        client.enter_competition(&id, &last);
    }

    let comp = client.get_competition(&id).unwrap();
    assert_eq!(comp.entries.len(), MAX_ENTRANTS);
    assert!(comp.entries.contains_key(last));
}

#[test]
fn competition_record_survives_more_than_ninety_days() {
    let env = Env::default();
    env.mock_all_auths();
    let contract_id = env.register_contract(None, Competitions);
    let client = CompetitionsClient::new(&env, &contract_id);
    let creator = Address::generate(&env);
    let id = client.create_competition(&creator, &Symbol::new(&env, "cup"));

    // 90 days at 5 seconds per ledger is 1,555,200 ledgers.
    let ninety_days_ledgers: u32 = 90 * 24 * 60 * 60 / 5;
    assert!(PERSISTENT_TTL_LEDGERS > ninety_days_ledgers);
    env.ledger()
        .with_mut(|l| l.sequence_number += ninety_days_ledgers + 1_000);

    let comp = client.get_competition(&id);
    assert!(comp.is_some(), "competition record must stay live past 90 days");
    assert_eq!(comp.unwrap().creator, creator);
}
