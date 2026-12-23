//! Standalone ledger metrics, formatting helpers, and sample telemetry fixtures.
//!
//! This module provides self-contained utilities for representing, aggregating,
//! formatting, and validating ledger-style activity summaries and fee schedules.

use std::fmt;

/// Default stroops per XLM conversion factor.
pub const STROOPS_PER_XLM: u64 = 10_000_000;

/// Maximum supported memo label length in bytes.
pub const MAX_MEMO_LABEL_BYTES: usize = 28;

/// Default pagination window size for summary reports.
pub const DEFAULT_PAGE_LIMIT: usize = 25;

/// Minimum recommended reserve threshold in stroops.
pub const MIN_RESERVE_STROOPS: u64 = 1_000_000;

/// Basis points denominator (100.00%).
pub const BASIS_POINTS_SCALE: u64 = 10_000;

/// Standard fee tier presets in basis points.
pub const STANDARD_FEE_TIERS_BPS: [u16; 6] = [10, 25, 50, 100, 250, 500];

/// Canonical network labels used in reporting.
pub const NETWORK_LABELS: [&str; 4] = ["mainnet", "testnet", "futurenet", "sandbox"];

/// Supported asset classification tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetKind {
    /// Native protocol asset.
    Native,
    /// Stablecoin or fiat-pegged token.
    Stable,
    /// Governance or voting token.
    Governance,
    /// Utility or reward token.
    Utility,
}

impl AssetKind {
    /// Returns a lowercase string label for the asset classification.
    pub fn as_str(&self) -> &'static str {
        match self {
            AssetKind::Native => "native",
            AssetKind::Stable => "stable",
            AssetKind::Governance => "governance",
            AssetKind::Utility => "utility",
        }
    }

    /// Returns true if the asset kind is typically used for settlement.
    pub fn is_settlement_preferred(&self) -> bool {
        matches!(self, AssetKind::Native | AssetKind::Stable)
    }
}

impl fmt::Display for AssetKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// High-level status for a ledger batch or reporting window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowStatus {
    /// Window is open and collecting entries.
    Open,
    /// Window is closed and awaiting summary generation.
    Closed,
    /// Window has been finalized and archived.
    Archived,
}

impl WindowStatus {
    /// Returns a human-readable status label.
    pub fn label(&self) -> &'static str {
        match self {
            WindowStatus::Open => "open",
            WindowStatus::Closed => "closed",
            WindowStatus::Archived => "archived",
        }
    }

    /// Returns true if new entries can be appended to the window.
    pub fn accepts_entries(&self) -> bool {
        matches!(self, WindowStatus::Open)
    }
}

impl fmt::Display for WindowStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Severity classification for validation diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticLevel {
    /// Informational notice.
    Info,
    /// Non-fatal warning.
    Warning,
    /// Validation failure.
    Error,
}

impl DiagnosticLevel {
    /// Returns a short uppercase tag for log formatting.
    pub fn tag(&self) -> &'static str {
        match self {
            DiagnosticLevel::Info => "INFO",
            DiagnosticLevel::Warning => "WARN",
            DiagnosticLevel::Error => "ERROR",
        }
    }
}

impl fmt::Display for DiagnosticLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.tag())
    }
}

/// Represents an asset descriptor used in telemetry and formatting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetDescriptor {
    /// Short ticker symbol (e.g., XLM, USDC).
    pub code: String,
    /// Display precision in decimal places.
    pub decimals: u8,
    /// Asset classification.
    pub kind: AssetKind,
    /// Whether the asset is enabled in default views.
    pub enabled: bool,
}

impl AssetDescriptor {
    /// Creates a new asset descriptor.
    pub fn new(code: impl Into<String>, decimals: u8, kind: AssetKind, enabled: bool) -> Self {
        Self {
            code: code.into(),
            decimals,
            kind,
            enabled,
        }
    }

