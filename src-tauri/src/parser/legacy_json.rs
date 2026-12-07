use std::path::Path;

use serde_json::Value;

use crate::models::MessageRecord;

use super::parse_message_value;

/// Recursively collect every `.json` file under `dir`.
fn collect_json_files(dir: &Path, files: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            collect_json_files(&path, files);
        } else if file_type.is_file() && path.extension().is_some_and(|ext| ext == "json") {
            files.push(path);
        }
    }
}

/// Parse assistant message records from a legacy OpenCode data directory.
///
/// Scans `<data_dir>/storage/message/` recursively for `.json` files.
/// Each file holds either a single message object or an array of message
/// objects. Malformed files produce warnings but never abort the scan.
pub(crate) fn parse_legacy_dir(
    data_dir: &Path,
) -> Result<(Vec<MessageRecord>, Vec<String>), String> {
    let message_dir = data_dir.join("storage").join("message");
    if !message_dir.is_dir() {
        return Err(format!(
            "legacy message directory not found: {}",
            message_dir.display()
        ));
    }

    let mut files = Vec::new();
    collect_json_files(&message_dir, &mut files);
    files.sort();

    let mut records = Vec::new();
    let mut warnings = Vec::new();
    let mut malformed_files = 0usize;

    for file in &files {
        let Ok(content) = std::fs::read_to_string(file) else {
            malformed_files += 1;
            continue;
        };
        let Ok(value) = serde_json::from_str::<Value>(&content) else {
            malformed_files += 1;
            continue;
        };
        match &value {
            Value::Array(items) => {
                for item in items {
                    match parse_message_value(item) {
                        Some(record) => records.push(record),
                        // Non-assistant or timestamp-less entries are skipped;
                        // only entries that are not message-shaped at all count.
                        None if item.is_object() => {}
                        None => malformed_files += 1,
                    }
                }
            }
            Value::Object(_) => {
                if let Some(record) = parse_message_value(&value) {
                    records.push(record);
                }
            }
            _ => malformed_files += 1,
        }
    }

    if malformed_files > 0 {
        warnings.push(format!(
            "Skipped {malformed_files} malformed entry/entries in legacy JSON storage."
        ));
    }

    Ok((records, warnings))
}
#[cfg(test)]
pub(crate) fn write_mock_legacy_dir_for_test(data_dir: &Path) {
    use serde_json::json;

    let message_dir = data_dir.join("storage").join("message");
    std::fs::create_dir_all(message_dir.join("nested")).unwrap();

    let ts_ms = 1_775_126_346_305i64;
    let single = json!({
        "role": "assistant",
        "time": { "created": ts_ms },
        "providerID": "anthropic",
        "modelID": "claude-sonnet-4",
        "cost": 0.25,
        "tokens": { "input": 100, "output": 40, "reasoning": 5,
                    "cache": { "read": 60, "write": 8 } }
    });
    std::fs::write(message_dir.join("a.json"), single.to_string()).unwrap();

    let array = json!([
        {
            "role": "assistant",
            "time": { "created": ts_ms },
            "providerID": "openai",
            "modelID": "gpt-5",
            "tokens": { "input": 30, "output": 10, "cache": { "read": 20 } }
        },
        { "role": "user", "time": { "created": ts_ms } },
        42
    ]);
    std::fs::write(message_dir.join("nested").join("b.json"), array.to_string()).unwrap();

    std::fs::write(message_dir.join("bad.json"), "{not valid json").unwrap();
    std::fs::write(message_dir.join("notes.txt"), "ignored").unwrap();
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{parse_legacy_dir, write_mock_legacy_dir_for_test};
    use crate::parser::timestamp_to_date;

    #[test]
    fn parses_single_objects_and_arrays_recursively() {
        let dir = tempfile::tempdir().unwrap();
        let data_dir = dir.path().join("data");
        write_mock_legacy_dir_for_test(&data_dir);

        let (records, warnings) = parse_legacy_dir(&data_dir).unwrap();
        assert_eq!(records.len(), 2, "user message and scalar must be skipped");

        let anthropic = records
            .iter()
            .find(|r| r.provider_id == "anthropic")
            .unwrap();
        assert_eq!(anthropic.model_id, "claude-sonnet-4");
        assert_eq!(anthropic.cache_read, 60);
        assert_eq!(
            anthropic.date,
            timestamp_to_date(1_775_126_346_305).unwrap()
        );

        let openai = records.iter().find(|r| r.provider_id == "openai").unwrap();
        assert_eq!(openai.input, 30);
        assert_eq!(openai.cache_read, 20);

        // bad.json is malformed and the scalar 42 in b.json is not a
        // message; notes.txt is not scanned at all.
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("Skipped 2"));
    }

    #[test]
    fn missing_storage_dir_returns_error() {
        let dir = tempfile::tempdir().unwrap();
        let result = parse_legacy_dir(&dir.path().join("nothing-here"));
        assert!(result.is_err());
    }

    #[test]
    fn empty_storage_dir_yields_no_records() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("storage").join("message")).unwrap();
        let (records, warnings) = parse_legacy_dir(dir.path()).unwrap();
        assert!(records.is_empty());
        assert!(warnings.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn unreadable_file_does_not_abort_scan() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let message_dir = dir.path().join("storage").join("message");
        std::fs::create_dir_all(&message_dir).unwrap();
        let unreadable = message_dir.join("locked.json");
        std::fs::write(&unreadable, "{}").unwrap();
        std::fs::set_permissions(&unreadable, std::fs::Permissions::from_mode(0o000)).unwrap();

        let ts_ms = 1_775_126_346_305i64;
        let ok = serde_json::json!({
            "role": "assistant",
            "time": { "created": ts_ms },
            "providerID": "anthropic",
            "modelID": "claude",
            "tokens": { "input": 1 }
        });
        std::fs::write(message_dir.join("ok.json"), ok.to_string()).unwrap();

        let (records, warnings) = parse_legacy_dir(dir.path()).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("Skipped 1"));

        // Restore permissions so tempfile can clean up.
        std::fs::set_permissions(&unreadable, std::fs::Permissions::from_mode(0o644)).unwrap();
    }

    #[test]
    fn rejects_non_directory_path() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("file.txt");
        std::fs::write(&file, "x").unwrap();
        let result = parse_legacy_dir(Path::new(&file));
        assert!(result.is_err());
    }
}
