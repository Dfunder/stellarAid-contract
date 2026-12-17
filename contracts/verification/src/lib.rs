#![no_std]
use soroban_sdk::{contract, contractimpl, symbol_short, Address, Env, String, Vec};

pub mod errors;
pub mod types;

#[cfg(test)]
mod test;

use errors::VerificationError;
use types::{
    Badge, BadgeAction, BadgeEvent, BadgeStatus, BadgeType, DataKey, Portfolio, PortfolioStatus,
    QualityScore, ReviewOutcome, VerificationRecord,
};

/// Weights applied to each quality criterion; they sum to 100 so the blended
/// score stays on the same 0..=100 scale as the individual marks.
const WEIGHT_ORIGINALITY: u32 = 30;
const WEIGHT_TECHNIQUE: u32 = 30;
const WEIGHT_CONSISTENCY: u32 = 20;
const WEIGHT_PRESENTATION: u32 = 20;

#[contract]
pub struct Verification;

fn has_admin(env: &Env) -> bool {
    env.storage().instance().has(&DataKey::Admin)
}

fn get_admin(env: &Env) -> Result<Address, VerificationError> {
    env.storage()
        .instance()
        .get(&DataKey::Admin)
        .ok_or(VerificationError::NotInitialized)
}

fn require_admin(env: &Env) -> Result<Address, VerificationError> {
    let admin = get_admin(env)?;
    admin.require_auth();
    Ok(admin)
}

fn require_reviewer(env: &Env, reviewer: &Address) -> Result<(), VerificationError> {
    if !has_admin(env) {
        return Err(VerificationError::NotInitialized);
    }
    let is_admin = get_admin(env)? == *reviewer;
    if !is_admin
        && !env
            .storage()
            .instance()
            .has(&DataKey::Reviewer(reviewer.clone()))
    {
        return Err(VerificationError::Unauthorized);
    }
    reviewer.require_auth();
    Ok(())
}

fn get_u32(env: &Env, key: &DataKey) -> u32 {
    env.storage().instance().get(key).unwrap_or(0)
}

fn load_portfolio(env: &Env, artist: &Address) -> Result<Portfolio, VerificationError> {
    env.storage()
        .persistent()
        .get(&DataKey::Portfolio(artist.clone()))
        .ok_or(VerificationError::PortfolioNotFound)
}

fn save_portfolio(env: &Env, portfolio: &Portfolio) {
    env.storage()
        .persistent()
        .set(&DataKey::Portfolio(portfolio.artist.clone()), portfolio);
}

fn push_history(env: &Env, artist: &Address, record: VerificationRecord) {
    let key = DataKey::History(artist.clone());
    let mut history: Vec<VerificationRecord> = env
        .storage()
        .persistent()
        .get(&key)
        .unwrap_or_else(|| Vec::new(env));
    let limit = get_u32(env, &DataKey::HistoryLimit);
    while history.len() >= limit {
        history.pop_front();
    }
    history.push_back(record);
    env.storage().persistent().set(&key, &history);
}

// ── Verification badges (#598) ────────────────────────────────────────────

fn load_badge(env: &Env, artist: &Address, badge_type: BadgeType) -> Option<Badge> {
    env.storage()
        .persistent()
        .get(&DataKey::Badge(artist.clone(), badge_type))
}

fn save_badge(env: &Env, badge: &Badge) {
    env.storage().persistent().set(
        &DataKey::Badge(badge.artist.clone(), badge.badge_type),
        badge,
    );
}

fn push_badge_history(env: &Env, artist: &Address, event: BadgeEvent) {
    let key = DataKey::BadgeHistory(artist.clone());
    let mut history: Vec<BadgeEvent> = env
        .storage()
        .persistent()
        .get(&key)
        .unwrap_or_else(|| Vec::new(env));
    let limit = get_u32(env, &DataKey::HistoryLimit).max(1);
    while history.len() >= limit {
        history.pop_front();
    }
    history.push_back(event);
    env.storage().persistent().set(&key, &history);
}