    /// Returns the scaling factor `10^decimals` if it fits in `u64`.
    pub fn scale_factor(&self) -> Option<u64> {
        10_u64.checked_pow(u32::from(self.decimals))
    }

    /// Formats a raw integer amount using the descriptor's decimal precision.
    pub fn format_amount(&self, raw_units: u64) -> String {
        if self.decimals == 0 {
            return format!("{} {}", raw_units, self.code);
        }
        let scale = match self.scale_factor() {
            Some(v) => v,
            None => return format!("{} {} (raw)", raw_units, self.code),
        };
        let whole = raw_units / scale;
        let frac = raw_units % scale;
        format!(
            "{}.{:0width$} {}",
            whole,
            frac,
            self.code,
            width = usize::from(self.decimals)
        )
    }
}

/// Represents a single ledger activity entry for metrics aggregation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivitySample {
    /// Monotonic sequence identifier.
    pub sequence: u64,
    /// Network name where the sample was observed.
    pub network: String,
    /// Asset code associated with the entry.
    pub asset_code: String,
    /// Gross amount in base units (stroops).
    pub gross_units: u64,
    /// Fee amount in base units (stroops).
    pub fee_units: u64,
    /// Unix timestamp in seconds.
    pub timestamp_secs: u64,
    /// Optional short label.
    pub label: String,
}

impl ActivitySample {
    /// Constructs a new activity sample.
    pub fn new(
        sequence: u64,
        network: impl Into<String>,
        asset_code: impl Into<String>,
        gross_units: u64,
        fee_units: u64,
        timestamp_secs: u64,
        label: impl Into<String>,
    ) -> Self {
        Self {
            sequence,
            network: network.into(),
            asset_code: asset_code.into(),
            gross_units,
            fee_units,
            timestamp_secs,
            label: label.into(),
        }
    }

    /// Computes net units after subtracting fee units, saturating at zero.
    pub fn net_units(&self) -> u64 {
        self.gross_units.saturating_sub(self.fee_units)
    }

    /// Computes the effective fee rate in basis points, if gross_units > 0.
    pub fn effective_fee_bps(&self) -> Option<u64> {
        if self.gross_units == 0 {
            return None;
        }
        self.fee_units
            .checked_mul(BASIS_POINTS_SCALE)
            .map(|scaled| scaled / self.gross_units)
    }

    /// Returns true if the fee does not exceed the gross amount.
    pub fn is_consistent(&self) -> bool {
        self.fee_units <= self.gross_units
    }
}

/// Aggregated summary for a collection of activity samples.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ActivitySummary {
    /// Total number of samples included.
    pub count: usize,
    /// Sum of gross units across all samples.
    pub total_gross_units: u64,
    /// Sum of fee units across all samples.
    pub total_fee_units: u64,
    /// Sum of net units across all samples.
    pub total_net_units: u64,
    /// Minimum gross unit value observed, or 0 if empty.
    pub min_gross_units: u64,
    /// Maximum gross unit value observed, or 0 if empty.
    pub max_gross_units: u64,
    /// Earliest timestamp observed, or 0 if empty.
    pub start_timestamp_secs: u64,
    /// Latest timestamp observed, or 0 if empty.
    pub end_timestamp_secs: u64,
}

impl ActivitySummary {
    /// Builds an `ActivitySummary` from a slice of `ActivitySample` items.
    pub fn from_samples(samples: &[ActivitySample]) -> Self {
        if samples.is_empty() {
            return Self::default();
        }

        let mut summary = Self {
            count: samples.len(),
            total_gross_units: 0,
            total_fee_units: 0,
            total_net_units: 0,
            min_gross_units: u64::MAX,
            max_gross_units: 0,
            start_timestamp_secs: u64::MAX,
            end_timestamp_secs: 0,
        };

        for sample in samples {
            summary.total_gross_units = summary.total_gross_units.saturating_add(sample.gross_units);
            summary.total_fee_units = summary.total_fee_units.saturating_add(sample.fee_units);
            summary.total_net_units = summary.total_net_units.saturating_add(sample.net_units());

            if sample.gross_units < summary.min_gross_units {
                summary.min_gross_units = sample.gross_units;
            }
            if sample.gross_units > summary.max_gross_units {
                summary.max_gross_units = sample.gross_units;
            }
            if sample.timestamp_secs < summary.start_timestamp_secs {
                summary.start_timestamp_secs = sample.timestamp_secs;
            }
            if sample.timestamp_secs > summary.end_timestamp_secs {
                summary.end_timestamp_secs = sample.timestamp_secs;
            }
        }

        summary
    }

