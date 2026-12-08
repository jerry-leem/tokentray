use std::path::Path;

use rusqlite::{Connection, OpenFlags};
use serde_json::Value;

use crate::models::MessageRecord;

use super::{is_assistant_payload, parse_message_value_with_fallback};

/// Tables that may hold message rows, in priority order. OpenCode v2.4.4+
/// writes to `session_message` (a superset of the v1 `message` table);
/// older databases only have `message`.
const MESSAGE_TABLES: &[&str] = &["session_message", "message"];
/// Candidate column names for the JSON payload, in priority order.
const PAYLOAD_COLUMNS: &[&str] = &["data", "message", "json", "payload"];
/// Candidate column names for a message timestamp, in priority order.
const TIME_COLUMNS: &[&str] = &["time_created", "created_at", "timestamp", "time"];

fn is_safe_identifier(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn table_columns(conn: &Connection, table: &str) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|e| format!("failed to inspect `{table}` table: {e}"))?;
    let columns = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|e| format!("failed to read `{table}` schema: {e}"))?
        .filter_map(Result::ok)
        .collect();
    Ok(columns)
}

fn table_exists(conn: &Connection, table: &str) -> Result<bool, String> {
    let mut stmt = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name = ?1")
        .map_err(|e| format!("failed to query sqlite_master: {e}"))?;
    let exists = stmt
        .exists(rusqlite::params![table])
        .map_err(|e| format!("failed to query sqlite_master: {e}"))?;
    Ok(exists)
}

/// The message table to read from: `session_message` when present,
/// otherwise the legacy `message` table.
fn resolve_message_table(conn: &Connection) -> Result<Option<String>, String> {
    for table in MESSAGE_TABLES {
        if table_exists(conn, table)? {
            return Ok(Some((*table).to_string()));
        }
    }
    Ok(None)
}

/// Parse assistant message records from a read-only OpenCode `opencode.db`.
///
/// The database is opened strictly read-only so an actively running
/// OpenCode instance is never blocked or mutated. The v2 `session_message`
/// table is preferred when present, falling back to the legacy `message`
/// table. Schema differences (missing optional columns, extra columns, or
/// a missing message table) degrade to warnings instead of errors.
pub(crate) fn parse_sqlite_db(db_path: &Path) -> Result<(Vec<MessageRecord>, Vec<String>), String> {
    let conn = Connection::open_with_flags(
        db_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| format!("failed to open SQLite database {}: {e}", db_path.display()))?;

    let mut warnings = Vec::new();
    let mut records = Vec::new();

    let Some(table) = resolve_message_table(&conn)? else {
        warnings.push("No `message` or `session_message` table found in database.".to_string());
        return Ok((records, warnings));
    };

    let columns = table_columns(&conn, &table)?;
    let payload_column = PAYLOAD_COLUMNS
        .iter()
        .map(|name| name.to_string())
        .find(|name| columns.contains(name) && is_safe_identifier(name));
    let Some(payload_column) = payload_column else {
        warnings.push(format!(
            "`{table}` table has no JSON payload column (expected `data`); skipping."
        ));
        return Ok((records, warnings));
    };
    let time_column = TIME_COLUMNS
        .iter()
        .map(|name| name.to_string())
        .find(|name| columns.contains(name) && is_safe_identifier(name));
    let has_type_column = columns.iter().any(|c| c == "type");

    // Only reference columns that actually exist, so minor schema drift
    // does not break the query.
    let mut selected = vec![payload_column];
    if let Some(time) = &time_column {
        selected.push(time.clone());
    }
    if has_type_column {
        selected.push("type".to_string());
    }
    let query = format!("SELECT {} FROM {table}", selected.join(", "));

    let mut stmt = conn
        .prepare(&query)
        .map_err(|e| format!("failed to prepare message query: {e}"))?;
    let mut rows = stmt
        .query([])
        .map_err(|e| format!("failed to query messages: {e}"))?;

    let time_index = if time_column.is_some() { Some(1) } else { None };
    let type_index = if has_type_column {
        Some(if time_column.is_some() { 2 } else { 1 })
    } else {
        None
    };

    let mut malformed = 0usize;
    while let Some(row) = rows
        .next()
        .map_err(|e| format!("failed to read message row: {e}"))?
    {
        let payload: String = row.get(0).unwrap_or_default();
        let db_ts: Option<i64> = match time_index {
            Some(i) => row.get(i).unwrap_or(None),
            None => None,
        };
        // In `session_message` the `type` column identifies assistant rows
        // even when the JSON payload omits `role`.
        let assistant_hint = match type_index {
            Some(i) => row
                .get::<_, Option<String>>(i)
                .ok()
                .flatten()
                .is_some_and(|t| t.eq_ignore_ascii_case("assistant")),
            None => false,
        };
        let Ok(value) = serde_json::from_str::<Value>(&payload) else {
            malformed += 1;
            continue;
        };
        // User/tool messages are normal; only assistant rows matter.
        if !is_assistant_payload(&value, assistant_hint) {
            continue;
        }
        match parse_message_value_with_fallback(&value, db_ts, assistant_hint) {
            Some(record) => records.push(record),
            None => malformed += 1,
        }
    }

    if malformed > 0 {
        warnings.push(format!(
            "Skipped {malformed} assistant message row(s) with invalid JSON or no timestamp."
        ));
    }

    Ok((records, warnings))
}
#[cfg(test)]
pub(crate) fn create_mock_db_for_test(path: &Path) {
    create_mock_db_with_schema(path, true, None);
}

