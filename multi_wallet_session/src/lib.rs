#![no_std]
use soroban_sdk::{contract, contractimpl, log, Address, Env, Symbol};

mod data_types;
use crate::data_types::{DataKey, SessionProfile};

#[contract]
pub struct MultiWalletSessionContract;

#[contractimpl]
impl MultiWalletSessionContract {
    /// Connects or switches to a new wallet address for an active on-chain session state wrapper.
    pub fn switch_wallet(env: Env, user: Address, new_wallet: Address, network: Symbol) {
        // Strict Task Validation: Ensure the transaction call is authentically signed by the target wallet
        new_wallet.require_auth();

        // 1. Mid-flow Guard Check: If the previous wallet was locked mid-transaction (e.g., incomplete multi-sig split escrow)
        if env
            .storage()
            .persistent()
            .has(&DataKey::IsFlowLocked(user.clone()))
        {
            let is_locked: bool = env
                .storage()
                .persistent()
                .get(&DataKey::IsFlowLocked(user.clone()))
                .unwrap();
            if is_locked {
                log!(&env, "CRITICAL ERROR: Cannot switch wallets. Active transaction pipeline is locked mid-flow.");
                panic!(
                    "Session is currently pipeline-locked. Complete or revert active flows first."
                );
            }
        }

        #[cfg(test)]
        mod test {
            extern crate std;

            use soroban_sdk::{
                testutils::{Address as _, Ledger},
                Address, Env, Symbol,
            };

            use crate::{DataKey, MultiWalletSessionContract, MultiWalletSessionContractClient, SessionProfile};

            struct Fixture<'a> {
                env: Env,
                contract_id: Address,
                client: MultiWalletSessionContractClient<'a>,
                user: Address,
                wallet: Address,
            }

            fn setup<'a>() -> Fixture<'a> {
                let env = Env::default();
                env.mock_all_auths();
                let user = Address::generate(&env);
                let wallet = Address::generate(&env);
                let contract_id = env.register_contract(None, MultiWalletSessionContract);
                let client = MultiWalletSessionContractClient::new(&env, &contract_id);

                Fixture {
                    env,
                    contract_id,
                    client,
                    user,
                    wallet,
                }
            }

            fn testnet(env: &Env) -> Symbol {
                Symbol::new(env, "testnet")
            }

            fn stored_session(f: &Fixture<'_>) -> Option<SessionProfile> {
                f.env.as_contract(&f.contract_id, || {
                    f.env
                        .storage()
                        .persistent()
                        .get(&DataKey::ActiveSession(f.user.clone()))
                })
            }

            fn stored_lock(f: &Fixture<'_>) -> Option<bool> {
                f.env.as_contract(&f.contract_id, || {
                    f.env
                        .storage()
                        .persistent()
                        .get(&DataKey::IsFlowLocked(f.user.clone()))
                })
            }

            #[test]
            fn connects_and_switches_to_a_new_wallet() {
                let f = setup();
                let first = f.wallet.clone();
                f.client.switch_wallet(&f.user, &first, &testnet(&f.env));

                let first_session = stored_session(&f).unwrap();
                assert_eq!(first_session.wallet_address, first);
                assert_eq!(first_session.network_passphrase, testnet(&f.env));
                assert_eq!(first_session.last_active_ledger, f.env.ledger().sequence());

                let second = Address::generate(&f.env);
                f.client
                    .switch_wallet(&f.user, &second, &testnet(&f.env));

                let current_session = stored_session(&f).unwrap();
                assert_eq!(current_session.wallet_address, second);
                assert_eq!(current_session.network_passphrase, testnet(&f.env));
            }

            #[test]
            fn a_locked_session_cannot_switch_wallets() {
                let f = setup();
                f.client
                    .switch_wallet(&f.user, &f.wallet, &testnet(&f.env));
                f.client.set_flow_lock(&f.user, &f.wallet, &true);

                let replacement = Address::generate(&f.env);
                assert!(f
                    .client
                    .try_switch_wallet(&f.user, &replacement, &testnet(&f.env))
                    .is_err());
                assert_eq!(
                    stored_session(&f).unwrap().wallet_address,
                    f.wallet
                );
                assert_eq!(stored_lock(&f), Some(true));
            }

            #[test]
            fn flow_lock_requires_the_active_wallet_and_an_existing_session() {
                let f = setup();
                let missing_session_wallet = Address::generate(&f.env);
                assert!(f
                    .client
                    .try_set_flow_lock(&f.user, &missing_session_wallet, &true)
                    .is_err());

                f.client
                    .switch_wallet(&f.user, &f.wallet, &testnet(&f.env));
                let mismatched_wallet = Address::generate(&f.env);
                assert!(f
                    .client
                    .try_set_flow_lock(&f.user, &mismatched_wallet, &true)
                    .is_err());
                assert_eq!(stored_lock(&f), None);
            }

            #[test]
            fn unlocking_allows_a_wallet_switch() {
                let f = setup();
                f.client
                    .switch_wallet(&f.user, &f.wallet, &testnet(&f.env));
                f.client.set_flow_lock(&f.user, &f.wallet, &true);
                f.client.set_flow_lock(&f.user, &f.wallet, &false);

                let replacement = Address::generate(&f.env);
                f.client
                    .switch_wallet(&f.user, &replacement, &testnet(&f.env));
                assert_eq!(
                    stored_session(&f).unwrap().wallet_address,
                    replacement
                );
            }

            #[test]
            fn disconnect_clears_the_session_and_lock() {
                let f = setup();
                f.client
                    .switch_wallet(&f.user, &f.wallet, &testnet(&f.env));
                f.client.set_flow_lock(&f.user, &f.wallet, &true);
                f.client
                    .disconnect_wallet(&f.user, &f.wallet);

                assert_eq!(stored_session(&f), None);
                assert_eq!(stored_lock(&f), None);

                let replacement = Address::generate(&f.env);
                f.client
                    .switch_wallet(&f.user, &replacement, &testnet(&f.env));
                assert_eq!(
                    stored_session(&f).unwrap().wallet_address,
                    replacement
                );
            }

            #[test]
            fn a_mismatched_network_is_rejected_without_replacing_the_session() {
                let f = setup();
                f.client
                    .switch_wallet(&f.user, &f.wallet, &testnet(&f.env));
                let replacement = Address::generate(&f.env);

                assert!(f
                    .client
                    .try_switch_wallet(&f.user, &replacement, &Symbol::new(&f.env, "mainnet"))
                    .is_err());
                assert_eq!(
                    stored_session(&f).unwrap().wallet_address,
                    f.wallet
                );
            }
        }

