use crate::models::{MessageRecord, RawUsage};
use serde_json::Value;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, ErrorKind};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct Scan {
    pub records: Vec<MessageRecord>,
    pub errors: u64,
    pub excluded: u64,
    pub found: bool,
    pub raw: Vec<RawUsage>,
}

pub(super) fn files(dir: &Path, scan: &mut Scan, recursive: bool) -> Vec<PathBuf> {
    let mut pending = vec![dir.to_owned()];
    let mut paths = Vec::new();
    while let Some(dir) = pending.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) => {
                if e.kind() != ErrorKind::NotFound {
                    scan.errors += 1;
                }
                continue;
            }
        };
        for entry in entries {
            let Ok((path, kind)) = entry.and_then(|e| Ok((e.path(), e.file_type()?))) else {
                scan.errors += 1;
                continue;
            };
            if kind.is_file() {
                paths.push(path)
            } else if recursive && kind.is_dir() {
                pending.push(path)
            }
        }
    }
    paths.sort();
    paths
}

pub(super) fn read_lines(path: &Path, errors: &mut u64, mut visit: impl FnMut(Value)) {
    let Ok(f) = File::open(path) else {
        *errors += 1;
        return;
    };
    let mut reader = BufReader::new(f);
    let mut line = Vec::new();
    loop {
        line.clear();
        match reader.read_until(b'\n', &mut line) {
            Ok(0) => break,
            Err(_) => {
                *errors += 1;
                break;
            }
            Ok(_) => match serde_json::from_slice(&line) {
                Ok(value) => visit(value),
                Err(_) if line.ends_with(b"\n") => *errors += 1,
                Err(_) => break,
            },
        }
    }
}

pub(super) fn local_date(value: &Value) -> Option<String> {
    if let Some(ts) = value.as_i64() {
        return super::timestamp_to_date(ts);
    }
    let timestamp = value.as_str()?;
    chrono::DateTime::parse_from_rfc3339(timestamp)
        .ok()
        .map(|d| {
            d.with_timezone(&chrono::Local)
                .format("%Y-%m-%d")
                .to_string()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retries_an_unfinished_tail_and_counts_only_corrupt_complete_lines() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.jsonl");
        fs::write(&path, b"1\ninvalid\n2\n{\"n\":").unwrap();
        let read = || {
            let mut errors = 0;
            let mut rows = Vec::new();
            read_lines(&path, &mut errors, |row| rows.push(row));
            (rows, errors)
        };
        let (first, errors) = read();
        assert_eq!(first, vec![Value::from(1), Value::from(2)]);
        assert_eq!(errors, 1);
        use std::io::Write;
        fs::OpenOptions::new()
            .append(true)
            .open(path.as_path())
            .unwrap()
            .write_all(b"3}\n")
            .unwrap();
        let (second, errors) = read();
        assert_eq!(second.last(), Some(&serde_json::json!({"n":3})));
        assert_eq!(errors, 1);
    }
}