fn track_badge_type(env: &Env, artist: &Address, badge_type: BadgeType) {
    let key = DataKey::BadgeTypes(artist.clone());
    let mut types: Vec<BadgeType> = env
        .storage()
        .persistent()
        .get(&key)
        .unwrap_or_else(|| Vec::new(env));
    if !types.iter().any(|t| t == badge_type) {
        types.push_back(badge_type);
        env.storage().persistent().set(&key, &types);
    }
}

/// A badge is currently valid when it is not revoked and either never
/// expires or has not yet passed its expiry ledger.
fn badge_is_active(env: &Env, badge: &Badge) -> bool {
    !badge.status.revoked()
        && (badge.expires_ledger == 0 || env.ledger().sequence() <= badge.expires_ledger)
}

fn overall_score(quality: &QualityScore) -> Result<u32, VerificationError> {
    for mark in [
        quality.originality,
        quality.technique,
        quality.consistency,
        quality.presentation,
    ] {
        if mark > 100 {
            return Err(VerificationError::InvalidScore);
        }
    }
    Ok((quality.originality * WEIGHT_ORIGINALITY
        + quality.technique * WEIGHT_TECHNIQUE
        + quality.consistency * WEIGHT_CONSISTENCY
        + quality.presentation * WEIGHT_PRESENTATION)
        / 100)
}

/// A verified portfolio goes stale once its refresh deadline passes; the stored
/// status only flips when someone calls `flag_update_required`, so freshness is
/// derived here rather than read straight off the record.
fn is_stale(env: &Env, portfolio: &Portfolio) -> bool {
    portfolio.status == PortfolioStatus::Verified
        && portfolio.next_update_ledger > 0
        && env.ledger().sequence() > portfolio.next_update_ledger
}

#[contractimpl]
impl Verification {
    pub fn initialize(
        env: Env,
        admin: Address,
        min_score: u32,
        min_work_count: u32,
        update_interval: u32,
        history_limit: u32,
    ) -> Result<(), VerificationError> {
        if has_admin(&env) {
            return Err(VerificationError::AlreadyInitialized);
        }
        if min_score > 100 {
            return Err(VerificationError::InvalidScore);
        }
        if update_interval == 0 || history_limit == 0 {
            return Err(VerificationError::InvalidInterval);
        }
        // Clamp the retained history window to the shared page ceiling (#984).
        let history_limit = shared::pagination::clamp_limit(history_limit);
        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage().instance().set(&DataKey::MinScore, &min_score);
        env.storage()
            .instance()
            .set(&DataKey::MinWorkCount, &min_work_count);
        env.storage()
            .instance()
            .set(&DataKey::UpdateInterval, &update_interval);
        env.storage()
            .instance()
            .set(&DataKey::HistoryLimit, &history_limit);
        env.events().publish(
            (symbol_short!("init"),),
            (admin, min_score, min_work_count, update_interval),
        );
        Ok(())
    }

    // Explicit (not `impl_semver_queries!`) so `#[contractimpl]` sees the
    // methods and exports them plus the generated client methods.
    pub fn get_version(env: Env) -> shared::upgrade::ContractVersion {
        shared::version::query(&env, env!("CARGO_PKG_VERSION"))
    }

