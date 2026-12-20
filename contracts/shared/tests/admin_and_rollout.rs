//! shared::admin two-step transfer (#1213) and shared::rollout canary / flag cap (#1214).
use shared::{admin, rollout, AdminError as E};
use soroban_sdk::{contract, symbol_short as s, testutils::Address as _, Address, Env};

#[contract]
struct Host;

fn run(f: impl FnOnce(&Env, &dyn Fn() -> Address)) {
    let env = Env::default();
    env.mock_all_auths();
    let id = env.register_contract(None, Host);
    env.as_contract(&id, || f(&env, &|| Address::generate(&env)));
}

#[test]
fn two_step_transfer_flow() {
    run(|env, new| {
        let (old, a, b) = (new(), new(), new());
        assert_eq!(admin::propose(env, &old, &old), Err(E::InvalidTarget));
        admin::propose(env, &old, &a).unwrap();
        admin::propose(env, &old, &b).unwrap(); // replaces the earlier proposal
        assert_eq!(admin::accept(env, &old, &a), Err(E::Unauthorized));
        admin::cancel(env, &old).unwrap();
        assert_eq!(admin::accept(env, &old, &b), Err(E::NoPendingTransfer));
        admin::propose(env, &old, &b).unwrap();
        admin::accept(env, &old, &b).unwrap();
        assert_eq!(admin::pending_admin(env), None);
    });
}

#[test]
fn canary_routing_follows_bps() {
    run(|env, new| {
        let user = new();
        assert!(!rollout::route_to_canary(env, &user));
        rollout::set_canary_deployment(env, new(), new(), 10_000);
        assert!(rollout::route_to_canary(env, &user));
        rollout::set_canary_bps(env, 0);
        assert!(!rollout::route_to_canary(env, &user));
    });
}

#[test]
#[should_panic]
fn third_flag_exceeds_cap_of_two() {
    run(|env, _| {
        rollout::set_flag_cap(env, 2).unwrap();
        for f in [s!("a"), s!("a"), s!("b"), s!("c")] {
            rollout::set_feature_flag(env, &f, true);
        }
    });
}
