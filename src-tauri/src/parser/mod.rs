mod agy;
mod claude;
mod codex;
mod grok;
pub mod legacy_json;
mod logs;
pub mod sqlite;

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::models::{
    aggregate_records, AnalyticsFilter, AnalyticsReport, DataSourceInfo, DataSourceKind,
    MessageRecord,
};

/// Epoch value at/above which a timestamp is interpreted as milliseconds
/// rather than seconds. Any realistic seconds-based epoch is far below this.
const MS_THRESHOLD: i64 = 100_000_000_000;

/// A candidate data source in priority order.
#[derive(Debug, Clone)]
pub(crate) enum SourceCandidate {
    /// A concrete SQLite database file.
    DbFile(PathBuf, String),
    /// A data directory: try `<dir>/opencode.db`, then `<dir>/storage/message/`.
    DataDir(PathBuf, String),
}

/// Walk candidates in order and return the first one that exists on disk.
pub(crate) fn resolve_candidates(candidates: &[SourceCandidate]) -> DataSourceInfo {
    for candidate in candidates {
        match candidate {
            SourceCandidate::DbFile(path, from) => {
                if path.is_file() {
                    return DataSourceInfo {
                        kind: DataSourceKind::Sqlite,
                        path: Some(path.to_string_lossy().into_owned()),
                        resolved_from: from.clone(),
                    };
                }
            }
            SourceCandidate::DataDir(dir, from) => {
                let db = dir.join("opencode.db");
                if db.is_file() {
                    return DataSourceInfo {
                        kind: DataSourceKind::Sqlite,
                        path: Some(db.to_string_lossy().into_owned()),
                        resolved_from: from.clone(),
                    };
                }
                let legacy = dir.join("storage").join("message");
                if legacy.is_dir() {
                    return DataSourceInfo {
                        kind: DataSourceKind::LegacyJson,
                        path: Some(dir.to_string_lossy().into_owned()),
                        resolved_from: from.clone(),
                    };
                }
            }
        }
    }
    DataSourceInfo::none()
}
/// Build the ordered candidate list from all configured inputs.
///
/// Priority: custom path, `OPENCODE_DB`, `OPENCODE_DATA`, OS default
/// database files, then legacy JSON data directories derived from the
/// OS default paths.
pub(crate) fn build_candidates(
    custom_path: Option<&Path>,
    env_db: Option<&Path>,
    env_data: Option<&Path>,
    os_db_candidates: &[PathBuf],
) -> Vec<SourceCandidate> {
    let mut candidates = Vec::new();

    if let Some(custom) = custom_path {
        if custom.is_file() {
            candidates.push(SourceCandidate::DbFile(
                custom.to_path_buf(),
                "custom".to_string(),
            ));
        } else if custom.is_dir() {
            candidates.push(SourceCandidate::DataDir(
                custom.to_path_buf(),
                "custom".to_string(),
            ));
        }
    }

    if let Some(db) = env_db {
        candidates.push(SourceCandidate::DbFile(
            db.to_path_buf(),
            "env:OPENCODE_DB".to_string(),
        ));
    }
    if let Some(data) = env_data {
        candidates.push(SourceCandidate::DataDir(
            data.to_path_buf(),
            "env:OPENCODE_DATA".to_string(),
        ));
    }

    for db in os_db_candidates {
        candidates.push(SourceCandidate::DbFile(
            db.clone(),
            "os-default".to_string(),
        ));
    }

    // Legacy JSON fallback: the data directories backing the OS default
    // database paths, checked after every database candidate.
    let mut seen = std::collections::HashSet::new();
    for db in os_db_candidates {
        if let Some(data_dir) = db.parent() {
            if seen.insert(data_dir.to_path_buf()) {
                candidates.push(SourceCandidate::DataDir(
                    data_dir.to_path_buf(),
                    "os-default-legacy".to_string(),
                ));
            }
        }
    }

    candidates
}

/// OS default `opencode.db` locations, in priority order, for the
/// current platform.
pub fn os_default_db_candidates() -> Vec<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        let xdg = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local").join("share"));
        vec![xdg.join("opencode").join("opencode.db")]
    }
    #[cfg(target_os = "macos")]
    {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        vec![
            home.join(".local")
                .join("share")
                .join("opencode")
                .join("opencode.db"),
            home.join("Library")
                .join("Application Support")
                .join("opencode")
                .join("opencode.db"),
        ]
    }
    #[cfg(target_os = "windows")]
    {
        let mut paths = Vec::new();
        for var in ["APPDATA", "LOCALAPPDATA"] {
            if let Some(dir) = std::env::var_os(var) {
                paths.push(PathBuf::from(dir).join("opencode").join("opencode.db"));
            }
        }
        if let Some(profile) = std::env::var_os("USERPROFILE") {
            paths.push(
                PathBuf::from(profile)
                    .join(".local")
                    .join("share")
                    .join("opencode")
                    .join("opencode.db"),
            );
        }
        paths
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        Vec::new()
    }
}

