extern crate std;

use crate::errors::EscrowError;
use crate::EscrowContract;
use crate::EscrowContractClient;
use shared::health::AlertConfig;
use soroban_sdk::testutils::Address as _;
use soroban_sdk::{Address, Env};

fn valid_alert_config() -> AlertConfig {
    AlertConfig {
        degraded_error_bps: 100,
        unhealthy_error_bps: 500,
        stall_ledgers: 17_280,
        alert_cooldown_ledgers: 60,
        alerting_enabled: true,
    }
}

#[test]
fn escrow_config_error_codes_are_stable() {
    assert_eq!(EscrowError::InvalidAlertConfig as u32, 23);
    assert_eq!(EscrowError::InvalidRollbackTrigger as u32, 24);
}

#[test]
fn set_alert_config_rejects_each_invalid_arm_with_typed_error() {
    let env = Env::default();
    env.mock_all_auths();
    let contract_id = env.register_contract(None, EscrowContract);
    let client = EscrowContractClient::new(&env, &contract_id);
    let admin = Address::generate(&env);
    client.initialize(&admin);

    let mut cases = std::vec::Vec::new();

    let mut degraded_above_max = valid_alert_config();
    degraded_above_max.degraded_error_bps = 10_001;
    cases.push(degraded_above_max);

    let mut unhealthy_above_max = valid_alert_config();
    unhealthy_above_max.unhealthy_error_bps = 10_001;
    cases.push(unhealthy_above_max);

    let mut inverted = valid_alert_config();
    inverted.degraded_error_bps = 600;
    inverted.unhealthy_error_bps = 500;
    cases.push(inverted);

    let mut zero_stall = valid_alert_config();
    zero_stall.stall_ledgers = 0;
    cases.push(zero_stall);

    let mut zero_cooldown = valid_alert_config();
    zero_cooldown.alert_cooldown_ledgers = 0;
    cases.push(zero_cooldown);

    for config in cases {
        let result = client.try_set_alert_config(&admin, &config);
        assert_eq!(result, Err(Ok(EscrowError::InvalidAlertConfig)));
    }

    // A valid config still succeeds.
    let ok = client.try_set_alert_config(&admin, &valid_alert_config());
    assert_eq!(ok, Ok(Ok(())));
}

#[test]
fn set_rollback_trigger_rejects_out_of_range_with_typed_error() {
    let env = Env::default();
    env.mock_all_auths();
    let contract_id = env.register_contract(None, EscrowContract);
    let client = EscrowContractClient::new(&env, &contract_id);
    let admin = Address::generate(&env);
    client.initialize(&admin);

    assert_eq!(
        client.try_set_rollback_trigger(&admin, &0),
        Err(Ok(EscrowError::InvalidRollbackTrigger))
    );
    assert_eq!(
        client.try_set_rollback_trigger(&admin, &10_001),
        Err(Ok(EscrowError::InvalidRollbackTrigger))
    );

    // Boundary values are accepted.
    assert_eq!(client.try_set_rollback_trigger(&admin, &1), Ok(Ok(())));
    assert_eq!(
        client.try_set_rollback_trigger(&admin, &10_000),
        Ok(Ok(()))
    );
}
