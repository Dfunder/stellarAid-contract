//! Duplicate approvals and signer authorization (#1220).
use multi_sig::{errors::MultiSigError as E, types::ProposalStatus};
use multi_sig::{MultiSigContract, MultiSigContractClient};
use soroban_sdk::{testutils::Address as _, vec, Address, Bytes, Env};

#[test]
fn duplicate_and_unauthorized_approvals_are_rejected() {
    let env = Env::default();
    env.mock_all_auths();
    let c = MultiSigContractClient::new(&env, &env.register_contract(None, MultiSigContract));
    let (admin, outsider) = (Address::generate(&env), Address::generate(&env));
    let (s1, s2, s3) = (
        Address::generate(&env),
        Address::generate(&env),
        Address::generate(&env),
    );
    c.initialize(&admin);
    c.configure(&admin, &vec![&env, s1.clone(), s2.clone(), s3], &2, &100);
    let id = Bytes::from_slice(&env, b"p-1");
    c.open_proposal(&admin, &id, &Bytes::from_slice(&env, b"act"));

    c.approve(&id, &s1);
    let dup = c.try_approve(&id, &s1).err().unwrap().unwrap();
    assert_eq!(dup, E::DuplicateSigner);
    assert_eq!(c.get_signature_count(&id), 1);

    let stranger = c.try_approve(&id, &outsider).err().unwrap().unwrap();
    assert_eq!(stranger, E::NotASigner);
    assert!(!c.has_approved(&id, &outsider));

    let early = c.try_finalize(&id, &admin).err().unwrap().unwrap();
    assert_eq!(early, E::ThresholdNotMet);

    c.approve(&id, &s2);
    assert_eq!(c.finalize(&id, &admin), ProposalStatus::Approved);
    let late = c.try_approve(&id, &s1).err().unwrap().unwrap();
    assert_eq!(late, E::ProposalClosed);
}