    pub fn get_version_metadata(env: Env) -> shared::version::VersionMetadata {
        shared::version::query_metadata(&env, env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"))
    }

    pub fn is_version_compatible(env: Env, major: u32, minor: u32, patch: u32) -> bool {
        shared::version::query(&env, env!("CARGO_PKG_VERSION")).is_compatible_with(
            &shared::upgrade::ContractVersion {
                major,
                minor,
                patch,
            },
        )
    }

    pub fn add_reviewer(env: Env, reviewer: Address) -> Result<(), VerificationError> {
        require_admin(&env)?;
        env.storage()
            .instance()
            .set(&DataKey::Reviewer(reviewer.clone()), &true);
        env.events().publish((symbol_short!("rev_add"),), reviewer);
        Ok(())
    }

    pub fn remove_reviewer(env: Env, reviewer: Address) -> Result<(), VerificationError> {
        require_admin(&env)?;
        env.storage()
            .instance()
            .remove(&DataKey::Reviewer(reviewer.clone()));
        env.events().publish((symbol_short!("rev_rm"),), reviewer);
        Ok(())
    }

    pub fn is_reviewer(env: Env, reviewer: Address) -> bool {
        env.storage().instance().has(&DataKey::Reviewer(reviewer))
    }

    /// First-time portfolio submission. The artist owns the record, so only the
    /// artist can create or later revise it.
    pub fn submit_portfolio(
        env: Env,
        artist: Address,
        metadata_uri: String,
        work_count: u32,
    ) -> Result<(), VerificationError> {
        if !has_admin(&env) {
            return Err(VerificationError::NotInitialized);
        }
        artist.require_auth();
        if env
            .storage()
            .persistent()
            .has(&DataKey::Portfolio(artist.clone()))
        {
            return Err(VerificationError::PortfolioExists);
        }
        if work_count < get_u32(&env, &DataKey::MinWorkCount) {
            return Err(VerificationError::InvalidWorkCount);
        }
        let portfolio = Portfolio {
            artist: artist.clone(),
            metadata_uri,
            work_count,
            status: PortfolioStatus::Submitted,
            score: 0,
            revision: 1,
            submitted_ledger: env.ledger().sequence(),
            reviewed_ledger: 0,
            reviewer: None,
            next_update_ledger: 0,
        };
        save_portfolio(&env, &portfolio);
        env.events()
            .publish((symbol_short!("submitted"),), (artist, work_count));
        Ok(())
    }

    /// Revise an existing portfolio. Any revision invalidates the current
    /// verdict and sends the portfolio back through review.
    pub fn update_portfolio(
        env: Env,
        artist: Address,
        metadata_uri: String,
        work_count: u32,
    ) -> Result<(), VerificationError> {
        if !has_admin(&env) {
            return Err(VerificationError::NotInitialized);
        }
        artist.require_auth();
        let mut portfolio = load_portfolio(&env, &artist)?;
        if work_count < get_u32(&env, &DataKey::MinWorkCount) {
            return Err(VerificationError::InvalidWorkCount);
        }
        portfolio.metadata_uri = metadata_uri;
        portfolio.work_count = work_count;
        portfolio.status = PortfolioStatus::Submitted;
        portfolio.score = 0;
        portfolio.revision += 1;
        portfolio.submitted_ledger = env.ledger().sequence();
        portfolio.reviewed_ledger = 0;
        portfolio.reviewer = None;
        portfolio.next_update_ledger = 0;
        save_portfolio(&env, &portfolio);
        push_history(
            &env,
            &artist,
            VerificationRecord {
                revision: portfolio.revision,
                outcome: ReviewOutcome::Resubmitted,
                score: 0,
                quality: QualityScore {
                    originality: 0,
                    technique: 0,
                    consistency: 0,
                    presentation: 0,
                },
                reviewer: None,
                ledger: env.ledger().sequence(),
                note: String::from_str(&env, ""),
            },
        );
        env.events()
            .publish((symbol_short!("updated"),), (artist, portfolio.revision));
        Ok(())
    }

    /// Claim a submitted portfolio for manual review, so two reviewers do not
    /// pick up the same queue entry.
    pub fn start_review(
        env: Env,
        reviewer: Address,
        artist: Address,
    ) -> Result<(), VerificationError> {
        require_reviewer(&env, &reviewer)?;
        let mut portfolio = load_portfolio(&env, &artist)?;
        if portfolio.status != PortfolioStatus::Submitted {
            return Err(VerificationError::InvalidStatus);
        }
        portfolio.status = PortfolioStatus::UnderReview;
        portfolio.reviewer = Some(reviewer.clone());
        save_portfolio(&env, &portfolio);
        env.events()
            .publish((symbol_short!("review"),), (artist, reviewer));
        Ok(())
    }

    /// Record a manual verdict. The blended quality score decides approval, and
    /// an approval starts the clock on the next required portfolio update.
    pub fn review_portfolio(
        env: Env,
        reviewer: Address,
        artist: Address,
        quality: QualityScore,
        note: String,
    ) -> Result<u32, VerificationError> {
        require_reviewer(&env, &reviewer)?;
        let mut portfolio = load_portfolio(&env, &artist)?;
        if portfolio.status != PortfolioStatus::UnderReview {
            return Err(VerificationError::InvalidStatus);
        }
        let score = overall_score(&quality)?;
        let approved = score >= get_u32(&env, &DataKey::MinScore);
        let ledger = env.ledger().sequence();
        portfolio.score = score;
        portfolio.reviewed_ledger = ledger;
        portfolio.reviewer = Some(reviewer.clone());
        if approved {
            portfolio.status = PortfolioStatus::Verified;
            portfolio.next_update_ledger = ledger + get_u32(&env, &DataKey::UpdateInterval);
        } else {
            portfolio.status = PortfolioStatus::Rejected;
            portfolio.next_update_ledger = 0;
        }
        save_portfolio(&env, &portfolio);
        push_history(
            &env,
            &artist,
            VerificationRecord {
                revision: portfolio.revision,
                outcome: if approved {
                    ReviewOutcome::Approved
                } else {
                    ReviewOutcome::Rejected
                },
                score,
                quality,
                reviewer: Some(reviewer.clone()),
                ledger,
                note,
            },
        );
        env.events().publish(
            (
                symbol_short!("reviewed"),
                if approved {
                    symbol_short!("approved")
                } else {
                    symbol_short!("rejected")
                },
            ),
            (artist, reviewer, score),
        );
        Ok(score)
    }

    /// Permissionless: move a verified-but-stale portfolio into
    /// `UpdateRequired` so downstream badge checks stop passing.
    pub fn flag_update_required(env: Env, artist: Address) -> Result<(), VerificationError> {
        if !has_admin(&env) {
            return Err(VerificationError::NotInitialized);
        }
        let mut portfolio = load_portfolio(&env, &artist)?;
        if !is_stale(&env, &portfolio) {
            return Err(VerificationError::UpdateNotDue);
        }
        portfolio.status = PortfolioStatus::UpdateRequired;
        save_portfolio(&env, &portfolio);
        env.events().publish((symbol_short!("stale"),), artist);
        Ok(())
    }

    pub fn get_portfolio(env: Env, artist: Address) -> Result<Portfolio, VerificationError> {
        load_portfolio(&env, &artist)
    }

    pub fn get_history(env: Env, artist: Address) -> Vec<VerificationRecord> {
        env.storage()
            .persistent()
            .get(&DataKey::History(artist))
            .unwrap_or_else(|| Vec::new(&env))
    }

    // ── Bounded reads (closes #984) ──────────────────────────────────────
    //
    // Both history vectors are retained at `clamp_limit(history_limit)` (see
    // `initialize`), so the plain getters are already bounded at
    // `shared::pagination::MAX_LIMIT`. The `_page` variants add an offset
    // cursor and `PageInfo` so a client can page the retained window and tell
    // a truncated page from a complete one; the caller's `limit` is clamped by
    // `collect_window`.

    /// One page of `artist`'s verification history, plus its [`PageInfo`].
    ///
    /// [`PageInfo`]: shared::pagination::PageInfo
    pub fn get_history_page(
        env: Env,
        artist: Address,
        start: u32,
        limit: u32,
    ) -> (Vec<VerificationRecord>, shared::pagination::PageInfo) {
        let all: Vec<VerificationRecord> = env
            .storage()
            .persistent()
            .get(&DataKey::History(artist))
            .unwrap_or_else(|| Vec::new(&env));
        let total = all.len();
        shared::pagination::collect_window(&env, total, start, limit, |i| all.get(i))
    }

    /// Badge eligibility: approved and not past its refresh deadline.
    pub fn is_verified(env: Env, artist: Address) -> bool {
        match load_portfolio(&env, &artist) {
            Ok(portfolio) => {
                portfolio.status == PortfolioStatus::Verified && !is_stale(&env, &portfolio)
            }
            Err(_) => false,
        }
    }

    pub fn requires_update(env: Env, artist: Address) -> bool {
        match load_portfolio(&env, &artist) {
            Ok(portfolio) => {
                portfolio.status == PortfolioStatus::UpdateRequired || is_stale(&env, &portfolio)
            }
            Err(_) => false,
        }
    }

    // ── Verification badges (#598) ────────────────────────────────────────

    /// Issue or renew a badge for an artist. Reviewer/admin approval
    /// workflow — same authorization as portfolio review. `valid_for_ledgers`
    /// of `0` means the badge never expires on its own; otherwise it expires
    /// `valid_for_ledgers` after the current ledger. Re-issuing an existing,
    /// non-revoked badge simply extends/refreshes its expiry (a renewal); a
    /// previously revoked badge can be re-issued to start a fresh one.
    pub fn issue_badge(
        env: Env,
        reviewer: Address,
        artist: Address,
        badge_type: BadgeType,
        valid_for_ledgers: u32,
        note: String,
    ) -> Result<(), VerificationError> {
        require_reviewer(&env, &reviewer)?;

        let ledger = env.ledger().sequence();
        let existing = load_badge(&env, &artist, badge_type);
        let is_renewal = existing
            .as_ref()
            .map(|b| !b.status.revoked())
            .unwrap_or(false);
        let expires_ledger = if valid_for_ledgers == 0 {
            0
        } else {
            ledger + valid_for_ledgers
        };

        let badge = Badge {
            artist: artist.clone(),
            badge_type,
            issuer: reviewer.clone(),
            status: BadgeStatus::Active,
            issued_ledger: ledger,
            expires_ledger,
            revoke_reason: None,
        };
        save_badge(&env, &badge);
        track_badge_type(&env, &artist, badge_type);
        push_badge_history(
            &env,
            &artist,
            BadgeEvent {
                badge_type,
                action: if is_renewal {
                    BadgeAction::Renewed
                } else {
                    BadgeAction::Issued
                },
                actor: reviewer.clone(),
                ledger,
                note: Some(note),
            },
        );

        env.events().publish(
            (symbol_short!("badge"),),
            (artist, badge_type, reviewer, expires_ledger),
        );
        Ok(())
    }

    /// Revoke an artist's badge before its natural expiry (or permanently,
    /// for badges that never expire). Reviewer/admin authorization.
    pub fn revoke_badge(
        env: Env,
        reviewer: Address,
        artist: Address,
        badge_type: BadgeType,
        reason: String,
    ) -> Result<(), VerificationError> {
        require_reviewer(&env, &reviewer)?;

        let mut badge =
            load_badge(&env, &artist, badge_type).ok_or(VerificationError::BadgeNotFound)?;
        if badge.status.revoked() {
            return Err(VerificationError::BadgeAlreadyRevoked);
        }
        badge.status = BadgeStatus::Revoked;
        badge.revoke_reason = Some(reason.clone());
        save_badge(&env, &badge);

        let ledger = env.ledger().sequence();
        push_badge_history(
            &env,
            &artist,
            BadgeEvent {
                badge_type,
                action: BadgeAction::Revoked,
                actor: reviewer.clone(),
                ledger,
                note: Some(reason),
            },
        );

        env.events()
            .publish((symbol_short!("bdg_rvk"),), (artist, badge_type, reviewer));
        Ok(())
    }

    pub fn get_badge(
        env: Env,
        artist: Address,
        badge_type: BadgeType,
    ) -> Result<Badge, VerificationError> {
        load_badge(&env, &artist, badge_type).ok_or(VerificationError::BadgeNotFound)
    }

    /// Whether the artist currently holds a valid (non-revoked, unexpired)
    /// badge of this type.
    pub fn is_badge_active(env: Env, artist: Address, badge_type: BadgeType) -> bool {
        match load_badge(&env, &artist, badge_type) {
            Some(badge) => badge_is_active(&env, &badge),
            None => false,
        }
    }

    /// All badge types ever issued to this artist (active or not) — use
    /// `is_badge_active` / `get_badge` per type for current status.
    pub fn get_artist_badge_types(env: Env, artist: Address) -> Vec<BadgeType> {
        env.storage()
            .persistent()
            .get(&DataKey::BadgeTypes(artist))
            .unwrap_or_else(|| Vec::new(&env))
    }

    pub fn get_badge_history(env: Env, artist: Address) -> Vec<BadgeEvent> {
        env.storage()
            .persistent()
            .get(&DataKey::BadgeHistory(artist))
            .unwrap_or_else(|| Vec::new(&env))
    }

    /// One page of `artist`'s badge history, plus its [`PageInfo`] (#984).
    ///
    /// [`PageInfo`]: shared::pagination::PageInfo
    pub fn get_badge_history_page(
        env: Env,
        artist: Address,
        start: u32,
        limit: u32,
    ) -> (Vec<BadgeEvent>, shared::pagination::PageInfo) {
        let all: Vec<BadgeEvent> = env
            .storage()
            .persistent()
            .get(&DataKey::BadgeHistory(artist))
            .unwrap_or_else(|| Vec::new(&env));
        let total = all.len();
        shared::pagination::collect_window(&env, total, start, limit, |i| all.get(i))
    }

    /// One page of the badge types ever issued to `artist`, plus its
    /// [`PageInfo`] (#984). The set is bounded by the `BadgeType` vocabulary,
    /// but it is paged for the same reason as the histories: one shape for
    /// every collection reader.
    ///
    /// [`PageInfo`]: shared::pagination::PageInfo
    pub fn get_artist_badge_types_page(
        env: Env,
        artist: Address,
        start: u32,
        limit: u32,
    ) -> (Vec<BadgeType>, shared::pagination::PageInfo) {
        let all: Vec<BadgeType> = env
            .storage()
            .persistent()
            .get(&DataKey::BadgeTypes(artist))
            .unwrap_or_else(|| Vec::new(&env));
        let total = all.len();
        shared::pagination::collect_window(&env, total, start, limit, |i| all.get(i))
    }

    pub fn set_min_score(env: Env, min_score: u32) -> Result<(), VerificationError> {
        require_admin(&env)?;
        if min_score > 100 {
            return Err(VerificationError::InvalidScore);
        }
        env.storage().instance().set(&DataKey::MinScore, &min_score);
        Ok(())
    }

    pub fn set_update_interval(env: Env, update_interval: u32) -> Result<(), VerificationError> {
        require_admin(&env)?;
        if update_interval == 0 {
            return Err(VerificationError::InvalidInterval);
        }
        env.storage()
            .instance()
            .set(&DataKey::UpdateInterval, &update_interval);
        Ok(())
    }

    // ── Health monitoring (#678) and gradual rollout (#684) ──────────────
    //
    // The observability surface is four entry points:
    //   get_health_snapshot  - read-only; replaces detect_anomaly,
    //                          get_health_metrics, get_sla_targets and
    //                          get_alert_config (and embeds get_rollout_state)
    //   health_check         - classify + rate-limited `hlth_alrt` event only
    //   set_alert_config     - admin: alert thresholds
    //   report_outcome       - admin: record one ok/error sample
    // Health monitoring never changes deployment state. Rollback is the
    // separate, explicit `evaluate_auto_rollback` / `trigger_rollback` path.

    /// One-call operator view: anomaly flag, status, metrics, SLA targets,
    /// alert config and rollout state, all read from the same ledger.
    /// Read-only (no alert event, no auto-rollback), so it is safe to simulate.
    /// Prefer this over calling detect_anomaly, get_health_metrics,
    /// get_sla_targets, get_alert_config and get_rollout_state separately.
    pub fn get_health_snapshot(env: Env) -> shared::health::HealthSnapshot {
        shared::health::health_snapshot(&env)
    }
    /// Classify current health and emit a `hlth_alrt` event if one is due.
    ///
    /// Has no rollout side effect: it never triggers a rollback. Call
    /// `evaluate_auto_rollback` to act on an anomaly.
    pub fn health_check(env: Env) -> shared::health::HealthReport {
        shared::health::health_check(&env)
    }
    pub fn set_alert_config(env: Env, admin: Address, config: shared::health::AlertConfig) {
        admin.require_auth();
        shared::health::set_alert_config(&env, config);
    }
    /// Record one invocation outcome sample (`ok = false` counts as an error).
    /// Replaces the former `report_ok` / `report_error` pair.
    pub fn report_outcome(env: Env, admin: Address, ok: bool) {
        admin.require_auth();
        shared::health::record_outcome(&env, ok);
    }
    pub fn set_feature_flag(env: Env, admin: Address, flag: soroban_sdk::Symbol, enabled: bool) {
        admin.require_auth();
        shared::rollout::set_feature_flag(&env, &flag, enabled);
    }
    pub fn is_feature_enabled(env: Env, flag: soroban_sdk::Symbol) -> bool {
        shared::rollout::is_feature_enabled(&env, &flag)
    }
    /// Lower this contract's feature-flag cap within the shared ceiling (#985).
    ///
    /// `shared::rollout::MAX_FEATURE_FLAGS` is the hard ceiling; this only ever
    /// lowers the effective cap, so future tuning needs no new code. The current
    /// value is returned by [`get_flag_cap`] and in
    /// `get_rollout_state().flag_cap`.
    pub fn set_flag_cap(
        env: Env,
        admin: Address,
        cap: u32,
    ) -> Result<(), shared::rollout::RolloutError> {
        admin.require_auth();
        shared::rollout::set_flag_cap(&env, cap)
    }
    /// The effective feature-flag cap for this contract (#985).
    pub fn get_flag_cap(env: Env) -> u32 {
        shared::rollout::flag_cap(&env)
    }
    pub fn set_canary_deployment(
        env: Env,
        admin: Address,
        canary: Address,
        stable: Address,
        canary_bps: u32,
    ) {
        admin.require_auth();
        shared::rollout::set_canary_deployment(&env, canary, stable, canary_bps);
    }
    pub fn route_to_canary(env: Env, caller: Address) -> bool {
        shared::rollout::route_to_canary(&env, &caller)
    }
    pub fn get_rollout_state(env: Env) -> shared::rollout::RolloutState {
        shared::rollout::get_state(&env)
    }
    pub fn set_rollback_trigger(env: Env, admin: Address, error_bps: u32) {
        admin.require_auth();
        shared::rollout::set_rollback_trigger(&env, error_bps);
    }
    pub fn should_rollback(env: Env) -> bool {
        shared::rollout::should_rollback(&env)
    }
    /// Explicitly apply the automatic rollback if its trigger has fired.
    ///
    /// This used to run as a hidden side effect of `health_check`. It is now
    /// the only automatic path that changes deployment state. Returns `true`
    /// when the contract is (now) rolled back. Permissionless, like
    /// `health_check` was: it acts only when the configured trigger is met.
    pub fn evaluate_auto_rollback(env: Env) -> bool {
        shared::rollout::maybe_auto_rollback(&env)
    }
    pub fn trigger_rollback(env: Env, admin: Address) {
        admin.require_auth();
        shared::rollout::trigger_rollback(&env, &admin);
    }
}
