use super::logs::{files, read_lines, Scan};
use crate::models::{AgentId, MessageRecord};
use serde_json::Value;
use std::{collections::BTreeMap, path::Path};
pub(super) fn read(root: &Path) -> Scan {
    let projects = root.join("projects");
    let mut scan = Scan::default();
    let mut responses = BTreeMap::new();
    for path in files(&projects, &mut scan, true) {
        let Ok(rel) = path.strip_prefix(&projects) else {
            continue;
        };
        let parts: Vec<_> = rel.iter().collect();
        if path.extension().and_then(|e| e.to_str()) != Some("jsonl")
            || !(parts.len() == 2
                || (parts.len() >= 4
                    && parts[2] == "subagents"
                    && path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with("agent-"))))
        {
            continue;
        }
        scan.found = true;
        let mut errors = 0;
        read_lines(&path, &mut errors, |v| {
            if v["type"] != "assistant" {
                return;
            }
            let m = &v["message"];
            let Some(u) = m["usage"].as_object() else {
                return;
            };
            let (Some(req), Some(msg), Some(ts)) = (
                v["requestId"].as_str(),
                m["id"].as_str(),
                v["timestamp"].as_str(),
            ) else {
                scan.excluded += 1;
                return;
            };
            let Ok(timestamp) = chrono::DateTime::parse_from_rfc3339(ts) else {
                scan.excluded += 1;
                return;
            };
            let count = |k: &str| u.get(k).and_then(Value::as_u64);
            let (Some(input), Some(output)) = (count("input_tokens"), count("output_tokens"))
            else {
                scan.excluded += 1;
                return;
            };
            if req.is_empty() || msg.is_empty() {
                scan.excluded += 1;
                return;
            }
            let id = (req.to_owned(), msg.to_owned());
            if responses
                .get(&id)
                .is_some_and(|(last, _)| *last > timestamp)
            {
                return;
            }
            let record = MessageRecord {
                agent_id: AgentId::Claude,
                provider_id: "unknown-claude".into(),
                model_id: m["model"].as_str().unwrap_or("unknown").to_owned(),
                date: timestamp
                    .with_timezone(&chrono::Local)
                    .format("%Y-%m-%d")
                    .to_string(),
                request_known: true,
                input,
                output,
                cache_read: count("cache_read_input_tokens").unwrap_or(0),
                cache_write: count("cache_creation_input_tokens").unwrap_or(0),
                cache_known: count("cache_read_input_tokens").is_some(),
                ..Default::default()
            };
            responses.insert(id, (timestamp, record));
        });
        scan.errors += errors;
    }
    scan.records = responses.into_values().map(|(_, r)| r).collect();
    scan
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;

    #[test]
    fn copied_subagent_responses_and_split_blocks_use_the_latest_usage() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("projects/team");
        let children = project.join("session/subagents");
        fs::create_dir_all(&children).unwrap();
        let response = |id: &str, day: u32, output: u64| {
            json!({
                "type":"assistant","timestamp":format!("2026-04-{day:02}T12:00:00Z"),"requestId":"r",
                "message":{"id":id,"model":"shared","usage":{"input_tokens":10,"output_tokens":output}}
            })
        };
        let early = response("msg", 1, 1);
        let final_row = response("msg", 2, 15);
        fs::write(
            project.join("session.jsonl"),
            format!("{early}\n{final_row}\n"),
        )
        .unwrap();
        let retry = response("retry", 2, 3);
        fs::write(
            children.join("agent-worker.jsonl"),
            format!("{early}\n{retry}\n"),
        )
        .unwrap();
        fs::write(
            children.join("mirror.jsonl"),
            response("mirror", 2, 100).to_string(),
        )
        .unwrap();
        let scan = read(dir.path());
        assert_eq!(scan.records.len(), 2);
        assert_eq!(
            scan.records.iter().map(|r| r.input + r.output).sum::<u64>(),
            38
        );
    }
}
