//! Proposal expiry behaviour (#1221) and invalid config bounds (#1222).
use multi_sig::types::{ProposalStatus, MAX_EXPIRY_LEDGERS, MAX_SIGNERS};
use multi_sig::{errors::MultiSigError as E, MultiSigContract, MultiSigContractClient as Client};
use soroban_sdk::{testutils::Address as _, testutils::Ledger, Address, Bytes, Env, Vec};

fn addrs(env: &Env, n: u32) -> Vec<Address> {
    let mut out = Vec::new(env);
    (0..n).for_each(|_| out.push_back(Address::generate(env)));
    out
}

fn err<T, X: core::fmt::Debug>(r: Result<T, Result<E, X>>) -> E {
    r.err().unwrap().unwrap()
}

fn setup<'a>() -> (Env, Client<'a>, Address, Vec<Address>) {
    let env = Env::default();
    env.mock_all_auths();
    let c = Client::new(&env, &env.register_contract(None, MultiSigContract));
    let admin = Address::generate(&env);
    c.initialize(&admin);
    let signers = addrs(&env, 3);
    (env, c, admin, signers)
}

#[test]
fn proposal_expires_at_deadline() {
    let (env, c, admin, s) = setup();
    c.configure(&admin, &s, &2, &100);
    let id = Bytes::from_slice(&env, b"p-1");
    c.open_proposal(&admin, &id, &Bytes::from_slice(&env, b"act"));
    assert_eq!(err(c.try_expire_proposal(&id, &admin)), E::NotExpired);
    let signer = s.get(0).unwrap();
    env.ledger().with_mut(|l| l.sequence_number += 100);
    assert_eq!(err(c.try_approve(&id, &signer)), E::ProposalExpired);
    assert_eq!(err(c.try_finalize(&id, &admin)), E::ProposalExpired);
    assert_eq!(c.expire_proposal(&id, &admin), ProposalStatus::Expired);
    assert_eq!(err(c.try_expire_proposal(&id, &admin)), E::ProposalClosed);
}

#[test]
fn invalid_config_is_rejected() {
    let (env, c, admin, s) = setup();
    let bad =
        |signers: &Vec<Address>, t: u32, exp: u32| err(c.try_configure(&admin, signers, &t, &exp));
    let mut dup = s.clone();
    dup.push_back(s.get(0).unwrap());
    let too_many = addrs(&env, MAX_SIGNERS + 1);
    assert_eq!(bad(&too_many, 2, 100), E::InvalidSigners);
    assert_eq!(bad(&dup, 2, 100), E::InvalidSigners);
    assert_eq!(bad(&s, 1, 100), E::InvalidThreshold);
    assert_eq!(bad(&s, 4, 100), E::InvalidThreshold);
    assert_eq!(bad(&s, 2, 0), E::InvalidExpiry);
    assert_eq!(bad(&s, 2, MAX_EXPIRY_LEDGERS + 1), E::InvalidExpiry);
}