        // 2. Clear previous wallet-specific states (State Isolation Cleanup)
        if env
            .storage()
            .persistent()
            .has(&DataKey::ActiveSession(user.clone()))
        {
            env.storage()
                .persistent()
                .remove(&DataKey::ActiveSession(user.clone()));
            log!(&env, "Previous wallet session purged successfully.");
        }

        // 3. Network Re-verification: Enforce network boundary rules
        let expected_network = Symbol::new(&env, "testnet");
        if network != expected_network {
            panic!("Network verification handshake failed. Target network passphrase misaligned.");
        }

        // 4. Save the new isolated structural session mapping data profile
        let session = SessionProfile {
            wallet_address: new_wallet.clone(),
            network_passphrase: network,
            last_active_ledger: env.ledger().sequence(),
        };

        env.storage()
            .persistent()
            .set(&DataKey::ActiveSession(user), &session);
        log!(
            &env,
            "Successfully switched session execution context to new wallet address."
        );
    }

    /// Explicitly locks or unlocks a session state during high-risk multi-stage pipelines (e.g., donation pool splits)
    pub fn set_flow_lock(env: Env, user: Address, wallet: Address, lock_state: bool) {
        wallet.require_auth();

        // Assert that the request vector aligns perfectly with the logged session data instance
        if let Some(session) = env
            .storage()
            .persistent()
            .get::<_, SessionProfile>(&DataKey::ActiveSession(user.clone()))
        {
            if session.wallet_address != wallet {
                panic!("Mismatched executing wallet validation parameters.");
            }
        } else {
            panic!("No active wallet connection session found for user.");
        }

        env.storage()
            .persistent()
            .set(&DataKey::IsFlowLocked(user), &lock_state);
    }

    /// Clear all active sessions explicitly (Disconnect Workflow)
    pub fn disconnect_wallet(env: Env, user: Address, wallet: Address) {
        wallet.require_auth();

        env.storage()
            .persistent()
            .remove(&DataKey::ActiveSession(user.clone()));
        env.storage()
            .persistent()
            .remove(&DataKey::IsFlowLocked(user));
        log!(
            &env,
            "Session dropped cleanly. All volatile storage flags cleared."
        );
    }
}