/// Resolve the local OpenCode data source, honouring the priority order
/// from SPEC.md section 3.1.
pub fn resolve_data_source(custom_path: Option<&str>) -> DataSourceInfo {
    let custom = custom_path.map(PathBuf::from);
    let env_db = std::env::var_os("OPENCODE_DB").map(PathBuf::from);
    let env_data = std::env::var_os("OPENCODE_DATA").map(PathBuf::from);
    let os_db = os_default_db_candidates();
    let candidates = build_candidates(
        custom.as_deref(),
        env_db.as_deref(),
        env_data.as_deref(),
        &os_db,
    );
    resolve_candidates(&candidates)
}

fn json_str(value: &Value, key: &str) -> Option<String> {
    value.get(key)?.as_str().map(str::to_string)
}

fn json_u64(value: &Value, key: &str) -> Option<u64> {
    let v = value.get(key)?;
    if let Some(n) = v.as_u64() {
        return Some(n);
    }
    if let Some(n) = v.as_i64() {
        return u64::try_from(n).ok();
    }
    if let Some(s) = v.as_str() {
        return s.trim().parse().ok();
    }
    None
}

fn json_f64(value: &Value, key: &str) -> Option<f64> {
    let v = value.get(key)?;
    if let Some(n) = v.as_f64() {
        return Some(n);
    }
    if let Some(s) = v.as_str() {
        return s.trim().parse().ok();
    }
    None
}

/// Look up `a.b` style nested keys, e.g. `nested_str(value, &["model", "providerID"])`.
fn nested_str(value: &Value, keys: &[&str]) -> Option<String> {
    let mut current = value;
    for (i, key) in keys.iter().enumerate() {
        current = current.get(*key)?;
        if i + 1 == keys.len() {
            return current.as_str().map(str::to_string);
        }
    }
    None
}

/// Convert an epoch timestamp (seconds or milliseconds) to a local
/// `YYYY-MM-DD` date string.
pub(crate) fn timestamp_to_date(ts: i64) -> Option<String> {
    let dt = if ts >= MS_THRESHOLD {
        chrono::DateTime::from_timestamp_millis(ts)?
    } else {
        chrono::DateTime::from_timestamp(ts, 0)?
    };
    Some(
        dt.with_timezone(&chrono::Local)
            .format("%Y-%m-%d")
            .to_string(),
    )
}

/// Find the first usable timestamp in a message payload and convert it
/// to a local `YYYY-MM-DD` date.
fn extract_date(value: &Value) -> Option<String> {
    let candidates: &[&[&str]] = &[
        &["time", "created"],
        &["time", "completed"],
        &["createdAt"],
        &["created_at"],
        &["created"],
        &["timestamp"],
        &["time"],
    ];
    for keys in candidates {
        let mut current = value;
        let mut found = false;
        for key in *keys {
            if let Some(next) = current.get(*key) {
                current = next;
                found = true;
            } else {
                found = false;
                break;
            }
        }
        if !found {
            continue;
        }
        let ts = if let Some(n) = current.as_i64() {
            n
        } else if let Some(n) = current.as_u64() {
            n as i64
        } else if let Some(s) = current.as_str() {
            s.trim().parse().ok()?
        } else {
            continue;
        };
        if ts > 0 {
            if let Some(date) = timestamp_to_date(ts) {
                return Some(date);
            }
        }
    }
    None
}

/// Whether a payload identifies an assistant message. The `assistant_hint`
/// comes from the SQLite `type` column and only applies when the JSON
/// payload omits `role` entirely (OpenCode v2 `session_message` rows).
pub(crate) fn is_assistant_payload(value: &Value, assistant_hint: bool) -> bool {
    match value.get("role").and_then(Value::as_str) {
        Some(role) => role.eq_ignore_ascii_case("assistant"),
        None => assistant_hint,
    }
}

/// Read `time.<field>` as an epoch value normalized to milliseconds.
/// Values below [`MS_THRESHOLD`] are treated as seconds.
fn time_field_ms(value: &Value, field: &str) -> Option<i64> {
    let v = value.get("time")?.get(field)?;
    let ts = v
        .as_i64()
        .or_else(|| v.as_u64().and_then(|n| i64::try_from(n).ok()))
        .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))?;
    if ts <= 0 {
        return None;
    }
    Some(if ts >= MS_THRESHOLD { ts } else { ts * 1000 })
}

/// Time to first token in ms: `firstToken - created` when both exist and
/// `firstToken >= created`; `None` otherwise (older messages lack these
/// fields entirely).
fn extract_ttft_ms(value: &Value) -> Option<f64> {
    let created = time_field_ms(value, "created")?;
    let first_token = time_field_ms(value, "firstToken")?;
    (first_token >= created).then(|| (first_token - created) as f64)
}

/// Streaming generation window (`streamed - firstToken`) in ms together
/// with the generated token count, when the window is valid and tokens
/// were generated. `None` when the window or generated tokens are
/// unavailable.
fn extract_tps_window(value: &Value, gen_tokens: u64) -> Option<(u64, u64)> {
    let first_token = time_field_ms(value, "firstToken")?;
    let streamed = time_field_ms(value, "streamed")?;
    (streamed > first_token && gen_tokens > 0)
        .then(|| (gen_tokens, (streamed - first_token) as u64))
}