    /// Returns the arithmetic mean of gross units, or 0 when empty.
    pub fn average_gross_units(&self) -> u64 {
        if self.count == 0 {
            return 0;
        }
        self.total_gross_units / (self.count as u64)
    }

    /// Returns the duration between the earliest and latest sample timestamps.
    pub fn span_secs(&self) -> u64 {
        if self.count == 0 {
            return 0;
        }
        self.end_timestamp_secs
            .saturating_sub(self.start_timestamp_secs)
    }

    /// Formats the summary as a multi-line human-readable report.
    pub fn to_report_lines(&self) -> Vec<String> {
        vec![
            format!("Samples: {}", self.count),
            format!("Total Gross: {} stroops", self.total_gross_units),
            format!("Total Fees: {} stroops", self.total_fee_units),
            format!("Total Net: {} stroops", self.total_net_units),
            format!("Average Gross: {} stroops", self.average_gross_units()),
            format!(
                "Range: {}..={} stroops",
                self.min_gross_units, self.max_gross_units
            ),
            format!("Time Span: {}s", self.span_secs()),
        ]
    }
}

/// Validation diagnostic produced while inspecting samples or configurations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// Severity level.
    pub level: DiagnosticLevel,
    /// Machine-friendly diagnostic code.
    pub code: String,
    /// Human-readable description.
    pub message: String,
}

impl Diagnostic {
    /// Creates a new diagnostic entry.
    pub fn new(
        level: DiagnosticLevel,
        code: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            level,
            code: code.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}: {}", self.level, self.code, self.message)
    }
}

/// Fee schedule calculator for basis-point fee previews.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeeSchedule {
    /// Fee rate in basis points.
    pub rate_bps: u16,
    /// Minimum fee floor in base units.
    pub min_fee_units: u64,
    /// Optional maximum fee cap in base units.
    pub max_fee_units: Option<u64>,
}

impl FeeSchedule {
    /// Creates a new fee schedule.
    pub fn new(rate_bps: u16, min_fee_units: u64, max_fee_units: Option<u64>) -> Self {
        Self {
            rate_bps,
            min_fee_units,
            max_fee_units,
        }
    }

    /// Estimates the fee for a given gross amount using floor division.
    pub fn estimate_fee(&self, gross_units: u64) -> u64 {
        if gross_units == 0 {
            return 0;
        }
        let proportional = gross_units
            .saturating_mul(u64::from(self.rate_bps))
            / BASIS_POINTS_SCALE;
        let with_floor = proportional.max(self.min_fee_units);
        let capped = match self.max_fee_units {
            Some(cap) => with_floor.min(cap),
            None => with_floor,
        };
        capped.min(gross_units)
    }

    /// Estimates the net amount remaining after fee deduction.
    pub fn estimate_net(&self, gross_units: u64) -> u64 {
        gross_units.saturating_sub(self.estimate_fee(gross_units))
    }
}

/// Represents a reporting window containing activity samples.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportingWindow {
    /// Window identifier.
    pub window_id: u64,
    /// Current window lifecycle status.
    pub status: WindowStatus,
    /// Samples recorded within the window.
    pub samples: Vec<ActivitySample>,
}

impl ReportingWindow {
    /// Creates an empty open reporting window.
    pub fn new(window_id: u64) -> Self {
        Self {
            window_id,
            status: WindowStatus::Open,
            samples: Vec::new(),
        }
    }

