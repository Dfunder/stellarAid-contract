//! Quality-score bounds / weighting (#1215) and unauthorized reviewer/admin actions (#1216).
//! Weights: originality 30, technique 30, consistency 20, presentation 20.
use soroban_sdk::{testutils::Address as _, Address, Env, String};
use verification::errors::VerificationError as E;
use verification::{types::BadgeType, types::QualityScore, Verification, VerificationClient};

fn setup<'a>() -> (Env, VerificationClient<'a>, Address, String) {
    let env = Env::default();
    env.mock_all_auths();
    let client = VerificationClient::new(&env, &env.register_contract(None, Verification));
    let reviewer = Address::generate(&env);
    client.initialize(&Address::generate(&env), &70, &1, &1000, &3);
    client.add_reviewer(&reviewer);
    let text = String::from_str(&env, "ipfs://p");
    (env, client, reviewer, text)
}

fn score(originality: u32, technique: u32, consistency: u32, presentation: u32) -> Result<u32, E> {
    let (env, client, rev, uri) = setup();
    let artist = Address::generate(&env);
    client.submit_portfolio(&artist, &uri, &1);
    client.start_review(&rev, &artist);
    let q = QualityScore {
        originality,
        technique,
        consistency,
        presentation,
    };
    let res = client.try_review_portfolio(&rev, &artist, &q, &uri);
    res.map(|r| r.unwrap()).map_err(|e| e.unwrap())
}

#[test]
fn score_bounds_and_weighted_overall() {
    assert_eq!(score(101, 0, 0, 0), Err(E::InvalidScore));
    assert_eq!(score(0, 0, 0, 101), Err(E::InvalidScore));
    assert_eq!(score(100, 100, 100, 100), Ok(100));
    assert_eq!(score(100, 0, 0, 0), Ok(30));
    assert_eq!(score(0, 0, 100, 100), Ok(40));
}

#[test]
fn non_reviewers_and_removed_reviewers_are_rejected() {
    let (env, c, rev, text) = setup();
    let (artist, outsider) = (Address::generate(&env), Address::generate(&env));
    c.submit_portfolio(&artist, &text, &1);
    let r = c.try_start_review(&outsider, &artist);
    assert_eq!(r.err().unwrap().unwrap(), E::Unauthorized);
    let r = c.try_issue_badge(&outsider, &artist, &BadgeType::TopRated, &0, &text);
    assert_eq!(r.err().unwrap().unwrap(), E::Unauthorized);
    c.remove_reviewer(&rev);
    let r = c.try_start_review(&rev, &artist);
    assert_eq!(r.err().unwrap().unwrap(), E::Unauthorized);
}
