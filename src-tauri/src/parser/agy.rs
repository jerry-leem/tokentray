use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::models::RawUsage;

use super::logs::{files, local_date, read_lines, Scan};

/// Transcript row type that represents one model call.
const PLANNER_RESPONSE: &str = "PLANNER_RESPONSE";

/// Read agy (Antigravity CLI) transcripts below a brain directory.
///
/// Per conversation (`<id>/.system_generated/logs/`) exactly one file is
/// read: `transcript_full.jsonl` when present, else `transcript.jsonl`.
/// Rows are merged by `step_index` (last update wins) and each merged
/// `PLANNER_RESPONSE` step with usage becomes one [`RawUsage`] row. The
/// counter semantics are unverified, so no normalized record is emitted:
/// the counters surface only via [`Scan::raw`] and activity only via
/// [`Scan::found`].
pub(super) fn read(root: &Path) -> Scan {
    let mut scan = Scan::default();
    // logs directory -> chosen transcript, ordered by directory path.
    let mut transcripts: BTreeMap<PathBuf, PathBuf> = BTreeMap::new();
    for path in files(root, &mut scan, true) {
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        if name != "transcript_full.jsonl" && name != "transcript.jsonl" {
            continue;
        }
        let Ok(relative) = path.strip_prefix(root) else {
            continue;
        };
        let parts: Vec<_> = relative.iter().collect();
        if parts.len() != 4 || parts[1] != ".system_generated" || parts[2] != "logs" {
            continue;
        }
        // One transcript per conversation: full wins over the summary file.
        let Some(dir) = path.parent() else {
            continue;
        };
        let chosen = transcripts
            .entry(dir.to_path_buf())
            .or_insert_with(|| path.clone());
        if name == "transcript_full.jsonl" {
            *chosen = path;
        }
    }

    for transcript in transcripts.values() {
        scan.found = true;
        // step_index -> raw counters of the last update, ordered by step.
        let mut steps: BTreeMap<u64, RawUsage> = BTreeMap::new();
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
        for mut step in steps.into_values() {
            if step.date.is_empty() {
                scan.excluded += 1;
                continue;
            }
            if step.model_id.is_empty() {
                step.model_id = "unknown".into();
            }
            scan.raw.push(step);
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
        let initial = json!({"type":"PLANNER_RESPONSE","step_index":1,"model":"model","created_at":"2026-01-01T12:00:00Z","input_tokens":0,"cache_read_tokens":30});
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
        assert!(scan.found && scan.records.is_empty());
        assert_eq!(scan.errors, 1);
        assert_eq!(scan.raw.len(), 1);
        assert_eq!(
            (
                scan.raw[0].input,
                scan.raw[0].cache_read,
                scan.raw[0].output
            ),
            (Some(0), Some(30), Some(8))
        );
        fs::remove_file(full).unwrap();
        let fallback = read(root.path());
        assert_eq!(fallback.raw.len(), 1);
        assert_eq!(
            (fallback.raw[0].input, fallback.raw[0].output),
            (None, Some(2))
        );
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