    /// Attempts to push a sample if the window is open.
    pub fn push_sample(&mut self, sample: ActivitySample) -> bool {
        if !self.status.accepts_entries() {
            return false;
        }
        self.samples.push(sample);
        true
    }

    /// Transitions the window to `Closed` if currently `Open`.
    pub fn close(&mut self) -> bool {
        if self.status == WindowStatus::Open {
            self.status = WindowStatus::Closed;
            return true;
        }
        false
    }

    /// Transitions the window to `Archived` if currently `Closed`.
    pub fn archive(&mut self) -> bool {
        if self.status == WindowStatus::Closed {
            self.status = WindowStatus::Archived;
            return true;
        }
        false
    }

    /// Computes an `ActivitySummary` for the samples in this window.
    pub fn summary(&self) -> ActivitySummary {
        ActivitySummary::from_samples(&self.samples)
    }
}

/// Converts stroops to whole XLM and fractional stroops.
pub fn split_stroops_to_xlm(stroops: u64) -> (u64, u64) {
    (stroops / STROOPS_PER_XLM, stroops % STROOPS_PER_XLM)
}

/// Formats stroops as a fixed 7-decimal XLM string.
pub fn format_xlm(stroops: u64) -> String {
    let (whole, frac) = split_stroops_to_xlm(stroops);
    format!("{}.{:07} XLM", whole, frac)
}

/// Formats a basis-points value as a percentage string with two decimal places.
pub fn format_bps_percent(bps: u16) -> String {
    let whole = bps / 100;
    let frac = bps % 100;
    format!("{}.{:02}%", whole, frac)
}

/// Sanitizes a memo label by trimming whitespace and truncating to `MAX_MEMO_LABEL_BYTES`.
pub fn sanitize_memo_label(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() <= MAX_MEMO_LABEL_BYTES {
        return trimmed.to_string();
    }
    let mut end = MAX_MEMO_LABEL_BYTES;
    while end > 0 && !trimmed.is_char_boundary(end) {
        end -= 1;
    }
    trimmed[..end].to_string()
}

/// Checks whether a network label is one of the canonical supported names.
pub fn is_known_network(network: &str) -> bool {
    let normalized = network.trim().to_ascii_lowercase();
    NETWORK_LABELS.iter().any(|&n| n == normalized)
}

/// Filters samples by network name (case-insensitive).
pub fn filter_by_network<'a>(
    samples: &'a [ActivitySample],
    network: &str,
) -> Vec<&'a ActivitySample> {
    let target = network.trim().to_ascii_lowercase();
    samples
        .iter()
        .filter(|s| s.network.trim().to_ascii_lowercase() == target)
        .collect()
}

/// Filters samples by asset code (case-insensitive).
pub fn filter_by_asset<'a>(
    samples: &'a [ActivitySample],
    asset_code: &str,
) -> Vec<&'a ActivitySample> {
    let target = asset_code.trim().to_ascii_uppercase();
    samples
        .iter()
        .filter(|s| s.asset_code.trim().to_ascii_uppercase() == target)
        .collect()
}

/// Paginates a slice using zero-based page index and page size.
pub fn paginate_slice<T>(items: &[T], page: usize, page_size: usize) -> &[T] {
    if page_size == 0 || items.is_empty() {
        return &[];
    }
    let start = page.saturating_mul(page_size);
    if start >= items.len() {
        return &[];
    }
    let end = start.saturating_add(page_size).min(items.len());
    &items[start..end]
}