/// Create a v2-style database with only a `session_message` table.
/// The assistant payload intentionally omits `role` (identified by the
/// `type` column) and uses `model.id` / `time.firstToken` / `time.streamed`.
#[cfg(test)]
pub(crate) fn create_mock_v2_db_for_test(path: &Path) {
    use rusqlite::params;
    use serde_json::json;

    let conn = Connection::open(path).unwrap();
    conn.execute_batch(
        "CREATE TABLE session_message (
            id TEXT PRIMARY KEY,
            session_id TEXT NOT NULL,
            type TEXT NOT NULL,
            seq INTEGER NOT NULL,
            time_created INTEGER NOT NULL,
            time_updated INTEGER NOT NULL,
            data TEXT NOT NULL
        );",
    )
    .unwrap();

    let ts = 1_775_126_346_000i64;
    // Assistant row without a `role` field: the `type` column identifies it.
    let assistant = json!({
        "time": {
            "created": ts,
            "firstToken": ts + 1500,
            "streamed": ts + 3500,
            "completed": ts + 4000
        },
        "model": { "id": "claude-sonnet-4", "providerID": "anthropic" },
        "cost": 0.3,
        "tokens": {
            "input": 200, "output": 100, "reasoning": 50,
            "cache": { "read": 120, "write": 30 }
        }
    });
    conn.execute(
        "INSERT INTO session_message (id, session_id, type, seq, time_created, time_updated, data)
         VALUES (?1, ?2, 'assistant', 1, ?3, ?3, ?4)",
        params!["msg_v2_1", "ses_1", ts, assistant.to_string()],
    )
    .unwrap();

    // User row: skipped via the type column.
    let user = json!({ "time": { "created": ts } });
    conn.execute(
        "INSERT INTO session_message (id, session_id, type, seq, time_created, time_updated, data)
         VALUES (?1, ?2, 'user', 2, ?3, ?3, ?4)",
        params!["msg_v2_2", "ses_1", ts, user.to_string()],
    )
    .unwrap();

    // Assistant row that also carries an explicit role and no perf fields.
    let with_role = json!({
        "role": "assistant",
        "time": { "created": ts },
        "providerID": "openai",
        "modelID": "gpt-5",
        "tokens": { "input": 10 }
    });
    conn.execute(
        "INSERT INTO session_message (id, session_id, type, seq, time_created, time_updated, data)
         VALUES (?1, ?2, 'assistant', 3, ?3, ?3, ?4)",
        params!["msg_v2_3", "ses_1", ts, with_role.to_string()],
    )
    .unwrap();
}

