use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::models::{AgentId, MessageRecord};

use super::logs::{files, local_date, Scan};

/// xAI reports cost in `costUsdTicks`, where 1 USD = 10^10 ticks.
const USD_TICKS_PER_DOLLAR: f64 = 10_000_000_000.0;

fn parse_usage_record(u: &Value, date: String, model_id: &str) -> Option<MessageRecord> {
    let input = super::json_u64(u, "inputTokens");
    let output = super::json_u64(u, "outputTokens");
    let cached = super::json_u64(u, "cachedReadTokens");
    let cache_write = super::json_u64(u, "cacheCreationTokens");
    let reasoning = super::json_u64(u, "reasoningTokens");
    let total = super::json_u64(u, "totalTokens")
        .or_else(|| input.zip(output).and_then(|(i, o)| i.checked_add(o)))?;

    let calls = super::json_u64(u, "modelCalls").unwrap_or(0);
    let cost_ticks = super::json_u64(u, "costUsdTicks");

    let mut row = MessageRecord {
        agent_id: AgentId::Grok,
        provider_id: "xai".into(),
        model_id: if model_id.is_empty() {
            "unknown".into()
        } else {
            model_id.to_owned()
        },
        date,
        request_known: calls > 0,
        calls: calls.max(1),
        cost_known: cost_ticks.is_some(),
        cost: cost_ticks.map_or(0.0, |t| t as f64 / USD_TICKS_PER_DOLLAR),
        unclassified: total,
        ..Default::default()
    };

    let (Some(i), Some(o)) = (input, output) else {
        return Some(row);
    };
    let cr = cached.unwrap_or(0);
    let cw = cache_write.unwrap_or(0);
    let r = reasoning.unwrap_or(0);
    let Some(base) = i.checked_add(o) else {
        return Some(row);
    };
    let cw_separate = cw > 0 && base.checked_add(cw) == Some(total);
    if base != total && !cw_separate {
        return Some(row);
    }
    let Some(uncached_input) = i
        .checked_sub(cr)
        .and_then(|n| n.checked_sub(if cw_separate { 0 } else { cw }))
    else {
        return Some(row);
    };
    let Some(plain_output) = o.checked_sub(r) else {
        return Some(row);
    };

    row.input = if cached.is_some() { uncached_input } else { 0 };
    row.cache_read = cr;
    row.cache_write = cw;
    row.output = plain_output;
    row.reasoning = r;
    row.cache_known = cached.is_some();
    row.unclassified = if cached.is_some() { 0 } else { uncached_input };
    Some(row)
}

fn collect_usage_scope(scope: &Value, date: &str, scan: &mut Scan) {
    if let Some(model_map) = scope.get("modelUsage").and_then(Value::as_object) {
        if !model_map.is_empty() {
            for (model_id, usage) in model_map {
                match parse_usage_record(usage, date.to_owned(), model_id) {
                    Some(rec)
                        if rec.input
                            + rec.cache_read
                            + rec.cache_write
                            + rec.output
                            + rec.reasoning
                            + rec.unclassified
                            > 0 =>
                    {
                        scan.records.push(rec);
                    }
                    Some(_) => {}
                    None => scan.excluded += 1,
                }
            }
            return;
        }
    }
    let model_id = scope
        .get("primaryModelId")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    match parse_usage_record(scope, date.to_owned(), model_id) {
        Some(rec)
            if rec.input
                + rec.cache_read
                + rec.cache_write
                + rec.output
                + rec.reasoning
                + rec.unclassified
                > 0 =>
        {
            scan.records.push(rec);
        }
        Some(_) => {}
        None => scan.excluded += 1,
    }
}