/// Parse one OpenCode assistant message payload (the JSON stored in the
/// SQLite `message.data` / `session_message.data` column or a legacy JSON
/// file) into a [`MessageRecord`]. Returns `None` for non-assistant
/// messages or payloads without a usable timestamp.
pub(crate) fn parse_message_value(value: &Value) -> Option<MessageRecord> {
    parse_message_value_with_fallback(value, None, false)
}

/// Same as [`parse_message_value`], but falls back to `fallback_ts`
/// (e.g. the SQLite `time_created` column) when the payload itself has
/// no usable timestamp, and accepts `assistant_hint` (the SQLite `type`
/// column) when the payload omits `role`.
pub(crate) fn parse_message_value_with_fallback(
    value: &Value,
    fallback_ts: Option<i64>,
    assistant_hint: bool,
) -> Option<MessageRecord> {
    if !is_assistant_payload(value, assistant_hint) {
        return None;
    }

    let provider_id = json_str(value, "providerID")
        .or_else(|| json_str(value, "provider_id"))
        .or_else(|| nested_str(value, &["model", "providerID"]))
        .or_else(|| nested_str(value, &["model", "provider_id"]))
        .filter(|p| !p.is_empty())
        .unwrap_or_else(|| "unknown-opencode".to_owned());
    let model_id = json_str(value, "modelID")
        .or_else(|| json_str(value, "model_id"))
        .or_else(|| nested_str(value, &["model", "modelID"]))
        .or_else(|| nested_str(value, &["model", "model_id"]))
        .or_else(|| nested_str(value, &["model", "id"]))
        .unwrap_or_default();

    let date = extract_date(value).or_else(|| fallback_ts.and_then(timestamp_to_date))?;

    let tokens = value.get("tokens");
    let input = tokens.and_then(|t| json_u64(t, "input")).unwrap_or(0);
    let output = tokens.and_then(|t| json_u64(t, "output")).unwrap_or(0);
    let reasoning = tokens.and_then(|t| json_u64(t, "reasoning")).unwrap_or(0);
    let cache = tokens.and_then(|t| t.get("cache"));
    let cache_read = cache.and_then(|c| json_u64(c, "read")).unwrap_or(0);
    let cache_write = cache.and_then(|c| json_u64(c, "write")).unwrap_or(0);
    let cost = json_f64(value, "cost").unwrap_or(0.0);
    let ttft_ms = extract_ttft_ms(value);
    let gen_tokens = output + reasoning;
    let tps_window = extract_tps_window(value, gen_tokens);
    let tps = tps_window.map(|(tokens, duration_ms)| tokens as f64 * 1000.0 / duration_ms as f64);
    let (tps_gen_tokens, tps_duration_ms) = match tps_window {
        Some((tokens, duration_ms)) => (Some(tokens), Some(duration_ms)),
        None => (None, None),
    };

    Some(MessageRecord {
        agent_id: crate::models::AgentId::Opencode,
        request_known: true,
        calls: 1,
        unclassified: 0,
        cache_known: tokens.and_then(|t| json_u64(t, "input")).is_some()
            && cache.and_then(|c| json_u64(c, "read")).is_some(),
        cost_known: json_f64(value, "cost").is_some(),
        date,
        provider_id,
        model_id,
        input,
        cache_read,
        cache_write,
        output,
        reasoning,
        cost,
        ttft_ms,
        tps,
        tps_gen_tokens,
        tps_duration_ms,
    })
}

pub struct LocalUsage {
    source: DataSourceInfo,
    records: Vec<MessageRecord>,
    sources: Vec<crate::models::AgentSource>,
    raw: Vec<crate::models::RawUsage>,
}

fn read_opencode(source: &DataSourceInfo) -> logs::Scan {
    let Some(path) = source.path.as_deref().map(Path::new) else {
        return logs::Scan::default();
    };
    let parsed = match source.kind {
        DataSourceKind::Sqlite => sqlite::parse_sqlite_db(path),
        DataSourceKind::LegacyJson => legacy_json::parse_legacy_dir(path),
        DataSourceKind::None => return logs::Scan::default(),
    };
    let (records, errors) = parsed.unwrap_or_else(|_| (Vec::new(), 1));
    logs::Scan {
        found: true,
        records,
        errors,
        ..Default::default()
    }
}

