use super::logs::{files, local_date, read_lines, Scan};
use crate::models::{AgentId, MessageRecord};
use serde_json::Value;
use std::{collections::HashSet, path::Path};

#[derive(Clone, Copy, Default, PartialEq)]
struct Usage {
    input: Option<u64>,
    cached: Option<u64>,
    write: Option<u64>,
    output: Option<u64>,
    reasoning: Option<u64>,
    total: u64,
}
impl Usage {
    fn parse(v: &Value) -> Option<Self> {
        let get = |k: &str| v.get(k).and_then(Value::as_u64);
        let input = get("input_tokens");
        let output = get("output_tokens");
        Some(Self {
            input,
            output,
            cached: get("cached_input_tokens"),
            write: get("cache_write_input_tokens"),
            reasoning: get("reasoning_output_tokens"),
            total: get("total_tokens").or_else(|| input?.checked_add(output?))?,
        })
    }
    fn delta(self, old: Self) -> Option<Self> {
        fn diff(new: Option<u64>, old: Option<u64>) -> Option<u64> {
            new?.checked_sub(old?)
        }
        Some(Self {
            total: self.total.checked_sub(old.total)?,
            input: diff(self.input, old.input),
            output: diff(self.output, old.output),
            cached: diff(self.cached, old.cached),
            write: diff(self.write, old.write),
            reasoning: diff(self.reasoning, old.reasoning),
        })
    }
    fn record(
        self,
        date: String,
        provider: &str,
        model: &str,
        request_known: bool,
        includes: Option<bool>,
    ) -> MessageRecord {
        let mut row = MessageRecord {
            agent_id: AgentId::Codex,
            provider_id: provider.into(),
            model_id: model.into(),
            date,
            request_known,
            unclassified: self.total,
            ..Default::default()
        };
        let (Some(i), Some(o)) = (self.input, self.output) else {
            return row;
        };
        let read = self.cached.unwrap_or(0);
        let write = self.write.unwrap_or(0);
        let reasoning = self.reasoning.unwrap_or(0);
        let Some(base) = i.checked_add(o) else {
            return row;
        };
        let separate_reasoning = includes == Some(false);
        let Some(subtotal) = base.checked_add(if separate_reasoning { reasoning } else { 0 })
        else {
            return row;
        };
        let write_separate = write > 0 && subtotal.checked_add(write) == Some(self.total);
        if subtotal != self.total && !write_separate {
            return row;
        }
        let Some(input) = i
            .checked_sub(read)
            .and_then(|n| n.checked_sub(if write_separate { 0 } else { write }))
        else {
            return row;
        };
        let Some(output) = o.checked_sub(if separate_reasoning { 0 } else { reasoning }) else {
            return row;
        };
        row.input = if self.cached.is_some() { input } else { 0 };
        row.cache_read = read;
        row.output = output;
        row.cache_write = write;
        row.reasoning = reasoning;
        row.cache_known = self.cached.is_some();
        row.unclassified = if self.cached.is_some() { 0 } else { input };
        row
    }
}

