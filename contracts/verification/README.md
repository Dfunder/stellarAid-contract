# Verification contract

Manual portfolio review and verification badges for StellarAid artists.

## Portfolio verification flow

1. **Initialize** - `initialize(admin, min_score, min_work_count, update_interval, history_limit)`.
   `min_score` must be at most 100; `update_interval` and `history_limit` must be non-zero.
2. **Reviewers** - the admin calls `add_reviewer` / `remove_reviewer`. The admin can always review.
3. **Submit** - the artist calls `submit_portfolio(artist, metadata_uri, work_count)`.
   `work_count` below `min_work_count` fails with `InvalidWorkCount`.
4. **Review** - a reviewer calls `start_review`, then `review_portfolio` with a `QualityScore`.
   Each mark must be 0-100. The overall score is weighted:
   originality 30%, technique 30%, consistency 20%, presentation 20%.
5. **Verdict** - an overall score at or above `min_score` marks the portfolio `Verified` and sets
   `next_update_ledger = now + update_interval`; otherwise it is `Rejected`.
6. **Staleness** - once the ledger passes `next_update_ledger`, `is_verified` returns `false` and
   anyone may call `flag_update_required` to move the portfolio to `UpdateRequired`.
   The artist then calls `update_portfolio`, which sends it back through review.

Statuses: `Submitted -> UnderReview -> Verified | Rejected`, and `Verified -> UpdateRequired`.

## Badge flow

- `issue_badge(reviewer, artist, badge_type, valid_for_ledgers, note)` issues or renews a badge.
  `valid_for_ledgers = 0` means the badge never expires.
- Re-issuing a non-revoked badge is a renewal; re-issuing a revoked badge starts a new one.
- `revoke_badge(reviewer, artist, badge_type, reason)` revokes it. Revoking twice fails with
  `BadgeAlreadyRevoked`; an unknown badge fails with `BadgeNotFound`.
- `is_badge_active` is `true` only for a non-revoked badge whose expiry has not passed.
- Badge types: `PortfolioVerified`, `IdVerified`, `TopRated`, `ProfessionalCertified`.
- `get_badge_history` / `get_badge_history_page` return issued, renewed and revoked events.

## Authorization

| Action | Who |
|---|---|
| `add_reviewer`, `remove_reviewer`, `set_min_score`, `set_update_interval` | Admin |
| `start_review`, `review_portfolio`, `issue_badge`, `revoke_badge` | Reviewer or admin |
| `submit_portfolio`, `update_portfolio` | The artist |
| `flag_update_required` | Anyone (only succeeds once the portfolio is stale) |

## Tests

- `src/test.rs` - unit tests.
- `tests/` - integration tests against the public contract client.