pub fn read_sources(settings: &crate::settings::AppSettings) -> LocalUsage {
    use crate::models::{AgentId, AgentSource, SourceStatus};
    let home =
        std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    let expand_home = |value: &String| {
        let path = Path::new(value);
        match (home.as_ref(), path.strip_prefix("~")) {
            (Some(home), Ok(rest)) => home.join(rest),
            _ => path.to_owned(),
        }
    };
    let custom = settings
        .agent_paths
        .get(&AgentId::Opencode)
        .or(settings.custom_path.as_ref())
        .map(expand_home);
    let source = resolve_data_source(custom.as_deref().and_then(Path::to_str));
    let read_logs =
        |id: AgentId, env: Option<&str>, default: &str, read: fn(&Path) -> logs::Scan| {
            settings
                .agent_paths
                .get(&id)
                .map(expand_home)
                .or_else(|| env.and_then(std::env::var_os).map(PathBuf::from))
                .or_else(|| home.as_ref().map(|home| home.join(default)))
                .map(|path| read(&path))
                .unwrap_or_default()
        };
    let mut records = Vec::new();
    let mut sources = Vec::new();
    let mut raw_usage = Vec::new();
    for (agent_id, scan) in [
        (AgentId::Opencode, read_opencode(&source)),
        (
            AgentId::Codex,
            read_logs(AgentId::Codex, Some("CODEX_HOME"), ".codex", codex::read),
        ),
        (
            AgentId::Claude,
            read_logs(
                AgentId::Claude,
                Some("CLAUDE_CONFIG_DIR"),
                ".claude",
                claude::read,
            ),
        ),
        (
            AgentId::Agy,
            read_logs(
                AgentId::Agy,
                None,
                ".gemini/antigravity-cli/brain",
                agy::read,
            ),
        ),
        (
            AgentId::Grok,
            read_logs(AgentId::Grok, Some("GROK_HOME"), ".grok", grok::read),
        ),
    ] {
        let status = if scan.errors > 0 {
            SourceStatus::Partial
        } else if !scan.found {
            SourceStatus::Missing
        } else if !scan.records.is_empty() {
            SourceStatus::Ready
        } else if !scan.raw.is_empty() {
            SourceStatus::Raw
        } else {
            SourceStatus::Empty
        };
        sources.push(AgentSource {
            agent_id,
            status,
            errors: scan.errors,
            excluded: scan.excluded,
        });
        records.extend(scan.records);
        raw_usage.extend(scan.raw);
    }
    LocalUsage {
        source,
        records,
        sources,
        raw: raw_usage,
    }
}