pub(super) fn read(root: &Path) -> Scan {
    let mut scan = Scan::default();
    let mut paths = files(&root.join("sessions"), &mut scan, true);
    paths.extend(files(&root.join("archived_sessions"), &mut scan, true));
    // Identical events copied between archives and active rollouts share a session ID and timestamp.
    let mut seen = HashSet::new();

    for path in paths {
        if !path
            .file_name()
            .and_then(|v| v.to_str())
            .is_some_and(|s| s.starts_with("rollout-") && s.ends_with(".jsonl"))
        {
            continue;
        }
        scan.found = true;
        let mut session = String::new();
        let mut provider = String::from("unknown-codex");
        let mut model = String::from("unknown");
        let mut previous: Option<Usage> = None;
        let mut is_fork = false;
        let mut fork_time = None;
        let mut errors = 0;
        read_lines(&path, &mut errors, |v| {
            let p = &v["payload"];
            let ts = v["timestamp"].as_str().unwrap_or("");
            match v["type"].as_str() {
                Some("session_meta") => {
                    if let Some(id) = p["id"].as_str() {
                        if !session.is_empty() {
                            return;
                        }
                        session = id.into();
                        provider = p["model_provider"]
                            .as_str()
                            .unwrap_or("unknown-codex")
                            .into();
                        is_fork = ["forked_from_id", "forked_from"]
                            .iter()
                            .any(|key| p.get(key).is_some_and(|v| !v.is_null()));
                        if is_fork {
                            fork_time = p["timestamp"]
                                .as_str()
                                .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
                                .or_else(|| chrono::DateTime::parse_from_rfc3339(ts).ok());
                        }
                    }
                }
                Some("turn_context") => model = p["model"].as_str().unwrap_or("unknown").into(),
                Some("event_msg") if p["type"] == "token_count" => {
                    let info = &p["info"];
                    let total = Usage::parse(&info["total_token_usage"]);
                    let last = Usage::parse(&info["last_token_usage"]);
                    if last.is_none() && total.is_none() {
                        return;
                    }
                    let old = previous;
                    previous = total;
                    if let (Some(new), Some(old)) = (total, old) {
                        if new == old {
                            return;
                        }
                        if new.total < old.total
                            || [
                                (new.input, old.input),
                                (new.cached, old.cached),
                                (new.write, old.write),
                                (new.output, old.output),
                                (new.reasoning, old.reasoning),
                            ]
                            .into_iter()
                            .any(|(new, old)| new.zip(old).is_some_and(|(n, o)| n < o))
                        {
                            scan.excluded += 1;
                            return;
                        }
                    }
                    if session.is_empty() || ts.is_empty() {
                        scan.excluded += 1;
                        return;
                    }
                    if is_fork
                        && !fork_time.is_some_and(|t| {
                            chrono::DateTime::parse_from_rfc3339(ts).is_ok_and(|x| x > t)
                        })
                    {
                        return;
                    }
                    let Some(date) = local_date(&v["timestamp"]) else {
                        scan.excluded += 1;
                        return;
                    };
                    let (usage, known) = if let Some(last) = last {
                        (last, true)
                    } else if let Some(diff) = total.and_then(|u| old.and_then(|o| u.delta(o))) {
                        (diff, false)
                    } else {
                        scan.excluded += 1;
                        return;
                    };
                    if !seen.insert((
                        session.clone(),
                        ts.to_owned(),
                        total.map(|t| t.total),
                        usage.total,
                    )) {
                        return;
                    }
                    let record = usage.record(
                        date,
                        &provider,
                        if known { &model } else { "unknown" },
                        known,
                        info["last_usage_includes_reasoning"].as_bool(),
                    );
                    scan.records.push(record);
                }
                _ => {}
            }
        });
        scan.errors += errors;
    }
    scan
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;

    #[test]
    fn archived_fork_counts_only_new_usage_and_differences_precede_filters() {
        let dir = tempfile::tempdir().unwrap();
        let before = "2026-04-01T12:00:00Z";
        let start = "2026-04-02T12:00:00Z";
        let after = "2026-04-03T12:00:00Z";
        let snapshot = |ts: &str, tokens: u64| json!({"timestamp":ts,"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":tokens}}}});
        let rows = [
            json!({"timestamp":start,"type":"session_meta","payload":{"id":"child","forked_from_id":"parent","timestamp":start}}),
            json!({"timestamp":before,"type":"event_msg","payload":{"type":"token_count","info":{"last_token_usage":{"total_tokens":100},"total_token_usage":{"total_tokens":100}}}}),
            snapshot(after, 145),
            snapshot(after, 145),
            snapshot(after, 2),
        ];
        let contents = rows.iter().map(|v| format!("{v}\n")).collect::<String>();
        for sub in ["sessions", "archived_sessions"] {
            fs::create_dir(dir.path().join(sub)).unwrap();
            fs::write(dir.path().join(sub).join("rollout-child.jsonl"), &contents).unwrap();
        }
        let scan = read(dir.path());
        assert_eq!(scan.records.len(), 1);
        let row = &scan.records[0];
        assert_eq!(row.unclassified, 45);
        assert_eq!(row.date, local_date(&json!(after)).unwrap());
        assert!(!row.request_known);
        assert_eq!(row.model_id, "unknown");
    }
    #[test]
    fn reconciles_extra_reasoning_and_cache_writes_with_reported_total() {
        let usage=Usage::parse(&json!({"input_tokens":120,"cached_input_tokens":20,"cache_write_input_tokens":5,"output_tokens":30,"reasoning_output_tokens":10,"total_tokens":165})).unwrap();
        let row = usage.record("date".into(), "provider", "model", true, Some(false));
        assert_eq!(
            (
                row.input,
                row.cache_read,
                row.cache_write,
                row.output,
                row.reasoning
            ),
            (100, 20, 5, 30, 10)
        );
        let ambiguous = Usage {
            total: 170,
            ..usage
        }
        .record("date".into(), "p", "m", true, None);
        assert_eq!(ambiguous.unclassified, 170);
        assert!(!ambiguous.cache_known);
    }
}
