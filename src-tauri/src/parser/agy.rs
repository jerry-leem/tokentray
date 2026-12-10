use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::models::{AgentId, MessageRecord};

use super::logs::{local_date, read_lines, Scan};

/// Transcript row type that represents one model call.
const PLANNER_RESPONSE: &str = "PLANNER_RESPONSE";

#[derive(Default)]
struct StepUsage {
    date: String,
    model_id: String,
    input: Option<u64>,
    output: Option<u64>,
    cache_read: Option<u64>,
}

/// Read agy (Antigravity CLI) transcripts below a brain directory.
///
/// Accepts either the `brain` directory itself (e.g.
/// `~/.gemini/antigravity-cli/brain`) or its parent directory containing
/// `brain/`. Per conversation (`<id>/.system_generated/logs/`) exactly one
/// file is read: `transcript_full.jsonl` when present, else
/// `transcript.jsonl`. Rows are merged by `step_index` (last update wins)
/// and each merged `PLANNER_RESPONSE` step with usage becomes one
/// [`MessageRecord`]: `input_tokens` is uncached input, `cache_read_tokens`
/// is cached prompt input, and `output_tokens` is generated output.
pub(super) fn read(root: &Path) -> Scan {
    let mut scan = Scan::default();
    let nested_brain = root.join("brain");
    let base = if nested_brain.is_dir() && !nested_brain.join(".system_generated").is_dir() {
        nested_brain.as_path()
    } else {
        root
    };

    let entries = match fs::read_dir(base) {
        Ok(entries) => entries,
        Err(e) => {
            if e.kind() != ErrorKind::NotFound {
                scan.errors += 1;
            }
            return scan;
        }
    };

    let mut conv_dirs: Vec<PathBuf> = Vec::new();
    for entry in entries {
        let Ok((path, kind)) = entry.and_then(|e| Ok((e.path(), e.file_type()?))) else {
            scan.errors += 1;
            continue;
        };
        if kind.is_dir() {
            conv_dirs.push(path);
        }
    }
    conv_dirs.sort();

    let mut transcripts: Vec<PathBuf> = Vec::new();
    for dir in conv_dirs {
        let logs = dir.join(".system_generated").join("logs");
        let full = logs.join("transcript_full.jsonl");
        let summary = logs.join("transcript.jsonl");
        if full.is_file() {
            transcripts.push(full);
        } else if summary.is_file() {
            transcripts.push(summary);
        }
    }

    for transcript in &transcripts {
        scan.found = true;
        // step_index -> counters of the last update, ordered by step.
        let mut steps: BTreeMap<u64, StepUsage> = BTreeMap::new();
        let mut excluded = 0u64;
        read_lines(transcript, &mut scan.errors, |row| {
            if row.get("type").and_then(Value::as_str) != Some(PLANNER_RESPONSE) {
                return;
            }
            let input = super::json_u64(&row, "input_tokens");
            let output = super::json_u64(&row, "output_tokens");
            let cache_read = super::json_u64(&row, "cache_read_tokens");
            if input.is_none() && output.is_none() && cache_read.is_none() {
                // Usage-less step: plain activity, never counted or excluded.
                return;
            }
            // A step with usage must be identifiable (step_index) and
            // datable (created_at) to be reported.
            let Some(index) = super::json_u64(&row, "step_index") else {
                excluded += 1;
                return;
            };
            let step = steps.entry(index).or_default();
            if let Some(date) = row.get("created_at").and_then(local_date) {
                step.date = date;
            }
            if let Some(model) = row["model"].as_str() {
                step.model_id = model.to_owned();
            }
            step.input = input.or(step.input);
            step.output = output.or(step.output);
            step.cache_read = cache_read.or(step.cache_read);
        });
        scan.excluded += excluded;
        for step in steps.into_values() {
            if step.date.is_empty() {
                scan.excluded += 1;
                continue;
            }
            let model_id = if step.model_id.is_empty() {
                "unknown".into()
            } else {
                step.model_id
            };
            scan.records.push(MessageRecord {
                agent_id: AgentId::Agy,
                provider_id: "unknown-agy".into(),
                model_id,
                date: step.date,
                request_known: true,
                input: step.input.unwrap_or(0),
                cache_read: step.cache_read.unwrap_or(0),
                output: step.output.unwrap_or(0),
                cache_known: step.input.is_some() && step.cache_read.is_some(),
                ..Default::default()
            });
        }
    }
    scan
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;

    #[test]
    fn prefers_full_transcript_and_merges_partial_steps_without_counting_mirrors() {
        let root = tempfile::tempdir().unwrap();
        let logs = root.path().join("conversation/.system_generated/logs");
        fs::create_dir_all(&logs).unwrap();
        let initial = json!({"type":"PLANNER_RESPONSE","step_index":1,"model":"gemini-4-neon-medium","created_at":"2026-01-01T12:00:00Z","input_tokens":10,"cache_read_tokens":30});
        let update = json!({"type":"PLANNER_RESPONSE","step_index":1,"output_tokens":8});
        let separate = json!({"type":"PLANNER_RESPONSE","step_index":2,"created_at":"2026-01-01T13:00:00Z","output_tokens":2});
        let full = logs.join("transcript_full.jsonl");
        fs::write(&full, format!("{initial}\n{update}\ninvalid\n")).unwrap();
        fs::write(logs.join("transcript.jsonl"), separate.to_string()).unwrap();
        let mirror = root
            .path()
            .join("backup/conversation/.system_generated/logs");
        fs::create_dir_all(&mirror).unwrap();
        fs::write(mirror.join("transcript.jsonl"), separate.to_string()).unwrap();
        let scan = read(root.path());
        assert!(scan.found && scan.raw.is_empty());
        assert_eq!(scan.errors, 1);
        assert_eq!(scan.records.len(), 1);
        let r = &scan.records[0];
        assert_eq!(r.agent_id, AgentId::Agy);
        assert_eq!(r.provider_id, "unknown-agy");
        assert_eq!(r.model_id, "gemini-4-neon-medium");
        assert_eq!((r.input, r.cache_read, r.output), (10, 30, 8));
        assert!(r.request_known && r.cache_known);

        fs::remove_file(full).unwrap();
        let fallback = read(root.path());
        assert_eq!(fallback.records.len(), 1);
        assert_eq!(
            (fallback.records[0].input, fallback.records[0].output),
            (0, 2)
        );
        assert!(!fallback.records[0].cache_known);
    }

    #[test]
    fn accepts_parent_directory_containing_brain() {
        let root = tempfile::tempdir().unwrap();
        let logs = root.path().join("brain/conv/.system_generated/logs");
        fs::create_dir_all(&logs).unwrap();
        let row = json!({
            "type": "PLANNER_RESPONSE",
            "step_index": 1,
            "model": "gemini-4-neon-medium",
            "created_at": "2026-12-08T04:15:31Z",
            "input_tokens": 3127,
            "cache_read_tokens": 10823,
            "output_tokens": 222
        });
        fs::write(logs.join("transcript_full.jsonl"), format!("{row}\n")).unwrap();
        let scan = read(root.path());
        assert!(scan.found);
        assert_eq!(scan.errors, 0);
        assert_eq!(scan.records.len(), 1);
        assert_eq!(scan.records[0].input, 3127);
        assert_eq!(scan.records[0].cache_read, 10823);
        assert_eq!(scan.records[0].output, 222);
    }

    #[test]
    fn usage_less_activity_and_unidentifiable_counters_stay_out_of_shared_totals() {
        let root = tempfile::tempdir().unwrap();
        let logs = root.path().join("conversation/.system_generated/logs");
        fs::create_dir_all(&logs).unwrap();
        fs::write(
            logs.join("transcript.jsonl"),
            [
                json!({"type":"PLANNER_RESPONSE","step_index":0}),
                json!({"type":"PLANNER_RESPONSE","output_tokens":4}),
            ]
            .iter()
            .map(|v| format!("{v}\n"))
            .collect::<String>(),
        )
        .unwrap();
        let scan = read(root.path());
        assert!(scan.found);
        assert_eq!(scan.excluded, 1);
        assert!(scan.raw.is_empty() && scan.records.is_empty());
    }
}