impl LocalUsage {
    pub fn report(&self, filter: &AnalyticsFilter) -> AnalyticsReport {
        let mut report = aggregate_records(&self.records, filter, self.source.clone(), vec![]);
        report.sources = self.sources.clone();
        if filter
            .agent_id
            .is_none_or(|id| id == crate::models::AgentId::Agy)
        {
            for row in &self.raw {
                let key = format!("unknown-agy/{}", row.model_id);
                if filter.start_date.as_ref().is_none_or(|d| d <= &row.date)
                    && filter.end_date.as_ref().is_none_or(|d| d >= &row.date)
                    && filter.model_key.as_ref().is_none_or(|k| k == &key)
                {
                    report.raw_usage.push(row.clone());
                }
                report.available_models.push(key);
            }
            report.available_models.sort();
            report.available_models.dedup();
        }
        report
    }
}
#[cfg(test)]
fn load_analytics(
    settings: &crate::settings::AppSettings,
    filter: &AnalyticsFilter,
) -> AnalyticsReport {
    read_sources(settings).report(filter)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::Mutex;

    /// Serializes tests that mutate process-global environment variables.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    fn test_settings(root: &Path, oc: Option<&Path>) -> crate::settings::AppSettings {
        use crate::models::AgentId;
        crate::settings::AppSettings {
            custom_path: oc.map(|p| p.to_string_lossy().into_owned()),
            agent_paths: [AgentId::Codex, AgentId::Claude, AgentId::Agy, AgentId::Grok]
                .into_iter()
                .map(|id| (id, root.join("absent").to_string_lossy().into_owned()))
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn agents_share_a_filter_and_include_normalized_agy_totals() {
        use crate::models::{AgentId, SourceStatus};
        use serde_json::json;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let db = root.join("bad.db");
        fs::write(&db, b"invalid SQLite").unwrap();
        let mut settings = test_settings(root, Some(&db));
        for id in [AgentId::Codex, AgentId::Claude, AgentId::Agy, AgentId::Grok] {
            settings
                .agent_paths
                .insert(id, root.to_string_lossy().into_owned());
        }
        let ts = "2026-06-01T12:00:00Z";
        let write = |name: &str, rows: Vec<Value>| {
            let path = root.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(
                path,
                rows.iter().map(|r| format!("{r}\n")).collect::<String>(),
            )
            .unwrap();
        };
        let session = "11111111-1111-4111-8111-111111111111";
        let usage = json!({"input_tokens":120,"cached_input_tokens":20,"output_tokens":30,"reasoning_output_tokens":10,"total_tokens":150});
        let event = json!({"timestamp":ts,"type":"event_msg","payload":{"type":"token_count","info":{"last_token_usage":usage,"total_token_usage":usage}}});
        write("sessions/2026/06/01/rollout-2026-06-01T12-00-00-11111111-1111-4111-8111-111111111111.jsonl",vec![
            json!({"timestamp":ts,"type":"session_meta","payload":{"id":session,"model_provider":"openai"}}),
            json!({"timestamp":ts,"type":"turn_context","payload":{"model":"shared"}}),event.clone(),event
        ]);
        let response = json!({"type":"assistant","timestamp":ts,"sessionId":session,"requestId":"req","message":{"id":"msg","model":"shared","usage":{"input_tokens":40,"cache_read_input_tokens":60,"cache_creation_input_tokens":10,"output_tokens":15}}});
        write(
            &format!("projects/project/{session}.jsonl"),
            vec![response.clone(), response],
        );
        write(
            "conv/.system_generated/logs/transcript_full.jsonl",
            vec![
                json!({"step_index":1,"type":"PLANNER_RESPONSE","created_at":ts,"model":"shared","input_tokens":15,"cache_read_tokens":30,"output_tokens":2}),
            ],
        );
        write(
            "sessions/%2Ftmp%2Fproj/grok-sess/usage.json",
            vec![json!({
                "sessionId": "grok-sess",
                "updatedAt": ts,
                "turns": [{
                    "turnNumber": 1,
                    "endedAt": ts,
                    "modelUsage": {
                        "shared": {
                            "inputTokens": 50,
                            "outputTokens": 10,
                            "cachedReadTokens": 20,
                            "cacheCreationTokens": 0,
                            "reasoningTokens": 4,
                            "totalTokens": 60,
                            "modelCalls": 2,
                            "costUsdTicks": 10000000000_u64
                        }
                    }
                }]
            })],
        );
        let usage = read_sources(&settings);
        let report = usage.report(&Default::default());
        assert_eq!(report.summary.total_tokens, 382);
        assert_eq!(report.summary.total_requests, 5);
        assert_eq!(report.summary.cache_read, 130);
        assert!(report.raw_usage.is_empty());
        assert_eq!(report.sources[0].status, SourceStatus::Partial);
        assert_eq!(report.sources[3].status, SourceStatus::Ready);
        assert_eq!(report.sources[4].status, SourceStatus::Ready);
        for (id, tokens) in [
            (AgentId::Codex, 150),
            (AgentId::Claude, 125),
            (AgentId::Agy, 47),
            (AgentId::Grok, 60),
        ] {
            let scoped = usage.report(&AnalyticsFilter {
                agent_id: Some(id),
                ..Default::default()
            });
            assert_eq!(scoped.summary.total_tokens, tokens);
            assert_eq!(scoped.available_models.len(), 1);
            assert!(scoped.raw_usage.is_empty());
        }
    }

    fn write_db(path: &Path) {
        fs::write(path, b"SQLite format 3\0").unwrap();
    }

    fn write_legacy_dir(data_dir: &Path) {
        fs::create_dir_all(data_dir.join("storage").join("message")).unwrap();
    }

    #[test]
    fn resolve_db_file_candidate() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("opencode.db");
        write_db(&db);
        let info = resolve_candidates(&[SourceCandidate::DbFile(db.clone(), "custom".to_string())]);
        assert_eq!(info.kind, DataSourceKind::Sqlite);
        assert_eq!(info.path.as_deref(), Some(db.to_str().unwrap()));
        assert_eq!(info.resolved_from, "custom");
    }

    #[test]
    fn resolve_data_dir_prefers_db_then_legacy() {
        let dir = tempfile::tempdir().unwrap();
        // Only legacy storage present -> LegacyJson.
        write_legacy_dir(dir.path());
        let info = resolve_candidates(&[SourceCandidate::DataDir(
            dir.path().to_path_buf(),
            "custom".to_string(),
        )]);
        assert_eq!(info.kind, DataSourceKind::LegacyJson);
        assert_eq!(info.path.as_deref(), Some(dir.path().to_str().unwrap()));

        // Add opencode.db -> SQLite wins over legacy inside the same dir.
        write_db(&dir.path().join("opencode.db"));
        let info = resolve_candidates(&[SourceCandidate::DataDir(
            dir.path().to_path_buf(),
            "custom".to_string(),
        )]);
        assert_eq!(info.kind, DataSourceKind::Sqlite);
        assert!(info.path.unwrap().ends_with("opencode.db"));
    }

    #[test]
    fn resolve_skips_missing_candidates_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let missing_db = dir.path().join("nope.db");
        let good_db = dir.path().join("good.db");
        write_db(&good_db);
        let info = resolve_candidates(&[
            SourceCandidate::DbFile(missing_db, "first".to_string()),
            SourceCandidate::DbFile(good_db.clone(), "second".to_string()),
        ]);
        assert_eq!(info.kind, DataSourceKind::Sqlite);
        assert_eq!(info.path.as_deref(), Some(good_db.to_str().unwrap()));
        assert_eq!(info.resolved_from, "second");
    }

    #[test]
    fn resolve_returns_none_when_nothing_exists() {
        let dir = tempfile::tempdir().unwrap();
        let info = resolve_candidates(&[SourceCandidate::DbFile(
            dir.path().join("nope.db"),
            "custom".to_string(),
        )]);
        assert_eq!(info.kind, DataSourceKind::None);
        assert_eq!(info.path, None);
    }

    #[test]
    fn build_candidates_priority_order() {
        let dir = tempfile::tempdir().unwrap();
        let custom = dir.path().join("custom.db");
        write_db(&custom);
        let env_db = dir.path().join("env.db");
        write_db(&env_db);
        let env_data = dir.path().join("env-data");
        fs::create_dir_all(&env_data).unwrap();
        let os_db = dir.path().join("os").join("opencode.db");

        let candidates = build_candidates(
            Some(&custom),
            Some(&env_db),
            Some(&env_data),
            std::slice::from_ref(&os_db),
        );

        let labels: Vec<String> = candidates
            .iter()
            .map(|c| match c {
                SourceCandidate::DbFile(_, from) | SourceCandidate::DataDir(_, from) => {
                    from.clone()
                }
            })
            .collect();
        assert_eq!(
            labels,
            [
                "custom",
                "env:OPENCODE_DB",
                "env:OPENCODE_DATA",
                "os-default",
                // Legacy fallback dir derived from the OS default db path.
                "os-default-legacy",
            ]
        );
    }

    #[test]
    fn build_candidates_skips_missing_custom_path() {
        let candidates = build_candidates(
            Some(Path::new("/nonexistent/tokentray-test/custom.db")),
            None,
            None,
            &[],
        );
        assert!(candidates.is_empty());
    }

    #[test]
    fn build_candidates_custom_dir_is_data_dir() {
        let dir = tempfile::tempdir().unwrap();
        let candidates = build_candidates(Some(dir.path()), None, None, &[]);
        assert!(matches!(
            candidates.first(),
            Some(SourceCandidate::DataDir(_, _))
        ));
    }

    #[test]
    fn resolve_priority_custom_beats_env_beats_os() {
        let dir = tempfile::tempdir().unwrap();
        let custom_db = dir.path().join("custom.db");
        write_db(&custom_db);
        let env_db = dir.path().join("env.db");
        write_db(&env_db);
        let os_dir = dir.path().join("os");
        std::fs::create_dir_all(&os_dir).unwrap();
        let os_db = os_dir.join("opencode.db");
        write_db(&os_db);

        let candidates = build_candidates(
            Some(&custom_db),
            Some(&env_db),
            None,
            std::slice::from_ref(&os_db),
        );
        let info = resolve_candidates(&candidates);
        assert_eq!(info.path.as_deref(), Some(custom_db.to_str().unwrap()));
        assert_eq!(info.resolved_from, "custom");
    }

    #[test]
    fn timestamp_ms_and_seconds_map_to_same_date() {
        // 1775126346305 ms == 1775126346.305 s: same local date.
        let ms = timestamp_to_date(1_775_126_346_305).unwrap();
        let sec = timestamp_to_date(1_775_126_346).unwrap();
        assert_eq!(ms, sec);
        // And the interpretation is not swapped: seconds below the
        // threshold must not be treated as milliseconds.
        let expected_sec = chrono::DateTime::from_timestamp(1_775_126_346, 0)
            .unwrap()
            .with_timezone(&chrono::Local)
            .format("%Y-%m-%d")
            .to_string();
        assert_eq!(sec, expected_sec);
        let expected_ms = chrono::DateTime::from_timestamp_millis(1_775_126_346_305)
            .unwrap()
            .with_timezone(&chrono::Local)
            .format("%Y-%m-%d")
            .to_string();
        assert_eq!(ms, expected_ms);
    }

    fn assistant_payload() -> Value {
        serde_json::json!({
            "role": "assistant",
            "time": { "created": 1_775_126_346_305i64, "completed": 1_775_126_346_900i64 },
            "providerID": "anthropic",
            "modelID": "claude-sonnet-4",
            "cost": 0.0123,
            "tokens": {
                "input": 100,
                "output": 50,
                "reasoning": 10,
                "cache": { "read": 800, "write": 20 }
            }
        })
    }

    #[test]
    fn parse_message_value_assistant() {
        let record = parse_message_value(&assistant_payload()).unwrap();
        assert_eq!(record.provider_id, "anthropic");
        assert_eq!(record.model_id, "claude-sonnet-4");
        assert_eq!(record.input, 100);
        assert_eq!(record.output, 50);
        assert_eq!(record.reasoning, 10);
        assert_eq!(record.cache_read, 800);
        assert_eq!(record.cache_write, 20);
        assert!((record.cost - 0.0123).abs() < 1e-9);
        assert_eq!(record.date, timestamp_to_date(1_775_126_346_305).unwrap());
    }

    #[test]
    fn parse_message_value_rejects_non_assistant() {
        let mut payload = assistant_payload();
        payload["role"] = serde_json::json!("user");
        assert!(parse_message_value(&payload).is_none());
    }

    #[test]
    fn parse_message_value_requires_timestamp() {
        let mut payload = assistant_payload();
        payload.as_object_mut().unwrap().remove("time");
        assert!(parse_message_value(&payload).is_none());
    }

    #[test]
    fn parse_message_value_field_variants() {
        let date = timestamp_to_date(1_775_126_346).unwrap();
        // snake_case + nested model object + seconds timestamp.
        let payload = serde_json::json!({
            "role": "assistant",
            "createdAt": 1_775_126_346i64,
            "provider_id": "openai",
            "model": { "modelID": "gpt-5" },
            "tokens": { "input": 5, "output": 6 }
        });
        let record = parse_message_value(&payload).unwrap();
        assert_eq!(record.provider_id, "openai");
        assert_eq!(record.model_id, "gpt-5");
        assert_eq!(record.date, date);
        assert_eq!(record.input, 5);
        assert_eq!(record.cache_read, 0);

        // model.providerID nested variant.
        let payload = serde_json::json!({
            "role": "assistant",
            "time": { "created": 1_775_126_346i64 },
            "model": { "providerID": "google", "modelID": "gemini-2" }
        });
        let record = parse_message_value(&payload).unwrap();
        assert_eq!(record.provider_id, "google");
        assert_eq!(record.model_id, "gemini-2");
    }

    #[test]
    fn parse_message_value_missing_tokens_defaults_to_zero() {
        let payload = serde_json::json!({
            "role": "assistant",
            "time": { "created": 1_775_126_346i64 },
            "providerID": "ollama",
            "modelID": "local"
        });
        let record = parse_message_value(&payload).unwrap();
        assert_eq!(record.input, 0);
        assert_eq!(record.output, 0);
        assert_eq!(record.cost, 0.0);
    }

    #[test]
    fn load_analytics_custom_sqlite_path() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("custom.db");
        crate::parser::sqlite::create_mock_db_for_test(&db_path);

        let report = crate::parser::load_analytics(
            &test_settings(dir.path(), Some(&db_path)),
            &AnalyticsFilter::default(),
        );
        assert_eq!(report.source.kind, DataSourceKind::Sqlite);
        assert_eq!(report.source.resolved_from, "custom");
        assert_eq!(report.summary.total_tokens, 259);
        assert_eq!(report.daily[0].request_count, 2);
        assert_eq!(report.models[0].total_tokens, 240);
        assert_eq!(report.agents[0].total_tokens, 259);
    }

    #[test]
    fn load_analytics_custom_legacy_dir() {
        let dir = tempfile::tempdir().unwrap();
        let data_dir = dir.path().join("data");
        crate::parser::legacy_json::write_mock_legacy_dir_for_test(&data_dir);

        let report = crate::parser::load_analytics(
            &test_settings(dir.path(), Some(&data_dir)),
            &AnalyticsFilter::default(),
        );
        assert_eq!(report.source.kind, DataSourceKind::LegacyJson);
        assert_eq!(report.summary.total_tokens, 273);
        assert_eq!(report.daily[0].request_count, 2);
        assert_eq!(report.models[0].total_tokens, 213);
        assert_eq!(report.agents[0].total_tokens, 273);
    }

    #[test]
    fn load_analytics_no_source_returns_empty_report() {
        let _lock = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let saved_home = std::env::var_os("HOME");
        let saved_db = std::env::var_os("OPENCODE_DB");
        let saved_data = std::env::var_os("OPENCODE_DATA");
        std::env::set_var("HOME", dir.path());
        std::env::remove_var("OPENCODE_DB");
        std::env::remove_var("OPENCODE_DATA");

        let report = crate::parser::load_analytics(
            &test_settings(dir.path(), None),
            &AnalyticsFilter::default(),
        );

        match saved_home {
            Some(v) => std::env::set_var("HOME", v),
            None => std::env::remove_var("HOME"),
        }
        match saved_db {
            Some(v) => std::env::set_var("OPENCODE_DB", v),
            None => std::env::remove_var("OPENCODE_DB"),
        }
        match saved_data {
            Some(v) => std::env::set_var("OPENCODE_DATA", v),
            None => std::env::remove_var("OPENCODE_DATA"),
        }

        assert_eq!(report.source.kind, DataSourceKind::None);
        assert_eq!(report.summary.total_tokens, 0);
        assert!(report.daily.is_empty());
        assert!(report.models.is_empty());
        assert!(report
            .sources
            .iter()
            .all(|s| s.status == crate::models::SourceStatus::Missing));
    }

    fn perf_payload(time: serde_json::Value, output: u64, reasoning: u64) -> Value {
        serde_json::json!({
            "role": "assistant",
            "time": time,
            "providerID": "anthropic",
            "modelID": "claude",
            "tokens": { "output": output, "reasoning": reasoning }
        })
    }

    #[test]
    fn ttft_and_tps_normal_case() {
        // created=1000s, firstToken=+1500ms, streamed=+2000ms later.
        let payload = perf_payload(
            serde_json::json!({
                "created": 1_775_126_346_000i64,
                "firstToken": 1_775_126_347_500i64,
                "streamed": 1_775_126_349_500i64,
                "completed": 1_775_126_350_000i64
            }),
            100,
            50,
        );
        let record = parse_message_value(&payload).unwrap();
        assert!((record.ttft_ms.unwrap() - 1500.0).abs() < 1e-9);
        // 150 generated tokens over 2000 ms -> 75 tokens/s.
        assert!((record.tps.unwrap() - 75.0).abs() < 1e-9);
        assert_eq!(record.tps_gen_tokens, Some(150));
        assert_eq!(record.tps_duration_ms, Some(2000));
    }

    #[test]
    fn ttft_and_tps_include_reasoning_tokens() {
        // Only reasoning tokens: gen = 0 output + 200 reasoning over 4000 ms.
        let payload = perf_payload(
            serde_json::json!({
                "created": 1_775_126_346_000i64,
                "firstToken": 1_775_126_347_000i64,
                "streamed": 1_775_126_351_000i64
            }),
            0,
            200,
        );
        let record = parse_message_value(&payload).unwrap();
        assert!((record.ttft_ms.unwrap() - 1000.0).abs() < 1e-9);
        assert!((record.tps.unwrap() - 50.0).abs() < 1e-9);
        assert_eq!(record.tps_gen_tokens, Some(200));
        assert_eq!(record.tps_duration_ms, Some(4000));
    }

    #[test]
    fn ttft_and_tps_missing_fields_yield_none() {
        // Older messages lack firstToken/streamed entirely.
        let payload = perf_payload(
            serde_json::json!({ "created": 1_775_126_346_000i64, "completed": 1_775_126_350_000i64 }),
            100,
            0,
        );
        let record = parse_message_value(&payload).unwrap();
        assert_eq!(record.ttft_ms, None);
        assert_eq!(record.tps, None);
        assert_eq!(record.tps_gen_tokens, None);
        assert_eq!(record.tps_duration_ms, None);

        // No time object at all.
        let payload = serde_json::json!({
            "role": "assistant",
            "time": { "created": 1_775_126_346_000i64 },
            "tokens": { "output": 10 }
        });
        let record = parse_message_value(&payload).unwrap();
        assert_eq!(record.ttft_ms, None);
        assert_eq!(record.tps, None);
        assert_eq!(record.tps_gen_tokens, None);
        assert_eq!(record.tps_duration_ms, None);
    }

    #[test]
    fn ttft_and_tps_edge_cases() {
        // streamed <= firstToken -> tps None, ttft still valid.
        let payload = perf_payload(
            serde_json::json!({
                "created": 1_775_126_346_000i64,
                "firstToken": 1_775_126_347_000i64,
                "streamed": 1_775_126_347_000i64
            }),
            100,
            0,
        );
        let record = parse_message_value(&payload).unwrap();
        assert!((record.ttft_ms.unwrap() - 1000.0).abs() < 1e-9);
        assert_eq!(record.tps, None);
        assert_eq!(record.tps_gen_tokens, None);
        assert_eq!(record.tps_duration_ms, None);

        // Zero output + reasoning -> tps None even with a valid window.
        let payload = perf_payload(
            serde_json::json!({
                "created": 1_775_126_346_000i64,
                "firstToken": 1_775_126_347_000i64,
                "streamed": 1_775_126_349_000i64
            }),
            0,
            0,
        );
        let record = parse_message_value(&payload).unwrap();
        assert_eq!(record.tps, None);
        assert_eq!(record.tps_gen_tokens, None);
        assert_eq!(record.tps_duration_ms, None);

        // firstToken < created -> ttft None; tps unaffected.
        let payload = perf_payload(
            serde_json::json!({
                "created": 1_775_126_348_000i64,
                "firstToken": 1_775_126_346_000i64,
                "streamed": 1_775_126_350_000i64
            }),
            100,
            0,
        );
        let record = parse_message_value(&payload).unwrap();
        assert_eq!(record.ttft_ms, None);
        // Window firstToken..streamed = 4000 ms, 100 tokens -> 25 tps.
        assert!((record.tps.unwrap() - 25.0).abs() < 1e-9);
        assert_eq!(record.tps_gen_tokens, Some(100));
        assert_eq!(record.tps_duration_ms, Some(4000));

        // firstToken == created -> ttft Some(0.0).
        let payload = perf_payload(
            serde_json::json!({
                "created": 1_775_126_346_000i64,
                "firstToken": 1_775_126_346_000i64
            }),
            0,
            0,
        );
        let record = parse_message_value(&payload).unwrap();
        assert_eq!(record.ttft_ms, Some(0.0));
    }

    #[test]
    fn ttft_and_tps_normalize_seconds_to_ms() {
        // Seconds-based timestamps (below the ms threshold).
        let payload = perf_payload(
            serde_json::json!({
                "created": 1_775_126_346i64,
                "firstToken": 1_775_126_347i64,
                "streamed": 1_775_126_349i64
            }),
            100,
            0,
        );
        let record = parse_message_value(&payload).unwrap();
        assert!((record.ttft_ms.unwrap() - 1000.0).abs() < 1e-9);
        assert!((record.tps.unwrap() - 50.0).abs() < 1e-9);
        assert_eq!(record.tps_gen_tokens, Some(100));
        assert_eq!(record.tps_duration_ms, Some(2000));
    }

    #[test]
    fn parse_without_role_needs_hint_and_supports_model_id() {
        let payload = serde_json::json!({
            "time": { "created": 1_775_126_346_000i64 },
            "model": { "id": "claude-sonnet-4", "providerID": "anthropic" },
            "tokens": { "input": 5 }
        });
        // No role and no hint: not an assistant message.
        assert!(parse_message_value(&payload).is_none());
        // With the SQLite type-column hint: parsed, using model.id.
        let record = parse_message_value_with_fallback(&payload, None, true).unwrap();
        assert_eq!(record.provider_id, "anthropic");
        assert_eq!(record.model_id, "claude-sonnet-4");
    }

    #[test]
    fn parse_explicit_non_assistant_role_overrides_hint() {
        let payload = serde_json::json!({
            "role": "user",
            "time": { "created": 1_775_126_346_000i64 },
            "tokens": { "input": 5 }
        });
        // An explicit role wins over the type-column hint.
        assert!(parse_message_value_with_fallback(&payload, None, true).is_none());
    }

    #[test]
    fn is_assistant_payload_rules() {
        let with_role_assistant = serde_json::json!({ "role": "assistant" });
        let with_role_user = serde_json::json!({ "role": "user" });
        let without_role = serde_json::json!({});
        assert!(is_assistant_payload(&with_role_assistant, false));
        assert!(is_assistant_payload(&with_role_assistant, true));
        assert!(!is_assistant_payload(&with_role_user, true));
        assert!(!is_assistant_payload(&without_role, false));
        assert!(is_assistant_payload(&without_role, true));
    }
}
