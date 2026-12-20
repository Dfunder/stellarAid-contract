#[cfg(test)]
mod test {
    use super::*;
    use soroban_sdk::testutils::Address as _;
    use soroban_sdk::{Env, symbol};

    fn env() -> Env {
        Env::default()
    }

    #[test]
    fn initialize_sets_admin() {
        let env = env();
        let contract_id = env.register_contract(None, CreatorGrants);
        let client = CreatorGrantsClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        client.initialize(&admin);
        assert_eq!(client.admin(), Some(admin));
    }

    #[test]
    fn create_then_award_then_claim_grant() {
        let env = env();
        let contract_id = env.register_contract(None, CreatorGrants);
        let client = CreatorGrantsClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        client.initialize(&admin);
        let now = env.ledger().timestamp();
        let id = client.create_grant(
            &creator,
            &symbol!("title"),
            &symbol!("desc"),
            1000,
            now + 1000,
        );
        assert!(id.is_ok());
        let id = id.unwrap();
        client.award_grant(&admin, &id, &recipient).unwrap();
        client.claim_grant(&recipient, &id).unwrap();
        let grant = client.get_grant(&id).unwrap();
        assert_eq!(grant.status, GrantStatus::Claimed);
    }

    #[test]
    fn expired_grant_cannot_be_claimed() {
        let env = env();
        let contract_id = env.register_contract(None, CreatorGrants);
        let client = CreatorGrantsClient::new(&env, &contract_id);
        let admin = Address::generate(&env);
        let creator = Address::generate(&env);
        let recipient = Address::generate(&env);
        client.initialize(&admin);
        let now = env.ledger().timestamp();
        let id = client
            .create_grant(&creator, &symbol!("t"), &symbol!("d"), 1000, now + 1000)
            .unwrap();
        client.award_grant(&admin, &id, &recipient).unwrap();
        // Move time past the deadline.
        env.ledger().set_timestamp(now + 2000);
        let result = client.claim_grant(&recipient, &id);
        assert!(result.is_err());
    }
}
