use serde::{Deserialize, Serialize};

/// Kind of local data source the analytics were loaded from.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DataSourceKind {
    Sqlite,
    LegacyJson,
    None,
}

/// Where analytics data came from. `path` is the SQLite file for
/// [`DataSourceKind::Sqlite`] or the data directory for
/// [`DataSourceKind::LegacyJson`]; `None` when no source was found.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DataSourceInfo {
    pub kind: DataSourceKind,
    pub path: Option<String>,
    pub resolved_from: String,
}

impl DataSourceInfo {
    pub fn none() -> Self {
        Self {
            kind: DataSourceKind::None,
            path: None,
            resolved_from: "none".to_string(),
        }
    }
}

/// Per-message record parsed from SQLite or legacy JSON storage.
/// Internal to the crate; not part of the IPC surface.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MessageRecord {
    pub date: String,
    pub provider_id: String,
    pub model_id: String,
    /// Raw `tokens.input` as reported by the provider (may already
    /// include cache-read tokens; see [`normalize_prompt_tokens`]).
    pub input: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub output: u64,
    pub reasoning: u64,
    pub cost: f64,
    /// Time to first token in ms (`time.firstToken - time.created`);
    /// `None` when either timestamp is missing or inconsistent.
    pub ttft_ms: Option<f64>,
    /// Tokens per second over the streaming generation window
    /// (`(output + reasoning) * 1000 / (streamed - firstToken)`);
    /// `None` when the window or tokens are unavailable.
    pub tps: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DailyStats {
    pub date: String,
    pub uncached_input: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub output: u64,
    pub reasoning: u64,
    pub total_tokens: u64,
    pub total_prompt_tokens: u64,
    pub cache_hit_rate: f64,
    pub request_count: u64,
    pub cost: f64,
    pub avg_tps: Option<f64>,
    pub avg_ttft_ms: Option<f64>,
    pub tps_sample_count: u64,
    pub ttft_sample_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModelStats {
    pub provider_id: String,
    pub model_id: String,
    pub model_key: String,
    pub uncached_input: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub output: u64,
    pub reasoning: u64,
    pub total_tokens: u64,
    pub total_prompt_tokens: u64,
    pub cache_hit_rate: f64,
    pub request_count: u64,
    pub cost: f64,
    pub share_percent: f64,
    pub avg_tps: Option<f64>,
    pub avg_ttft_ms: Option<f64>,
    pub tps_sample_count: u64,
    pub ttft_sample_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AnalyticsSummary {
    pub total_tokens: u64,
    pub uncached_input: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub output: u64,
    pub reasoning: u64,
    pub total_prompt_tokens: u64,
    pub overall_cache_hit_rate: f64,
    pub total_requests: u64,
    pub total_cost: f64,
    pub top_model: Option<String>,
    pub avg_tps: Option<f64>,
    pub avg_ttft_ms: Option<f64>,
    pub tps_sample_count: u64,
    pub ttft_sample_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AnalyticsReport {
    pub source: DataSourceInfo,
    pub summary: AnalyticsSummary,
    pub daily: Vec<DailyStats>,
    pub models: Vec<ModelStats>,
    pub available_models: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AnalyticsFilter {
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    /// `provider/model` key; `None` means all models.
    pub model_key: Option<String>,
}

/// Providers whose reported `input` already includes `cache.read`
/// tokens. For these, `input` is treated as the total prompt size so
/// cache-read tokens are not counted twice.
const INCLUSIVE_INPUT_PROVIDERS: &[&str] = &[
    "openai",
    "azure",
    "openrouter",
    "deepseek",
    "xai",
    "groq",
    "google",
    "gemini",
    "vertex",
];

/// Split raw `tokens.input` into (uncached input, total prompt tokens).
///
/// For providers whose `input` already includes `cache.read` (and when
/// that is consistent, i.e. `raw_input >= cache_read && cache_read > 0`),
/// the raw input is the total prompt size and `uncached = input - cache_read`.
/// All other providers report uncached input only, so the cache-read
/// tokens are added on top.
pub fn normalize_prompt_tokens(
    provider_id: &str,
    raw_input: u64,
    cache_read: u64,
    cache_write: u64,
) -> (u64, u64) {
    let _ = cache_write;
    let inclusive = INCLUSIVE_INPUT_PROVIDERS
        .iter()
        .any(|p| p.eq_ignore_ascii_case(provider_id))
        && raw_input >= cache_read
        && cache_read > 0;
    if inclusive {
        (raw_input - cache_read, raw_input)
    } else {
        (raw_input, raw_input + cache_read)
    }
}

/// KV cache hit rate in percent: `cache_read / total_prompt_tokens * 100`.
/// Guards against division by zero and clamps to `0.0..=100.0`.
pub fn calculate_cache_hit_rate(cache_read: u64, total_prompt_tokens: u64) -> f64 {
    if total_prompt_tokens == 0 {
        return 0.0;
    }
    let rate = cache_read as f64 / total_prompt_tokens as f64 * 100.0;
    rate.clamp(0.0, 100.0)
}

fn model_key(provider_id: &str, model_id: &str) -> String {
    format!("{provider_id}/{model_id}")
}

fn record_matches_filter(record: &MessageRecord, filter: &AnalyticsFilter) -> bool {
    if let Some(start) = &filter.start_date {
        if record.date.as_str() < start.as_str() {
            return false;
        }
    }
    if let Some(end) = &filter.end_date {
        if record.date.as_str() > end.as_str() {
            return false;
        }
    }
    if let Some(key) = &filter.model_key {
        if model_key(&record.provider_id, &record.model_id) != *key {
            return false;
        }
    }
    true
}

/// Accumulated token sums for one group (a date or a model).
#[derive(Default)]
struct GroupSums {
    uncached_input: u64,
    cache_read: u64,
    cache_write: u64,
    output: u64,
    reasoning: u64,
    request_count: u64,
    cost: f64,
    tps_sum: f64,
    tps_count: u64,
    ttft_sum: f64,
    ttft_count: u64,
}

impl GroupSums {
    fn add(&mut self, record: &MessageRecord) {
        let (uncached, _total_prompt) = normalize_prompt_tokens(
            &record.provider_id,
            record.input,
            record.cache_read,
            record.cache_write,
        );
        self.uncached_input += uncached;
        self.cache_read += record.cache_read;
        self.cache_write += record.cache_write;
        self.output += record.output;
        self.reasoning += record.reasoning;
        self.request_count += 1;
        self.cost += record.cost;
        if let Some(tps) = record.tps {
            self.tps_sum += tps;
            self.tps_count += 1;
        }
        if let Some(ttft) = record.ttft_ms {
            self.ttft_sum += ttft;
            self.ttft_count += 1;
        }
    }

    /// Arithmetic mean TPS over valid samples; `None` when there are none.
    fn avg_tps(&self) -> Option<f64> {
        (self.tps_count > 0).then(|| self.tps_sum / self.tps_count as f64)
    }

    /// Arithmetic mean TTFT in ms over valid samples; `None` when there are none.
    fn avg_ttft_ms(&self) -> Option<f64> {
        (self.ttft_count > 0).then(|| self.ttft_sum / self.ttft_count as f64)
    }

    fn total_tokens(&self) -> u64 {
        self.uncached_input + self.cache_read + self.cache_write + self.output + self.reasoning
    }

    fn total_prompt_tokens(&self) -> u64 {
        self.uncached_input + self.cache_read
    }
}

/// Aggregate parsed records into a full analytics report, applying the
/// date/model filter and computing summary, per-day and per-model stats.
pub(crate) fn aggregate_records(
    records: &[MessageRecord],
    filter: &AnalyticsFilter,
    source: DataSourceInfo,
    warnings: Vec<String>,
) -> AnalyticsReport {
    // Available models are collected before model filtering so the UI can
    // still offer every model seen in the data.
    let mut available: Vec<String> = records
        .iter()
        .map(|r| model_key(&r.provider_id, &r.model_id))
        .collect();
    available.sort();
    available.dedup();

    let filtered: Vec<&MessageRecord> = records
        .iter()
        .filter(|r| record_matches_filter(r, filter))
        .collect();

    let mut daily_map: std::collections::BTreeMap<&str, GroupSums> = Default::default();
    let mut model_map: std::collections::BTreeMap<(String, String), GroupSums> = Default::default();
    let mut overall = GroupSums::default();
    for record in &filtered {
        daily_map
            .entry(record.date.as_str())
            .or_default()
            .add(record);
        model_map
            .entry((record.provider_id.clone(), record.model_id.clone()))
            .or_default()
            .add(record);
        overall.add(record);
    }

    let daily: Vec<DailyStats> = daily_map
        .into_iter()
        .map(|(date, sums)| DailyStats {
            date: date.to_string(),
            uncached_input: sums.uncached_input,
            cache_read: sums.cache_read,
            cache_write: sums.cache_write,
            output: sums.output,
            reasoning: sums.reasoning,
            total_tokens: sums.total_tokens(),
            total_prompt_tokens: sums.total_prompt_tokens(),
            cache_hit_rate: calculate_cache_hit_rate(sums.cache_read, sums.total_prompt_tokens()),
            request_count: sums.request_count,
            cost: sums.cost,
            avg_tps: sums.avg_tps(),
            avg_ttft_ms: sums.avg_ttft_ms(),
            tps_sample_count: sums.tps_count,
            ttft_sample_count: sums.ttft_count,
        })
        .collect();

    let grand_total = overall.total_tokens();
    let mut models: Vec<ModelStats> = model_map
        .into_iter()
        .map(|((provider_id, model_id), sums)| {
            let total_tokens = sums.total_tokens();
            let share_percent = if grand_total == 0 {
                0.0
            } else {
                (total_tokens as f64 / grand_total as f64 * 100.0).clamp(0.0, 100.0)
            };
            let key = model_key(&provider_id, &model_id);
            ModelStats {
                provider_id,
                model_id,
                model_key: key,
                uncached_input: sums.uncached_input,
                cache_read: sums.cache_read,
                cache_write: sums.cache_write,
                output: sums.output,
                reasoning: sums.reasoning,
                total_tokens,
                total_prompt_tokens: sums.total_prompt_tokens(),
                cache_hit_rate: calculate_cache_hit_rate(
                    sums.cache_read,
                    sums.total_prompt_tokens(),
                ),
                request_count: sums.request_count,
                cost: sums.cost,
                share_percent,
                avg_tps: sums.avg_tps(),
                avg_ttft_ms: sums.avg_ttft_ms(),
                tps_sample_count: sums.tps_count,
                ttft_sample_count: sums.ttft_count,
            }
        })
        .collect();
    // Descending by token usage; deterministic tie-break on the model key.
    models.sort_by(|a, b| {
        b.total_tokens
            .cmp(&a.total_tokens)
            .then_with(|| a.model_key.cmp(&b.model_key))
    });

    let summary = AnalyticsSummary {
        total_tokens: overall.total_tokens(),
        uncached_input: overall.uncached_input,
        cache_read: overall.cache_read,
        cache_write: overall.cache_write,
        output: overall.output,
        reasoning: overall.reasoning,
        total_prompt_tokens: overall.total_prompt_tokens(),
        overall_cache_hit_rate: calculate_cache_hit_rate(
            overall.cache_read,
            overall.total_prompt_tokens(),
        ),
        total_requests: overall.request_count,
        total_cost: overall.cost,
        top_model: models.first().map(|m| m.model_key.clone()),
        avg_tps: overall.avg_tps(),
        avg_ttft_ms: overall.avg_ttft_ms(),
        tps_sample_count: overall.tps_count,
        ttft_sample_count: overall.ttft_count,
    };

    AnalyticsReport {
        source,
        summary,
        daily,
        models,
        available_models: available,
        warnings,
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn record(date: &str, provider: &str, model: &str, input: u64) -> MessageRecord {
        record_with(provider, model, date, input, 0, 0, 0, 0, 0.0)
    }

    #[allow(clippy::too_many_arguments)]
    fn record_with(
        provider: &str,
        model: &str,
        date: &str,
        input: u64,
        cache_read: u64,
        cache_write: u64,
        output: u64,
        reasoning: u64,
        cost: f64,
    ) -> MessageRecord {
        MessageRecord {
            date: date.to_string(),
            provider_id: provider.to_string(),
            model_id: model.to_string(),
            input,
            cache_read,
            cache_write,
            output,
            reasoning,
            cost,
            ttft_ms: None,
            tps: None,
        }
    }

    fn record_perf(
        date: &str,
        provider: &str,
        model: &str,
        ttft_ms: Option<f64>,
        tps: Option<f64>,
    ) -> MessageRecord {
        MessageRecord {
            date: date.to_string(),
            provider_id: provider.to_string(),
            model_id: model.to_string(),
            input: 0,
            cache_read: 0,
            cache_write: 0,
            output: 0,
            reasoning: 0,
            cost: 0.0,
            ttft_ms,
            tps,
        }
    }

    fn source() -> DataSourceInfo {
        DataSourceInfo {
            kind: DataSourceKind::Sqlite,
            path: Some("/tmp/opencode.db".to_string()),
            resolved_from: "test".to_string(),
        }
    }

    #[test]
    fn normalize_inclusive_provider_subtracts_cache_read() {
        // openai-style: input already includes cache.read.
        let (uncached, total) = normalize_prompt_tokens("openai", 1000, 800, 50);
        assert_eq!((uncached, total), (200, 1000));
    }

    #[test]
    fn normalize_inclusive_provider_without_cache_read() {
        let (uncached, total) = normalize_prompt_tokens("openai", 1000, 0, 0);
        assert_eq!((uncached, total), (1000, 1000));
    }

    #[test]
    fn normalize_inclusive_provider_inconsistent_counts_falls_back() {
        // raw_input < cache_read cannot be "input includes cache.read";
        // treat as uncached-only to avoid negative input.
        let (uncached, total) = normalize_prompt_tokens("openai", 100, 300, 0);
        assert_eq!((uncached, total), (100, 400));
    }

    #[test]
    fn normalize_exclusive_providers_add_cache_read() {
        for provider in ["anthropic", "bedrock", "ollama", "opencode"] {
            let (uncached, total) = normalize_prompt_tokens(provider, 1000, 800, 50);
            assert_eq!(
                (uncached, total),
                (1000, 1800),
                "provider {provider} should count cache_read on top of input"
            );
        }
    }

    #[test]
    fn normalize_provider_matching_is_case_insensitive() {
        let (uncached, total) = normalize_prompt_tokens("OpenAI", 1000, 800, 0);
        assert_eq!((uncached, total), (200, 1000));
    }

    #[test]
    fn cache_hit_rate_basic() {
        assert_eq!(calculate_cache_hit_rate(25, 100), 25.0);
        assert_eq!(calculate_cache_hit_rate(0, 100), 0.0);
        assert_eq!(calculate_cache_hit_rate(100, 100), 100.0);
    }

    #[test]
    fn cache_hit_rate_guards_zero_division() {
        assert_eq!(calculate_cache_hit_rate(0, 0), 0.0);
        assert_eq!(calculate_cache_hit_rate(50, 0), 0.0);
    }

    #[test]
    fn cache_hit_rate_clamps_to_100() {
        assert_eq!(calculate_cache_hit_rate(150, 100), 100.0);
    }

    #[test]
    fn aggregate_empty_records() {
        let report = aggregate_records(&[], &AnalyticsFilter::default(), source(), vec![]);
        assert_eq!(report.daily.len(), 0);
        assert_eq!(report.models.len(), 0);
        assert_eq!(report.available_models.len(), 0);
        assert_eq!(report.summary.total_tokens, 0);
        assert_eq!(report.summary.total_requests, 0);
        assert_eq!(report.summary.overall_cache_hit_rate, 0.0);
        assert_eq!(report.summary.top_model, None);
    }

    #[test]
    fn aggregate_groups_daily_ascending() {
        let records = vec![
            record("2026-01-02", "anthropic", "claude", 100),
            record("2026-01-01", "anthropic", "claude", 200),
            record("2026-01-02", "anthropic", "claude", 50),
        ];
        let report = aggregate_records(&records, &AnalyticsFilter::default(), source(), vec![]);
        let dates: Vec<&str> = report.daily.iter().map(|d| d.date.as_str()).collect();
        assert_eq!(dates, ["2026-01-01", "2026-01-02"]);
        let day2 = report
            .daily
            .iter()
            .find(|d| d.date == "2026-01-02")
            .unwrap();
        assert_eq!(day2.request_count, 2);
        // anthropic is uncached-only: total prompt = input + cache_read.
        assert_eq!(day2.uncached_input, 150);
        assert_eq!(day2.total_prompt_tokens, 150);
        assert_eq!(day2.total_tokens, 150);
    }

    #[test]
    fn aggregate_models_sorted_descending_with_shares() {
        let records = vec![
            record("2026-01-01", "anthropic", "small", 100),
            record("2026-01-01", "openai", "big", 300),
        ];
        let report = aggregate_records(&records, &AnalyticsFilter::default(), source(), vec![]);
        assert_eq!(report.models.len(), 2);
        assert_eq!(report.models[0].model_key, "openai/big");
        assert_eq!(report.models[1].model_key, "anthropic/small");
        assert_eq!(report.summary.top_model.as_deref(), Some("openai/big"));
        // openai/big: 300 of 400 total tokens.
        assert!((report.models[0].share_percent - 75.0).abs() < 1e-9);
        assert!((report.models[1].share_percent - 25.0).abs() < 1e-9);
        assert_eq!(report.summary.total_tokens, 400);
    }

    #[test]
    fn aggregate_available_models_ignores_model_filter() {
        let records = vec![
            record("2026-01-01", "anthropic", "claude", 100),
            record("2026-01-01", "openai", "gpt", 100),
        ];
        let filter = AnalyticsFilter {
            model_key: Some("anthropic/claude".to_string()),
            ..Default::default()
        };
        let report = aggregate_records(&records, &filter, source(), vec![]);
        // Both models remain available for the UI filter even though only
        // one passed the model filter.
        assert_eq!(report.available_models, ["anthropic/claude", "openai/gpt"]);
        assert_eq!(report.models.len(), 1);
        assert_eq!(report.summary.total_requests, 1);
    }

    #[test]
    fn aggregate_date_range_filter() {
        let records = vec![
            record("2026-01-01", "anthropic", "claude", 100),
            record("2026-01-05", "anthropic", "claude", 100),
            record("2026-01-09", "anthropic", "claude", 100),
        ];
        let filter = AnalyticsFilter {
            start_date: Some("2026-01-02".to_string()),
            end_date: Some("2026-01-08".to_string()),
            ..Default::default()
        };
        let report = aggregate_records(&records, &filter, source(), vec![]);
        assert_eq!(report.daily.len(), 1);
        assert_eq!(report.daily[0].date, "2026-01-05");
        // available_models still reflects all records.
        assert_eq!(report.available_models, ["anthropic/claude"]);
    }

    #[test]
    fn aggregate_cache_hit_rate_and_provider_normalization() {
        // openai reports input inclusive of cache.read: 1000 total, 800 read.
        let records = vec![record_with(
            "openai",
            "gpt",
            "2026-01-01",
            1000,
            800,
            0,
            100,
            0,
            0.5,
        )];
        let report = aggregate_records(&records, &AnalyticsFilter::default(), source(), vec![]);
        let summary = &report.summary;
        assert_eq!(summary.uncached_input, 200);
        assert_eq!(summary.cache_read, 800);
        assert_eq!(summary.total_prompt_tokens, 1000);
        assert_eq!(summary.total_tokens, 1100);
        assert!((summary.overall_cache_hit_rate - 80.0).abs() < 1e-9);
        assert!((summary.total_cost - 0.5).abs() < 1e-9);
    }

    #[test]
    fn aggregate_passes_through_source_and_warnings() {
        let report = aggregate_records(
            &[],
            &AnalyticsFilter::default(),
            source(),
            vec!["w1".to_string()],
        );
        assert_eq!(report.source.kind, DataSourceKind::Sqlite);
        assert_eq!(report.warnings, ["w1"]);
    }

    #[test]
    fn aggregate_perf_means_and_sample_counts() {
        // Two records on the same day with TPS/TTFT samples, one without.
        let records = vec![
            record_perf("2026-01-01", "anthropic", "claude", Some(100.0), Some(50.0)),
            record_perf(
                "2026-01-01",
                "anthropic",
                "claude",
                Some(300.0),
                Some(150.0),
            ),
            record_perf("2026-01-01", "anthropic", "claude", None, None),
        ];
        let report = aggregate_records(&records, &AnalyticsFilter::default(), source(), vec![]);

        let day = &report.daily[0];
        assert_eq!(day.tps_sample_count, 2);
        assert_eq!(day.ttft_sample_count, 2);
        assert!((day.avg_tps.unwrap() - 100.0).abs() < 1e-9);
        assert!((day.avg_ttft_ms.unwrap() - 200.0).abs() < 1e-9);

        let model = &report.models[0];
        assert_eq!(model.tps_sample_count, 2);
        assert_eq!(model.ttft_sample_count, 2);
        assert!((model.avg_tps.unwrap() - 100.0).abs() < 1e-9);
        assert!((model.avg_ttft_ms.unwrap() - 200.0).abs() < 1e-9);

        let summary = &report.summary;
        assert_eq!(summary.tps_sample_count, 2);
        assert_eq!(summary.ttft_sample_count, 2);
        assert!((summary.avg_tps.unwrap() - 100.0).abs() < 1e-9);
        assert!((summary.avg_ttft_ms.unwrap() - 200.0).abs() < 1e-9);
    }

    #[test]
    fn aggregate_perf_without_samples_is_none() {
        let records = vec![record("2026-01-01", "ollama", "local", 10)];
        let report = aggregate_records(&records, &AnalyticsFilter::default(), source(), vec![]);

        let day = &report.daily[0];
        assert_eq!(day.tps_sample_count, 0);
        assert_eq!(day.ttft_sample_count, 0);
        assert_eq!(day.avg_tps, None);
        assert_eq!(day.avg_ttft_ms, None);

        let model = &report.models[0];
        assert_eq!(model.tps_sample_count, 0);
        assert_eq!(model.ttft_sample_count, 0);
        assert_eq!(model.avg_tps, None);
        assert_eq!(model.avg_ttft_ms, None);

        assert_eq!(report.summary.tps_sample_count, 0);
        assert_eq!(report.summary.ttft_sample_count, 0);
        assert_eq!(report.summary.avg_tps, None);
        assert_eq!(report.summary.avg_ttft_ms, None);
    }

    #[test]
    fn aggregate_perf_means_ignore_filtered_out_records() {
        let records = vec![
            record_perf("2026-01-01", "anthropic", "claude", Some(100.0), Some(10.0)),
            record_perf("2026-01-02", "openai", "gpt", Some(900.0), Some(999.0)),
        ];
        let filter = AnalyticsFilter {
            end_date: Some("2026-01-01".to_string()),
            ..Default::default()
        };
        let report = aggregate_records(&records, &filter, source(), vec![]);
        let summary = &report.summary;
        assert_eq!(summary.tps_sample_count, 1);
        assert_eq!(summary.ttft_sample_count, 1);
        assert!((summary.avg_tps.unwrap() - 10.0).abs() < 1e-9);
        assert!((summary.avg_ttft_ms.unwrap() - 100.0).abs() < 1e-9);
    }
}
