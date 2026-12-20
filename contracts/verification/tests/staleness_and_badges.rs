//! Portfolio staleness / flag_update_required (#1217) and badge issuance, expiry, revocation (#1218).
use soroban_sdk::{testutils::Address as _, testutils::Ledger, Address, Env, String};
use verification::errors::VerificationError as E;
use verification::types::{BadgeType::TopRated, PortfolioStatus, QualityScore};
use verification::{Verification, VerificationClient};

fn setup<'a>() -> (Env, VerificationClient<'a>, Address, Address) {
    let env = Env::default();
    env.mock_all_auths();
    let c = VerificationClient::new(&env, &env.register_contract(None, Verification));
    let (rev, artist) = (Address::generate(&env), Address::generate(&env));
    c.initialize(&Address::generate(&env), &70, &1, &1000, &3);
    c.add_reviewer(&rev);
    (env, c, rev, artist)
}

#[test]
fn verified_portfolio_goes_stale_after_interval() {
    let (env, c, rev, artist) = setup();
    let text = String::from_str(&env, "ipfs://p");
    c.submit_portfolio(&artist, &text, &1);
    c.start_review(&rev, &artist);
    let full = QualityScore {
        originality: 100,
        technique: 100,
        consistency: 100,
        presentation: 100,
    };
    c.review_portfolio(&rev, &artist, &full, &text);
    let not_due = c.try_flag_update_required(&artist).err().unwrap().unwrap();
    assert_eq!(not_due, E::UpdateNotDue);
    env.ledger().with_mut(|l| l.sequence_number += 1001);
    assert!(!c.is_verified(&artist) && c.requires_update(&artist));
    c.flag_update_required(&artist);
    assert!(c.get_portfolio(&artist).status == PortfolioStatus::UpdateRequired);
}

#[test]
fn badge_expires_renews_and_revokes() {
    let (env, c, rev, artist) = setup();
    let text = String::from_str(&env, "reason");
    c.issue_badge(&rev, &artist, &TopRated, &100, &text);
    assert!(c.is_badge_active(&artist, &TopRated));
    env.ledger().with_mut(|l| l.sequence_number += 101);
    assert!(!c.is_badge_active(&artist, &TopRated));
    c.issue_badge(&rev, &artist, &TopRated, &0, &text); // renewal that never expires
    assert!(c.is_badge_active(&artist, &TopRated));
    c.revoke_badge(&rev, &artist, &TopRated, &text);
    assert!(!c.is_badge_active(&artist, &TopRated));
    let twice = c.try_revoke_badge(&rev, &artist, &TopRated, &text);
    assert_eq!(twice.err().unwrap().unwrap(), E::BadgeAlreadyRevoked);
}