#[cfg(test)]
fn create_mock_db_with_schema(path: &Path, with_time: bool, extra_column: Option<&str>) {
    use rusqlite::params;
    use serde_json::json;

    let conn = Connection::open(path).unwrap();
    let time_cols = if with_time {
        "time_created INTEGER NOT NULL, time_updated INTEGER NOT NULL,"
    } else {
        ""
    };
    let extra = extra_column
        .map(|c| format!("{c} DEFAULT NULL,"))
        .unwrap_or_default();
    conn.execute_batch(&format!(
        "CREATE TABLE message (
            id TEXT PRIMARY KEY,
            session_id TEXT NOT NULL,
            {time_cols}
            {extra}
            data TEXT NOT NULL
        );"
    ))
    .unwrap();

    let insert_sql = if with_time {
        "INSERT INTO message (id, session_id, time_created, time_updated, data)
         VALUES (?1, ?2, ?3, ?4, ?5)"
    } else {
        "INSERT INTO message (id, session_id, data) VALUES (?1, ?2, ?3)"
    };
    let ts_ms = 1_775_126_346_305i64;

    // Valid assistant message.
    let assistant = json!({
        "role": "assistant",
        "time": { "created": ts_ms },
        "providerID": "anthropic",
        "modelID": "claude-sonnet-4",
        "cost": 0.5,
        "tokens": { "input": 100, "output": 50, "reasoning": 0,
                    "cache": { "read": 80, "write": 10 } }
    });
    if with_time {
        conn.execute(
            insert_sql,
            params!["msg_1", "ses_1", ts_ms, ts_ms, assistant.to_string()],
        )
        .unwrap();
    } else {
        conn.execute(insert_sql, params!["msg_1", "ses_1", assistant.to_string()])
            .unwrap();
    }

    // User message: must be skipped silently.
    let user = json!({ "role": "user", "time": { "created": ts_ms } });
    if with_time {
        conn.execute(
            insert_sql,
            params!["msg_2", "ses_1", ts_ms, ts_ms, user.to_string()],
        )
        .unwrap();
    } else {
        conn.execute(insert_sql, params!["msg_2", "ses_1", user.to_string()])
            .unwrap();
    }

    // Assistant without a timestamp in the payload: falls back to the
    // DB time column when it exists.
    let no_ts = json!({
        "role": "assistant",
        "providerID": "openai",
        "modelID": "gpt-5",
        "tokens": { "input": 10, "output": 5, "cache": { "read": 4 } }
    });
    if with_time {
        conn.execute(
            insert_sql,
            params!["msg_3", "ses_1", ts_ms, ts_ms, no_ts.to_string()],
        )
        .unwrap();
    } else {
        conn.execute(insert_sql, params!["msg_3", "ses_1", no_ts.to_string()])
            .unwrap();
    }

    // Malformed JSON payload: counted as a warning, not an error.
    let malformed = "{not valid json".to_string();
    if with_time {
        conn.execute(
            insert_sql,
            params!["msg_4", "ses_1", ts_ms, ts_ms, malformed],
        )
        .unwrap();
    } else {
        conn.execute(insert_sql, params!["msg_4", "ses_1", malformed])
            .unwrap();
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use rusqlite::{Connection, OpenFlags};

    use super::{
        create_mock_db_for_test, create_mock_db_with_schema, create_mock_v2_db_for_test,
        parse_sqlite_db,
    };
    use crate::parser::timestamp_to_date;

    #[test]
    fn parses_mock_db() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("opencode.db");
        create_mock_db_for_test(&db_path);

        let (records, warnings) = parse_sqlite_db(&db_path).unwrap();
        assert_eq!(records.len(), 2, "user message must be skipped");

        let anthropic = records
            .iter()
            .find(|r| r.provider_id == "anthropic")
            .unwrap();
        assert_eq!(anthropic.model_id, "claude-sonnet-4");
        assert_eq!(anthropic.input, 100);
        assert_eq!(anthropic.cache_read, 80);
        assert_eq!(
            anthropic.date,
            timestamp_to_date(1_775_126_346_305).unwrap()
        );

        // Payload without timestamp uses the DB time_created column.
        let openai = records.iter().find(|r| r.provider_id == "openai").unwrap();
        assert_eq!(openai.date, timestamp_to_date(1_775_126_346_305).unwrap());

        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("Skipped 1"));
    }

    #[test]
    fn missing_message_table_is_a_warning_not_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("empty.db");
        Connection::open(&db_path)
            .unwrap()
            .execute_batch("CREATE TABLE other (x INTEGER);")
            .unwrap();

        let (records, warnings) = parse_sqlite_db(&db_path).unwrap();
        assert!(records.is_empty());
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("message"));
    }

    #[test]
    fn schema_without_time_column_still_parses() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("minimal.db");
        create_mock_db_with_schema(&db_path, false, None);

        let (records, warnings) = parse_sqlite_db(&db_path).unwrap();
        // The no-timestamp row cannot be dated without the DB column.
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].provider_id, "anthropic");
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("Skipped 2"));
    }

    #[test]
    fn extra_columns_do_not_break_parsing() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("extra.db");
        create_mock_db_with_schema(&db_path, true, Some("extra_col TEXT"));

        let (records, _) = parse_sqlite_db(&db_path).unwrap();
        assert_eq!(records.len(), 2);
    }

    #[test]
    fn database_is_opened_read_only() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("ro.db");
        create_mock_db_for_test(&db_path);

        let conn = Connection::open_with_flags(
            &db_path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .unwrap();
        let write_result = conn.execute("CREATE TABLE probe (x INTEGER)", []);
        assert!(write_result.is_err(), "write must fail in read-only mode");
    }

    #[test]
    fn missing_file_returns_error() {
        let result = parse_sqlite_db(Path::new("/nonexistent/tokentray-test/missing.db"));
        assert!(result.is_err());
    }

    #[test]
    fn parses_v2_session_message_table() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("v2.db");
        create_mock_v2_db_for_test(&db_path);

        let (records, warnings) = parse_sqlite_db(&db_path).unwrap();
        assert!(warnings.is_empty());
        // The user row is skipped via the type column.
        assert_eq!(records.len(), 2);

        // No `role` in the payload: identified by type = 'assistant'.
        let v2 = records
            .iter()
            .find(|r| r.provider_id == "anthropic")
            .unwrap();
        assert_eq!(v2.model_id, "claude-sonnet-4");
        assert_eq!(v2.date, timestamp_to_date(1_775_126_346_000).unwrap());
        // firstToken 1500 ms after created; 150 generated tokens over a
        // 2000 ms streaming window -> 75 tps.
        assert!((v2.ttft_ms.unwrap() - 1500.0).abs() < 1e-9);
        assert!((v2.tps.unwrap() - 75.0).abs() < 1e-9);
        assert_eq!(v2.tps_gen_tokens, Some(150));
        assert_eq!(v2.tps_duration_ms, Some(2000));

        // Explicit role still works; missing perf fields yield None.
        let with_role = records.iter().find(|r| r.provider_id == "openai").unwrap();
        assert_eq!(with_role.model_id, "gpt-5");
        assert_eq!(with_role.ttft_ms, None);
        assert_eq!(with_role.tps, None);
        assert_eq!(with_role.tps_gen_tokens, None);
        assert_eq!(with_role.tps_duration_ms, None);
    }

    fn add_v2_table_with_row(db_path: &Path, provider: &str, model: &str) {
        use rusqlite::params;
        use serde_json::json;

        let conn = Connection::open(db_path).unwrap();
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS session_message (
                id TEXT PRIMARY KEY,
                session_id TEXT NOT NULL,
                type TEXT NOT NULL,
                seq INTEGER NOT NULL,
                time_created INTEGER NOT NULL,
                time_updated INTEGER NOT NULL,
                data TEXT NOT NULL
            );",
        )
        .unwrap();
        let ts = 1_775_126_346_000i64;
        let payload = json!({
            "time": { "created": ts },
            "model": { "id": model, "providerID": provider },
            "tokens": { "input": 5 }
        });
        conn.execute(
            "INSERT INTO session_message (id, session_id, type, seq, time_created, time_updated, data)
             VALUES (?1, ?2, 'assistant', 1, ?3, ?3, ?4)",
            params!["v2_row", "ses_v2", ts, payload.to_string()],
        )
        .unwrap();
    }

    #[test]
    fn prefers_session_message_over_message() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("both.db");
        // v1 `message` table with two assistant rows...
        create_mock_db_for_test(&db_path);
        // ...plus a v2 `session_message` table with one assistant row.
        add_v2_table_with_row(&db_path, "v2-provider", "v2-model");

        let (records, warnings) = parse_sqlite_db(&db_path).unwrap();
        assert!(warnings.is_empty());
        // Only the session_message row is read.
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].provider_id, "v2-provider");
        assert_eq!(records[0].model_id, "v2-model");
    }

    #[test]
    fn falls_back_to_message_table() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("v1.db");
        create_mock_db_for_test(&db_path);

        let (records, _) = parse_sqlite_db(&db_path).unwrap();
        assert_eq!(records.len(), 2);
        assert!(records.iter().all(|r| r.provider_id != "v2-provider"));
    }
}
