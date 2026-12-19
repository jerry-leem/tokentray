use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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

#[derive(Debug, Default, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentId {
    #[default]
    Opencode,
    Codex,
    Claude,
    Agy,
    Grok,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawUsage {
    pub date: String,
    pub model_id: String,
    pub input: Option<u64>,
    pub output: Option<u64>,
    pub cache_read: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentSource {
    pub agent_id: AgentId,
    pub status: SourceStatus,
    pub errors: u64,
    pub excluded: u64,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SourceStatus {
    Ready,
    Empty,
    Missing,
    Partial,
    Raw,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentStats {
    pub agent_id: AgentId,
    pub total_tokens: u64,
    pub requests: u64,
    pub observations: u64,
    pub cache_hit_rate: Option<f64>,
    pub avg_tps: Option<f64>,
    pub median_ttft_ms: Option<f64>,
    pub cache_samples: u64,
    pub cost_samples: u64,
    pub known_cost: f64,
    pub tps_samples: u64,
    pub ttft_samples: u64,
}

/// Per-message record parsed from SQLite or legacy JSON storage.
/// Internal to the crate; not part of the IPC surface.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct MessageRecord {
    pub agent_id: AgentId,
    pub request_known: bool,
    /// Number of model calls represented by this record; `0` defaults to `1`.
    pub calls: u64,
    pub cost_known: bool,
    pub cache_known: bool,
    pub unclassified: u64,
    pub date: String,
    pub provider_id: String,
    pub model_id: String,
    /// Raw `tokens.input` as reported by the provider: the uncached input
    /// (OpenCode stores `prompt_tokens - cached_tokens` here; see
    /// [`normalize_prompt_tokens`]).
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
    /// Generated tokens (`output + reasoning`) of the streaming window;
    /// `None` together with [`Self::tps_duration_ms`] when unavailable.
    pub tps_gen_tokens: Option<u64>,
    /// Streaming generation window in ms (`streamed - firstToken`);
    /// `None` when the window or tokens are unavailable.
    pub tps_duration_ms: Option<u64>,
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
    pub unclassified: u64,
    pub cache_denominator: u64,
    pub cache_numerator: u64,
    /// Tokens the model actually processed: excludes cache-read tokens
    /// reused from the KV cache (`uncached_input + cache_write + output + reasoning`).
    pub processed_tokens: u64,
    pub total_prompt_tokens: u64,
    pub cache_hit_rate: f64,
    pub observations: u64,
    pub request_count: u64,
    pub cost: Option<f64>,
    pub avg_tps: Option<f64>,
    pub avg_ttft_ms: Option<f64>,
    /// Median (p50) time to first token in ms over the TTFT samples.
    pub median_ttft_ms: Option<f64>,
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
    pub unclassified: u64,
    pub cache_denominator: u64,
    pub cache_numerator: u64,
    /// Tokens the model actually processed: excludes cache-read tokens
    /// reused from the KV cache (`uncached_input + cache_write + output + reasoning`).
    pub processed_tokens: u64,
    pub total_prompt_tokens: u64,
    pub cache_hit_rate: f64,
    pub observations: u64,
    pub request_count: u64,
    pub cost: Option<f64>,
    pub share_percent: f64,
    pub avg_tps: Option<f64>,
    pub avg_ttft_ms: Option<f64>,
    /// Median (p50) time to first token in ms over the TTFT samples.
    pub median_ttft_ms: Option<f64>,
    pub tps_sample_count: u64,
    pub ttft_sample_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AnalyticsSummary {
    pub total_tokens: u64,
    pub unclassified: u64,
    pub cache_denominator: u64,
    pub cache_numerator: u64,
    /// Tokens the model actually processed: excludes cache-read tokens
    /// reused from the KV cache (`uncached_input + cache_write + output + reasoning`).
    pub processed_tokens: u64,
    pub uncached_input: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub output: u64,
    pub reasoning: u64,
    pub total_prompt_tokens: u64,
    pub overall_cache_hit_rate: f64,
    pub observations: u64,
    pub total_requests: u64,
    pub total_cost: Option<f64>,
    pub top_model: Option<String>,
    pub avg_tps: Option<f64>,
    pub avg_ttft_ms: Option<f64>,
    /// Median (p50) time to first token in ms over the TTFT samples.
    pub median_ttft_ms: Option<f64>,
    pub tps_sample_count: u64,
    pub ttft_sample_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TodayStats {
    pub date: String,
    pub summary: AnalyticsSummary,
    pub agents: BTreeMap<AgentId, AnalyticsSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AnalyticsReport {
    pub source: DataSourceInfo,
    pub filter: AnalyticsFilter,
    pub sources: Vec<AgentSource>,
    pub agents: Vec<AgentStats>,
    pub raw_usage: Vec<RawUsage>,
    pub summary: AnalyticsSummary,
    pub today: TodayStats,
    pub daily: Vec<DailyStats>,
    pub models: Vec<ModelStats>,
    pub available_models: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AnalyticsFilter {
    pub agent_id: Option<AgentId>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    /// `provider/model` key; `None` means all models.
    pub model_key: Option<String>,
}

/// Split raw `tokens.input` into (uncached input, total prompt tokens).
///
/// OpenCode stores `tokens.input` as the uncached input
/// (`prompt_tokens - cached_tokens`) for every provider, so the raw input
/// is always counted as-is and the cache-read tokens are added on top.
/// `provider_id` and `cache_write` are accepted for call-site symmetry but
/// play no role in the split.
pub fn normalize_prompt_tokens(
    provider_id: &str,
    raw_input: u64,
    cache_read: u64,
    cache_write: u64,
) -> (u64, u64) {
    let _ = provider_id;
    let _ = cache_write;
    (raw_input, raw_input + cache_read)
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

/// Accumulated token sums for one group (a date or a model).
#[derive(Default)]
struct GroupSums {
    unclassified: u64,
    observations: u64,
    cache_samples: u64,
    cost_samples: u64,
    cache_numerator: u64,
    cache_denominator: u64,
    uncached_input: u64,
    cache_read: u64,
    cache_write: u64,
    output: u64,
    reasoning: u64,
    request_count: u64,
    cost: f64,
    tps_gen_tokens_sum: u64,
    tps_duration_ms_sum: u64,
    tps_count: u64,
    ttft_samples: Vec<f64>,
}

impl GroupSums {
    fn add(&mut self, record: &MessageRecord) {
        let (uncached, _total_prompt) = normalize_prompt_tokens(
            &record.provider_id,
            record.input,
            record.cache_read,
            record.cache_write,
        );
        let weight = record.calls.max(1);
        self.uncached_input += uncached;
        self.cache_read += record.cache_read;
        self.cache_write += record.cache_write;
        self.output += record.output;
        self.reasoning += record.reasoning;
        self.observations += weight;
        self.request_count += if record.request_known { weight } else { 0 };
        self.unclassified += record.unclassified;
        self.cost_samples += if record.cost_known { weight } else { 0 };
        if record.cache_known {
            self.cache_samples += weight;
            self.cache_numerator += record.cache_read;
            self.cache_denominator += record.input + record.cache_read;
        }
        self.cost += record.cost;
        if let (Some(gen_tokens), Some(duration_ms)) =
            (record.tps_gen_tokens, record.tps_duration_ms)
        {
            self.tps_gen_tokens_sum += gen_tokens;
            self.tps_duration_ms_sum += duration_ms;
            self.tps_count += 1;
        }
        if let Some(ttft) = record.ttft_ms {
            self.ttft_samples.push(ttft);
        }
    }

    /// Token-weighted mean TPS: total generated tokens over the total
    /// streaming window. `None` when there are no valid samples.
    fn avg_tps(&self) -> Option<f64> {
        if self.tps_gen_tokens_sum == 0 || self.tps_duration_ms_sum == 0 {
            return None;
        }
        Some(self.tps_gen_tokens_sum as f64 * 1000.0 / self.tps_duration_ms_sum as f64)
    }

    /// Arithmetic mean TTFT in ms over valid samples; `None` when there are none.
    fn avg_ttft_ms(&self) -> Option<f64> {
        if self.ttft_samples.is_empty() {
            return None;
        }
        let sum: f64 = self.ttft_samples.iter().sum();
        Some(sum / self.ttft_samples.len() as f64)
    }

    /// Median (p50) TTFT in ms over valid samples: the middle value for an
    /// odd count, the mean of the two middle values for an even count;
    /// `None` when there are no samples.
    fn median_ttft_ms(&self) -> Option<f64> {
        if self.ttft_samples.is_empty() {
            return None;
        }
        let mut sorted = self.ttft_samples.clone();
        sorted.sort_by(f64::total_cmp);
        let mid = sorted.len() / 2;
        if sorted.len() % 2 == 1 {
            Some(sorted[mid])
        } else {
            Some((sorted[mid - 1] + sorted[mid]) / 2.0)
        }
    }

    fn total_tokens(&self) -> u64 {
        self.unclassified
            + self.uncached_input
            + self.cache_read
            + self.cache_write
            + self.output
            + self.reasoning
    }

    fn processed_tokens(&self) -> u64 {
        self.uncached_input + self.cache_write + self.output + self.reasoning
    }

    fn total_prompt_tokens(&self) -> u64 {
        self.uncached_input + self.cache_read
    }

    fn summary(&self, top_model: Option<String>) -> AnalyticsSummary {
        AnalyticsSummary {
            total_tokens: self.total_tokens(),
            unclassified: self.unclassified,
            cache_denominator: self.cache_denominator,
            cache_numerator: self.cache_numerator,
            processed_tokens: self.processed_tokens(),
            uncached_input: self.uncached_input,
            cache_read: self.cache_read,
            cache_write: self.cache_write,
            output: self.output,
            reasoning: self.reasoning,
            total_prompt_tokens: self.total_prompt_tokens(),
            overall_cache_hit_rate: calculate_cache_hit_rate(
                self.cache_numerator,
                self.cache_denominator,
            ),
            observations: self.observations,
            total_requests: self.request_count,
            total_cost: (self.cost_samples > 0).then_some(self.cost),
            top_model,
            avg_tps: self.avg_tps(),
            avg_ttft_ms: self.avg_ttft_ms(),
            median_ttft_ms: self.median_ttft_ms(),
            tps_sample_count: self.tps_count,
            ttft_sample_count: self.ttft_samples.len() as u64,
        }
    }
}

#[derive(Default)]
struct TodayGroup {
    sums: GroupSums,
    model_tokens: BTreeMap<String, u64>,
}

impl TodayGroup {
    fn add(&mut self, record: &MessageRecord, key: String) {
        let before = self.sums.total_tokens();
        self.sums.add(record);
        *self.model_tokens.entry(key).or_default() += self.sums.total_tokens() - before;
    }

    fn summary(self) -> AnalyticsSummary {
        // max_by_key keeps the last tie, so prefer the smallest model key.
        let top_model = self
            .model_tokens
            .into_iter()
            .rev()
            .max_by_key(|(_, tokens)| *tokens)
            .map(|(key, _)| key);
        self.sums.summary(top_model)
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
    let today = chrono::Local::now().date_naive().to_string();
    aggregate_records_on(records, filter, source, warnings, today)
}

fn aggregate_records_on(
    records: &[MessageRecord],
    filter: &AnalyticsFilter,
    source: DataSourceInfo,
    warnings: Vec<String>,
    today: String,
) -> AnalyticsReport {
    let mut available = std::collections::BTreeSet::new();
    let mut today_total = TodayGroup::default();
    let mut today_agents = BTreeMap::<AgentId, TodayGroup>::new();
    let mut daily_map: BTreeMap<&str, GroupSums> = Default::default();
    let mut model_map: BTreeMap<(String, String), GroupSums> = Default::default();
    let mut agent_map = BTreeMap::<AgentId, GroupSums>::new();
    let mut overall = GroupSums::default();
    for record in records {
        if filter.agent_id.is_some_and(|id| id != record.agent_id) {
            continue;
        }
        let key = model_key(&record.provider_id, &record.model_id);
        let matches_model = filter.model_key.as_ref().is_none_or(|k| k == &key);
        if matches_model && record.date == today {
            today_total.add(record, key.clone());
            today_agents
                .entry(record.agent_id)
                .or_default()
                .add(record, key.clone());
        }
        available.insert(key);
        if !matches_model
            || filter.start_date.as_ref().is_some_and(|d| &record.date < d)
            || filter.end_date.as_ref().is_some_and(|d| &record.date > d)
        {
            continue;
        }
        daily_map
            .entry(record.date.as_str())
            .or_default()
            .add(record);
        model_map
            .entry((record.provider_id.clone(), record.model_id.clone()))
            .or_default()
            .add(record);
        agent_map.entry(record.agent_id).or_default().add(record);
        overall.add(record);
    }

    let daily: Vec<DailyStats> = daily_map
        .into_iter()
        .map(|(date, sums)| DailyStats {
            date: date.to_string(),
            unclassified: sums.unclassified,
            cache_denominator: sums.cache_denominator,
            cache_numerator: sums.cache_numerator,
            uncached_input: sums.uncached_input,
            cache_read: sums.cache_read,
            cache_write: sums.cache_write,
            output: sums.output,
            reasoning: sums.reasoning,
            total_tokens: sums.total_tokens(),
            processed_tokens: sums.processed_tokens(),
            total_prompt_tokens: sums.total_prompt_tokens(),
            cache_hit_rate: calculate_cache_hit_rate(sums.cache_numerator, sums.cache_denominator),
            observations: sums.observations,
            request_count: sums.request_count,
            cost: (sums.cost_samples > 0).then_some(sums.cost),
            avg_tps: sums.avg_tps(),
            avg_ttft_ms: sums.avg_ttft_ms(),
            median_ttft_ms: sums.median_ttft_ms(),
            tps_sample_count: sums.tps_count,
            ttft_sample_count: sums.ttft_samples.len() as u64,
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
                unclassified: sums.unclassified,
                cache_denominator: sums.cache_denominator,
                cache_numerator: sums.cache_numerator,
                uncached_input: sums.uncached_input,
                cache_read: sums.cache_read,
                cache_write: sums.cache_write,
                output: sums.output,
                reasoning: sums.reasoning,
                total_tokens,
                processed_tokens: sums.processed_tokens(),
                total_prompt_tokens: sums.total_prompt_tokens(),
                cache_hit_rate: calculate_cache_hit_rate(
                    sums.cache_numerator,
                    sums.cache_denominator,
                ),
                observations: sums.observations,
                request_count: sums.request_count,
                cost: (sums.cost_samples > 0).then_some(sums.cost),
                share_percent,
                avg_tps: sums.avg_tps(),
                avg_ttft_ms: sums.avg_ttft_ms(),
                median_ttft_ms: sums.median_ttft_ms(),
                tps_sample_count: sums.tps_count,
                ttft_sample_count: sums.ttft_samples.len() as u64,
            }
        })
        .collect();
    // Descending by token usage; deterministic tie-break on the model key.
    models.sort_by(|a, b| {
        b.total_tokens
            .cmp(&a.total_tokens)
            .then_with(|| a.model_key.cmp(&b.model_key))
    });

    let summary = overall.summary(models.first().map(|m| m.model_key.clone()));

    AnalyticsReport {
        source,
        filter: filter.clone(),
        sources: vec![],
        raw_usage: vec![],
        agents: agent_map
            .into_iter()
            .map(|(agent_id, s)| AgentStats {
                agent_id,
                total_tokens: s.total_tokens(),
                requests: s.request_count,
                observations: s.observations,
                cost_samples: s.cost_samples,
                cache_hit_rate: (s.cache_denominator > 0)
                    .then(|| calculate_cache_hit_rate(s.cache_numerator, s.cache_denominator)),
                avg_tps: s.avg_tps(),
                median_ttft_ms: s.median_ttft_ms(),
                cache_samples: s.cache_samples,
                known_cost: s.cost,
                tps_samples: s.tps_count,
                ttft_samples: s.ttft_samples.len() as u64,
            })
            .collect(),
        summary,
        today: TodayStats {
            date: today,
            summary: today_total.summary(),
            agents: today_agents
                .into_iter()
                .map(|(id, group)| (id, group.summary()))
                .collect(),
        },
        daily,
        models,
        available_models: available.into_iter().collect(),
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
            agent_id: AgentId::Opencode,
            request_known: true,
            calls: 1,
            cache_known: true,
            cost_known: true,
            unclassified: 0,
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
            tps_gen_tokens: None,
            tps_duration_ms: None,
        }
    }

    fn record_perf(
        date: &str,
        provider: &str,
        model: &str,
        ttft_ms: Option<f64>,
        tps_gen_tokens: Option<u64>,
        tps_duration_ms: Option<u64>,
    ) -> MessageRecord {
        let tps = match (tps_gen_tokens, tps_duration_ms) {
            (Some(tokens), Some(duration_ms)) if duration_ms > 0 => {
                Some(tokens as f64 * 1000.0 / duration_ms as f64)
            }
            _ => None,
        };
        MessageRecord {
            agent_id: AgentId::Opencode,
            request_known: true,
            calls: 1,
            cache_known: true,
            cost_known: true,
            unclassified: 0,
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
            tps_gen_tokens,
            tps_duration_ms,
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
    fn normalize_never_subtracts_cache_read_for_any_provider() {
        // OpenCode stores uncached input for every provider, so cache_read
        // is always added on top and never subtracted from the raw input.
        for provider in [
            "openai",
            "azure",
            "openrouter",
            "deepseek",
            "xai",
            "groq",
            "google",
            "gemini",
            "vertex",
            "anthropic",
            "bedrock",
            "ollama",
            "opencode",
            "llamacpp",
            "OpenAI",
        ] {
            let (uncached, total) = normalize_prompt_tokens(provider, 1000, 800, 50);
            assert_eq!(
                (uncached, total),
                (1000, 1800),
                "provider {provider} must not double-count cache_read"
            );
        }
    }

    #[test]
    fn normalize_without_cache_read() {
        let (uncached, total) = normalize_prompt_tokens("openai", 1000, 0, 0);
        assert_eq!((uncached, total), (1000, 1000));
    }

    #[test]
    fn normalize_input_smaller_than_cache_read_still_adds() {
        // No provider-specific fallback: input is always uncached.
        let (uncached, total) = normalize_prompt_tokens("openai", 100, 300, 0);
        assert_eq!((uncached, total), (100, 400));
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
        assert_eq!(report.summary.processed_tokens, 0);
        assert_eq!(report.summary.total_requests, 0);
        assert_eq!(report.summary.overall_cache_hit_rate, 0.0);
        assert_eq!(report.summary.top_model, None);
        assert_eq!(report.summary.avg_tps, None);
        assert_eq!(report.summary.median_ttft_ms, None);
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
    fn today_matches_one_day_reports_per_agent_outside_selected_range() {
        let today = "2026-01-09";
        let records = [
            record("2026-01-08", "p", "old", 999),
            record_with("p", "b", today, 60, 40, 0, 0, 0, 0.0),
            record_with("p", "a", today, 20, 0, 10, 20, 0, 0.0),
            record("2026-01-09", "p", "a", 50),
            record_perf(today, "p", "a", Some(200.0), Some(50), Some(1000)),
            record_perf(today, "p", "a", Some(400.0), Some(10), Some(2000)),
            MessageRecord {
                agent_id: AgentId::Codex,
                ..record(today, "p", "b", 80)
            },
            record("2026-01-10", "p", "future", 999),
        ];
        let report = |filter: AnalyticsFilter| {
            aggregate_records_on(&records, &filter, source(), vec![], today.into())
        };
        let prior = report(AnalyticsFilter {
            end_date: Some("2026-01-08".into()),
            ..Default::default()
        });
        assert_eq!(prior.summary.total_tokens, 999);
        assert_eq!(prior.today.summary.total_tokens, 280);
        assert_eq!(prior.today.summary.top_model.as_deref(), Some("p/b"));
        assert_eq!(prior.today.agents.len(), 2);
        let opencode = &prior.today.agents[&AgentId::Opencode];
        assert_eq!(opencode.top_model.as_deref(), Some("p/a"));
        assert_eq!(opencode.processed_tokens, 160);
        assert_eq!(opencode.avg_tps, Some(20.0));
        assert_eq!(opencode.median_ttft_ms, Some(300.0));
        for agent_id in [None, Some(AgentId::Opencode), Some(AgentId::Codex)] {
            let scoped = report(AnalyticsFilter {
                agent_id,
                start_date: Some(today.into()),
                end_date: Some(today.into()),
                ..Default::default()
            });
            assert_eq!(scoped.today.summary, scoped.summary);
            if let Some(id) = agent_id {
                assert_eq!(scoped.today.agents.len(), 1);
                assert_eq!(prior.today.agents[&id], scoped.summary);
            }
        }
    }

    #[test]
    fn today_respects_model_filter_even_when_selected_range_is_empty() {
        let records = [
            record("2026-01-08", "p", "old", 999),
            record("2026-01-09", "p", "a", 42),
            record("2026-01-09", "p", "b", 100),
        ];
        let report = |model: &str| {
            let filter = AnalyticsFilter {
                end_date: Some("2026-01-07".into()),
                model_key: Some(model.into()),
                ..Default::default()
            };
            aggregate_records_on(&records, &filter, source(), vec![], "2026-01-09".into())
        };
        let filtered = report("p/a");
        assert!(filtered.daily.is_empty());
        assert_eq!(filtered.today.summary.processed_tokens, 42);
        assert_eq!(filtered.today.agents[&AgentId::Opencode].total_tokens, 42);
        let empty = report("p/old");
        assert!(empty.today.agents.is_empty());
        assert_eq!(empty.today.summary, empty.summary);
    }

    #[test]
    fn aggregate_cache_hit_rate_with_uncached_input() {
        // input is uncached for every provider: 1000 uncached + 800 read.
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
        assert_eq!(summary.uncached_input, 1000);
        assert_eq!(summary.cache_read, 800);
        assert_eq!(summary.total_prompt_tokens, 1800);
        assert_eq!(summary.total_tokens, 1900);
        assert!((summary.overall_cache_hit_rate - 800.0 / 18.0).abs() < 1e-9);
        assert!((summary.total_cost.unwrap() - 0.5).abs() < 1e-9);
    }

    #[test]
    fn processed_tokens_excludes_cache_read() {
        let records = vec![record_with(
            "anthropic",
            "claude",
            "2026-01-01",
            100, // uncached input
            800, // cache read
            20,  // cache write
            50,  // output
            10,  // reasoning
            0.0,
        )];
        let report = aggregate_records(&records, &AnalyticsFilter::default(), source(), vec![]);
        // total = 100 + 800 + 20 + 50 + 10.
        assert_eq!(report.summary.total_tokens, 980);
        // processed = 100 + 20 + 50 + 10 (cache read excluded).
        assert_eq!(report.summary.processed_tokens, 180);
        let day = &report.daily[0];
        assert_eq!(day.total_tokens, 980);
        assert_eq!(day.processed_tokens, 180);
        let model = &report.models[0];
        assert_eq!(model.total_tokens, 980);
        assert_eq!(model.processed_tokens, 180);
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
            record_perf(
                "2026-01-01",
                "anthropic",
                "claude",
                Some(100.0),
                Some(50),
                Some(1000),
            ),
            record_perf(
                "2026-01-01",
                "anthropic",
                "claude",
                Some(300.0),
                Some(150),
                Some(1000),
            ),
            record_perf("2026-01-01", "anthropic", "claude", None, None, None),
        ];
        let report = aggregate_records(&records, &AnalyticsFilter::default(), source(), vec![]);

        let day = &report.daily[0];
        assert_eq!(day.tps_sample_count, 2);
        assert_eq!(day.ttft_sample_count, 2);
        assert!((day.avg_tps.unwrap() - 100.0).abs() < 1e-9);
        assert!((day.avg_ttft_ms.unwrap() - 200.0).abs() < 1e-9);
        assert!((day.median_ttft_ms.unwrap() - 200.0).abs() < 1e-9);

        let model = &report.models[0];
        assert_eq!(model.tps_sample_count, 2);
        assert_eq!(model.ttft_sample_count, 2);
        assert!((model.avg_tps.unwrap() - 100.0).abs() < 1e-9);
        assert!((model.avg_ttft_ms.unwrap() - 200.0).abs() < 1e-9);
        assert!((model.median_ttft_ms.unwrap() - 200.0).abs() < 1e-9);

        let summary = &report.summary;
        assert_eq!(summary.tps_sample_count, 2);
        assert_eq!(summary.ttft_sample_count, 2);
        assert!((summary.avg_tps.unwrap() - 100.0).abs() < 1e-9);
        assert!((summary.avg_ttft_ms.unwrap() - 200.0).abs() < 1e-9);
        assert!((summary.median_ttft_ms.unwrap() - 200.0).abs() < 1e-9);
    }

    #[test]
    fn avg_tps_is_token_weighted_not_a_mean_of_rates() {
        // 100 tokens in 1000 ms (100 tps) + 900 tokens in 90000 ms (10 tps):
        // the weighted mean is 1000 * 1000 / 91000 ≈ 10.989, not 55.
        let records = vec![
            record_perf(
                "2026-01-01",
                "llamacpp",
                "local",
                None,
                Some(100),
                Some(1000),
            ),
            record_perf(
                "2026-01-01",
                "llamacpp",
                "local",
                None,
                Some(900),
                Some(90_000),
            ),
        ];
        let report = aggregate_records(&records, &AnalyticsFilter::default(), source(), vec![]);
        let expected = 1_000_000.0 / 91_000.0;
        let summary = &report.summary;
        assert!((summary.avg_tps.unwrap() - expected).abs() < 1e-9);
        assert!(
            (summary.avg_tps.unwrap() - 55.0).abs() > 1.0,
            "must not be the plain mean of the two rates"
        );
        assert!((report.daily[0].avg_tps.unwrap() - expected).abs() < 1e-9);
        assert!((report.models[0].avg_tps.unwrap() - expected).abs() < 1e-9);
    }

    #[test]
    fn median_ttft_is_p50_for_odd_and_even_samples() {
        // Odd count: [500, 600, 350000] -> median 600 while the mean is
        // dragged up to ~117033 by the outlier.
        let odd = vec![
            record_perf("2026-01-01", "anthropic", "claude", Some(500.0), None, None),
            record_perf("2026-01-01", "anthropic", "claude", Some(600.0), None, None),
            record_perf(
                "2026-01-01",
                "anthropic",
                "claude",
                Some(350_000.0),
                None,
                None,
            ),
        ];
        let report = aggregate_records(&odd, &AnalyticsFilter::default(), source(), vec![]);
        let day = &report.daily[0];
        assert!((day.median_ttft_ms.unwrap() - 600.0).abs() < 1e-9);
        assert!((day.avg_ttft_ms.unwrap() - 351_100.0 / 3.0).abs() < 1e-9);
        assert!((report.summary.median_ttft_ms.unwrap() - 600.0).abs() < 1e-9);

        // Even count: [200, 400, 600, 10000] -> median (400 + 600) / 2 = 500.
        let even = vec![
            record_perf("2026-01-02", "anthropic", "claude", Some(200.0), None, None),
            record_perf("2026-01-02", "anthropic", "claude", Some(400.0), None, None),
            record_perf("2026-01-02", "anthropic", "claude", Some(600.0), None, None),
            record_perf(
                "2026-01-02",
                "anthropic",
                "claude",
                Some(10_000.0),
                None,
                None,
            ),
        ];
        let report = aggregate_records(&even, &AnalyticsFilter::default(), source(), vec![]);
        let day = &report.daily[0];
        assert!((day.median_ttft_ms.unwrap() - 500.0).abs() < 1e-9);
        assert!((day.avg_ttft_ms.unwrap() - 2800.0).abs() < 1e-9);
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
        assert_eq!(day.median_ttft_ms, None);

        let model = &report.models[0];
        assert_eq!(model.tps_sample_count, 0);
        assert_eq!(model.ttft_sample_count, 0);
        assert_eq!(model.avg_tps, None);
        assert_eq!(model.avg_ttft_ms, None);
        assert_eq!(model.median_ttft_ms, None);

        assert_eq!(report.summary.tps_sample_count, 0);
        assert_eq!(report.summary.ttft_sample_count, 0);
        assert_eq!(report.summary.avg_tps, None);
        assert_eq!(report.summary.avg_ttft_ms, None);
        assert_eq!(report.summary.median_ttft_ms, None);
    }

    #[test]
    fn aggregate_perf_means_ignore_filtered_out_records() {
        let records = vec![
            record_perf(
                "2026-01-01",
                "anthropic",
                "claude",
                Some(100.0),
                Some(10),
                Some(1000),
            ),
            record_perf(
                "2026-01-02",
                "openai",
                "gpt",
                Some(900.0),
                Some(999),
                Some(1000),
            ),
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