/// Validates a slice of activity samples and returns any diagnostics found.
pub fn validate_samples(samples: &[ActivitySample]) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    let mut last_seq: Option<u64> = None;

    for sample in samples {
        if !sample.is_consistent() {
            diagnostics.push(Diagnostic::new(
                DiagnosticLevel::Error,
                "FEE_EXCEEDS_GROSS",
                format!(
                    "Sample {} has fee {} exceeding gross {}",
                    sample.sequence, sample.fee_units, sample.gross_units
                ),
            ));
        }

        if !is_known_network(&sample.network) {
            diagnostics.push(Diagnostic::new(
                DiagnosticLevel::Warning,
                "UNKNOWN_NETWORK",
                format!(
                    "Sample {} references unrecognized network '{}'",
                    sample.sequence, sample.network
                ),
            ));
        }

        if sample.label.len() > MAX_MEMO_LABEL_BYTES {
            diagnostics.push(Diagnostic::new(
                DiagnosticLevel::Info,
                "LONG_MEMO_LABEL",
                format!(
                    "Sample {} label exceeds {} bytes",
                    sample.sequence, MAX_MEMO_LABEL_BYTES
                ),
            ));
        }

        if let Some(prev) = last_seq {
            if sample.sequence <= prev {
                diagnostics.push(Diagnostic::new(
                    DiagnosticLevel::Warning,
                    "NON_MONOTONIC_SEQUENCE",
                    format!(
                        "Sample sequence {} is not strictly greater than {}",
                        sample.sequence, prev
                    ),
                ));
            }
        }
        last_seq = Some(sample.sequence);
    }

    diagnostics
}

/// Formats a slice of samples into a compact CSV-like table string.
pub fn format_samples_table(samples: &[ActivitySample]) -> String {
    let mut out = String::from("sequence,network,asset,gross_units,fee_units,net_units,label\n");
    for s in samples {
        let clean_label = sanitize_memo_label(&s.label).replace(',', " ");
        out.push_str(&format!(
            "{},{},{},{},{},{},{}\n",
            s.sequence,
            s.network,
            s.asset_code,
            s.gross_units,
            s.fee_units,
            s.net_units(),
            clean_label
        ));
    }
    out
}

/// Returns a deterministic catalog of sample asset descriptors.
pub fn sample_asset_catalog() -> Vec<AssetDescriptor> {
    vec![
        AssetDescriptor::new("XLM", 7, AssetKind::Native, true),
        AssetDescriptor::new("USDC", 7, AssetKind::Stable, true),
        AssetDescriptor::new("EURC", 7, AssetKind::Stable, true),
        AssetDescriptor::new("AID", 7, AssetKind::Governance, true),
        AssetDescriptor::new("PTS", 2, AssetKind::Utility, false),
    ]
}

/// Returns a deterministic mock dataset of ledger activity samples for local demos.
pub fn sample_activity_dataset() -> Vec<ActivitySample> {
    vec![
        ActivitySample::new(
            1001,
            "testnet",
            "XLM",
            50_000_000,
            250_000,
            1_735_000_100,
            "seed-contribution",
        ),
        ActivitySample::new(
            1002,
            "testnet",
            "USDC",
            120_000_000,
            600_000,
            1_735_000_220,
            "community-grant",
        ),
        ActivitySample::new(
            1003,
            "mainnet",
            "XLM",
            300_000_000,
            1_500_000,
            1_735_000_340,
            "matching-pool",
        ),
        ActivitySample::new(
            1004,
            "mainnet",
            "USDC",
            75_000_000,
            375_000,
            1_735_000_460,
            "milestone-payout",
        ),
        ActivitySample::new(
            1005,
            "futurenet",
            "XLM",
            15_000_000,
            75_000,
            1_735_000_580,
            "sandbox-check",
        ),
        ActivitySample::new(
            1006,
            "testnet",
            "AID",
            40_000_000,
            200_000,
            1_735_000_700,
            "governance-reward",
        ),
        ActivitySample::new(
            1007,
            "mainnet",
            "EURC",
            95_000_000,
            475_000,
            1_735_000_820,
            "regional-aid",
        ),
        ActivitySample::new(
            1008,
            "sandbox",
            "XLM",
            10_000_000,
            50_000,
            1_735_000_940,
            "smoke-test",
        ),
    ]
}