/// Read Grok CLI session usage files (`usage.json`) under `~/.grok` (or
/// directly under a `sessions` directory).
pub(super) fn read(root: &Path) -> Scan {
    let mut scan = Scan::default();
    let nested_sessions = root.join("sessions");
    let base = if nested_sessions.is_dir() {
        nested_sessions.as_path()
    } else {
        root
    };

    // Deduplicate by `sessionId` if the same session exists in more than one
    // location, keeping the file with the newest `updatedAt`.
    let mut sessions: BTreeMap<String, (Option<chrono::DateTime<chrono::FixedOffset>>, Value)> =
        BTreeMap::new();

    for path in files(base, &mut scan, true) {
        if path.file_name().and_then(|n| n.to_str()) != Some("usage.json") {
            continue;
        }
        scan.found = true;
        let Ok(content) = fs::read_to_string(&path) else {
            scan.errors += 1;
            continue;
        };
        let Ok(value) = serde_json::from_str::<Value>(&content) else {
            scan.errors += 1;
            continue;
        };

        let key = value
            .get("sessionId")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| path.to_string_lossy().into_owned());
        let updated_at = value
            .get("updatedAt")
            .and_then(Value::as_str)
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok());

        let replace = match sessions.get(&key) {
            None => true,
            Some((prev_ts, _)) => match (prev_ts, updated_at) {
                (Some(prev), Some(curr)) => curr >= *prev,
                (None, Some(_)) => true,
                _ => false,
            },
        };
        if replace {
            sessions.insert(key, (updated_at, value));
        }
    }

    for (_, (_, value)) in sessions {
        let fallback_date = value.get("updatedAt").and_then(local_date);
        let turns = value.get("turns").and_then(Value::as_array);
        if let Some(turns) = turns.filter(|t| !t.is_empty()) {
            for turn in turns {
                let Some(date) = turn
                    .get("endedAt")
                    .and_then(local_date)
                    .or_else(|| fallback_date.clone())
                else {
                    scan.excluded += 1;
                    continue;
                };
                collect_usage_scope(turn, &date, &mut scan);
            }
        } else if let Some(session) = value.get("session") {
            let Some(date) = fallback_date else {
                scan.excluded += 1;
                continue;
            };
            collect_usage_scope(session, &date, &mut scan);
        }
    }

    scan
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_turns_model_usage_cost_and_deduplicates_sessions() {
        let root = tempfile::tempdir().unwrap();
        let sess_dir = root.path().join("sessions/%2Ftmp%2Fproj/sess-1");
        let dup_dir = root.path().join("sessions/%2Ftmp%2Fother/sess-1");
        fs::create_dir_all(&sess_dir).unwrap();
        fs::create_dir_all(&dup_dir).unwrap();

        let older = json!({
            "sessionId": "sess-1",
            "updatedAt": "2026-12-14T13:00:00Z",
            "turns": [{
                "turnNumber": 1,
                "endedAt": "2026-12-14T13:00:00Z",
                "modelUsage": {
                    "grok-4.7": {
                        "inputTokens": 100,
                        "outputTokens": 20,
                        "cachedReadTokens": 40,
                        "cacheCreationTokens": 0,
                        "reasoningTokens": 5,
                        "totalTokens": 120,
                        "modelCalls": 1,
                        "costUsdTicks": 100000000
                    }
                }
            }]
        });
        let newer = json!({
            "sessionId": "sess-1",
            "updatedAt": "2026-12-14T13:05:52Z",
            "turns": [
                {
                    "turnNumber": 1,
                    "endedAt": "2026-12-14T13:05:38Z",
                    "modelUsage": {
                        "grok-4.7": {
                            "inputTokens": 1000,
                            "outputTokens": 200,
                            "cachedReadTokens": 800,
                            "cacheCreationTokens": 0,
                            "reasoningTokens": 150,
                            "totalTokens": 1200,
                            "modelCalls": 4,
                            "costUsdTicks": 20000000000_u64
                        }
                    }
                },
                {
                    "turnNumber": 2,
                    "endedAt": "2026-12-14T13:05:52Z",
                    "modelUsage": {
                        "grok-4.7": {
                            "inputTokens": 300,
                            "outputTokens": 100,
                            "cachedReadTokens": 200,
                            "cacheCreationTokens": 0,
                            "reasoningTokens": 60,
                            "totalTokens": 400,
                            "modelCalls": 2,
                            "costUsdTicks": 5000000000_u64
                        }
                    }
                }
            ]
        });

        fs::write(sess_dir.join("usage.json"), older.to_string()).unwrap();
        fs::write(dup_dir.join("usage.json"), newer.to_string()).unwrap();

        let scan = read(root.path());
        assert!(scan.found);
        assert_eq!(scan.errors, 0);
        assert_eq!(scan.excluded, 0);
        assert_eq!(scan.records.len(), 2);

        let r0 = &scan.records[0];
        assert_eq!(r0.agent_id, AgentId::Grok);
        assert_eq!(r0.provider_id, "xai");
        assert_eq!(r0.model_id, "grok-4.7");
        assert_eq!(r0.input, 200);
        assert_eq!(r0.cache_read, 800);
        assert_eq!(r0.output, 50);
        assert_eq!(r0.reasoning, 150);
        assert_eq!(r0.calls, 4);
        assert!(r0.request_known && r0.cache_known && r0.cost_known);
        assert!((r0.cost - 2.0).abs() < 1e-9);

        let r1 = &scan.records[1];
        assert_eq!(r1.input, 100);
        assert_eq!(r1.cache_read, 200);
        assert_eq!(r1.output, 40);
        assert_eq!(r1.reasoning, 60);
        assert_eq!(r1.calls, 2);
        assert!((r1.cost - 0.5).abs() < 1e-9);
    }

    #[test]
    fn falls_back_to_session_summary_and_handles_corrupt_files() {
        let root = tempfile::tempdir().unwrap();
        let sess_dir = root.path().join("proj/sess-2");
        fs::create_dir_all(&sess_dir).unwrap();
        let payload = json!({
            "sessionId": "sess-2",
            "updatedAt": "2026-12-05T05:46:48Z",
            "session": {
                "inputTokens": 25887,
                "outputTokens": 572,
                "cachedReadTokens": 5376,
                "cacheCreationTokens": 0,
                "reasoningTokens": 491,
                "totalTokens": 26459,
                "modelCalls": 1,
                "costUsdTicks": 471420000,
                "primaryModelId": "grok-4.7"
            },
            "turns": []
        });
        fs::write(sess_dir.join("usage.json"), payload.to_string()).unwrap();

        let bad_dir = root.path().join("proj/bad");
        fs::create_dir_all(&bad_dir).unwrap();
        fs::write(bad_dir.join("usage.json"), "{ invalid json").unwrap();

        // Works when pointed directly at sessions directory as well.
        let scan = read(root.path());
        assert!(scan.found);
        assert_eq!(scan.errors, 1);
        assert_eq!(scan.records.len(), 1);
        let r = &scan.records[0];
        assert_eq!(r.input, 20511);
        assert_eq!(r.cache_read, 5376);
        assert_eq!(r.output, 81);
        assert_eq!(r.reasoning, 491);
        assert!((r.cost - 0.047142).abs() < 1e-9);
    }
}