/// Computes a breakdown of total gross units grouped by asset code.
pub fn totals_by_asset(samples: &[ActivitySample]) -> Vec<(String, u64)> {
    let mut totals: Vec<(String, u64)> = Vec::new();
    for sample in samples {
        if let Some((_, amount)) = totals.iter_mut().find(|(code, _)| code == &sample.asset_code) {
            *amount = amount.saturating_add(sample.gross_units);
        } else {
            totals.push((sample.asset_code.clone(), sample.gross_units));
        }
    }
    totals.sort_by(|a, b| a.0.cmp(&b.0));
    totals
}

/// Computes a breakdown of sample counts grouped by network name.
pub fn counts_by_network(samples: &[ActivitySample]) -> Vec<(String, usize)> {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for sample in samples {
        let key = sample.network.trim().to_ascii_lowercase();
        if let Some((_, count)) = counts.iter_mut().find(|(net, _)| net == &key) {
            *count += 1;
        } else {
            counts.push((key, 1));
        }
    }
    counts.sort_by(|a, b| a.0.cmp(&b.0));
    counts
}

/// Computes the median gross units for a slice of samples.
pub fn median_gross_units(samples: &[ActivitySample]) -> Option<u64> {
    if samples.is_empty() {
        return None;
    }
    let mut values: Vec<u64> = samples.iter().map(|s| s.gross_units).collect();
    values.sort_unstable();
    let mid = values.len() / 2;
    if values.len() % 2 == 1 {
        Some(values[mid])
    } else {
        Some((values[mid - 1] / 2) + (values[mid] / 2) + ((values[mid - 1] % 2 + values[mid] % 2) / 2))
    }
}

/// Formats a fee schedule preview table for a list of gross amounts.
pub fn preview_fee_schedule(schedule: FeeSchedule, amounts: &[u64]) -> Vec<String> {
    amounts
        .iter()
        .map(|&gross| {
            let fee = schedule.estimate_fee(gross);
            let net = schedule.estimate_net(gross);
            format!(
                "gross={} fee={} net={} rate={}",
                gross,
                fee,
                net,
                format_bps_percent(schedule.rate_bps)
            )
        })
        .collect()
}

/// Builds a compact dashboard text block from a reporting window.
pub fn render_window_overview(window: &ReportingWindow) -> String {
    let summary = window.summary();
    let mut lines = Vec::new();
    lines.push(format!(
        "Window #{} [{}]",
        window.window_id,
        window.status.label()
    ));
    lines.extend(summary.to_report_lines());
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_asset_kind_helpers() {
        assert_eq!(AssetKind::Native.as_str(), "native");
        assert_eq!(AssetKind::Stable.as_str(), "stable");
        assert!(AssetKind::Native.is_settlement_preferred());
        assert!(AssetKind::Stable.is_settlement_preferred());
        assert!(!AssetKind::Governance.is_settlement_preferred());
        assert!(!AssetKind::Utility.is_settlement_preferred());
    }

    #[test]
    fn test_format_and_fee_helpers() {
        assert_eq!(format_xlm(15_000_000), "1.5000000 XLM");
        assert_eq!(format_bps_percent(50), "0.50%");
        let schedule = FeeSchedule::new(100, 500, Some(5_000));
        assert_eq!(schedule.estimate_fee(0), 0);
        assert_eq!(schedule.estimate_fee(1_000), 500);
        assert_eq!(schedule.estimate_fee(100_000), 1_000);
        assert_eq!(schedule.estimate_fee(1_000_000), 5_000);
        assert_eq!(schedule.estimate_net(100_000), 99_000);
    }

    #[test]
    fn test_dataset_summary_and_validation() {
        let dataset = sample_activity_dataset();
        let summary = ActivitySummary::from_samples(&dataset);
        assert_eq!(summary.count, 8);
        assert_eq!(median_gross_units(&dataset), Some(62_500_000));
        assert!(validate_samples(&dataset).is_empty());
        assert_eq!(filter_by_network(&dataset, "MAINNET").len(), 3);
        assert_eq!(filter_by_asset(&dataset, "xlm").len(), 4);
    }
}
