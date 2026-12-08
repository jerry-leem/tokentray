//! Remote changelog fetching with a bundled fallback.
//!
//! Fetches `CHANGELOG.json` from the repository over HTTPS (through the same
//! proxy resolution as the updater) and falls back to the copy bundled at
//! compile time when the request, HTTP status, or JSON parsing fails.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::proxy;

/// URL of the changelog document served from the repository.
pub const CHANGELOG_URL: &str =
    "https://raw.githubusercontent.com/jerry-leem/tokentray/main/CHANGELOG.json";

/// Changelog document compiled into the binary, used when fetching fails.
const BUNDLED_CHANGELOG_JSON: &str = include_str!("../../CHANGELOG.json");

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LocalizedText {
    pub ko: String,
    pub en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChangelogEntry {
    #[serde(rename = "type")]
    pub change_type: String,
    pub ko: String,
    pub en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChangelogRelease {
    pub version: String,
    pub date: String,
    pub summary: LocalizedText,
    pub changes: Vec<ChangelogEntry>,
}

/// Shape of the remote and bundled `CHANGELOG.json` files.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChangelogDocument {
    pub releases: Vec<ChangelogRelease>,
}

/// Response returned to the frontend: releases plus where they came from and
/// why the remote source was skipped, if it was.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChangelogResponse {
    pub releases: Vec<ChangelogRelease>,
    pub source: String,
    pub error: Option<String>,
}

/// Parses the compile-time bundled changelog. Only fails if the bundled file
/// itself is corrupted, which `bundled_changelog_parses_successfully` guards.
pub fn parse_bundled_changelog() -> Result<Vec<ChangelogRelease>, String> {
    serde_json::from_str::<ChangelogDocument>(BUNDLED_CHANGELOG_JSON)
        .map(|doc| doc.releases)
        .map_err(|e| format!("Failed to parse bundled changelog: {e}"))
}

/// Returns the bundled changelog with `source: "bundled"` and the reason the
/// remote source failed, so the frontend can show both.
pub fn fallback_to_bundled(reason: String) -> Result<ChangelogResponse, String> {
    Ok(ChangelogResponse {
        releases: parse_bundled_changelog()?,
        source: "bundled".to_string(),
        error: Some(reason),
    })
}

/// Fetches the changelog remotely, applying the updater's proxy resolution
/// (manual setting, environment, OS system proxy). Any remote failure falls
/// back to the bundled copy; `Err` only when the bundled copy is unusable.
pub async fn fetch_changelog(manual_proxy: Option<String>) -> Result<ChangelogResponse, String> {
    match fetch_remote_changelog(manual_proxy).await {
        Ok(doc) => Ok(ChangelogResponse {
            releases: doc.releases,
            source: "remote".to_string(),
            error: None,
        }),
        Err(reason) => fallback_to_bundled(reason),
    }
}

fn build_http_client(proxy_url: Option<&str>) -> Result<reqwest::Client, String> {
    // Ensure a rustls CryptoProvider is installed when reqwest uses `rustls-no-provider`.
    // `tauri-plugin-updater` already pulls in `rustls` with the `ring` feature.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();

    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent(concat!("TokenTray/", env!("CARGO_PKG_VERSION")));
    if let Some(url) = proxy_url {
        builder = builder
            .proxy(reqwest::Proxy::all(url).map_err(|e| format!("Invalid proxy URL {url}: {e}"))?);
    }
    builder
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {e}"))
}

async fn fetch_remote_changelog(manual_proxy: Option<String>) -> Result<ChangelogDocument, String> {
    let proxy_url = tauri::async_runtime::spawn_blocking(move || {
        proxy::resolve_update_proxy(manual_proxy.as_deref(), CHANGELOG_URL)
    })
    .await
    .map_err(|e| format!("Failed to resolve changelog proxy: {e}"))?;

    let client = build_http_client(proxy_url.as_deref())?;

    let response = client
        .get(CHANGELOG_URL)
        .send()
        .await
        .map_err(|e| format!("Changelog request failed: {e}"))?;
    let response = response
        .error_for_status()
        .map_err(|e| format!("Changelog request failed: {e}"))?;
    let text = response
        .text()
        .await
        .map_err(|e| format!("Failed to read changelog response: {e}"))?;
    serde_json::from_str::<ChangelogDocument>(&text)
        .map_err(|e| format!("Failed to parse changelog JSON: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn bundled_changelog_parses_successfully() {
        let releases = parse_bundled_changelog().unwrap();
        assert!(!releases.is_empty());
        for release in &releases {
            assert!(!release.version.is_empty());
            assert!(!release.date.is_empty());
            assert!(!release.summary.ko.is_empty());
            assert!(!release.summary.en.is_empty());
            assert!(!release.changes.is_empty());
            for change in &release.changes {
                assert!(!change.change_type.is_empty());
                assert!(!change.ko.is_empty());
                assert!(!change.en.is_empty());
            }
        }
    }

    #[test]
    fn changelog_entry_serializes_type_field() {
        let entry = ChangelogEntry {
            change_type: "added".to_string(),
            ko: "추가".to_string(),
            en: "Added".to_string(),
        };
        let json = serde_json::to_value(&entry).unwrap();
        assert_eq!(json.get("type").and_then(Value::as_str), Some("added"));
        assert!(json.get("changeType").is_none());
    }

    #[test]
    fn fallback_to_bundled_returns_bundled_source_and_error() {
        let response = fallback_to_bundled("network down".to_string()).unwrap();
        assert_eq!(response.source, "bundled");
        assert_eq!(response.error.as_deref(), Some("network down"));
        assert_eq!(response.releases, parse_bundled_changelog().unwrap());
    }

    #[test]
    fn http_client_builds_with_tls() {
        let client = build_http_client(None);
        assert!(
            client.is_ok(),
            "failed to build reqwest client: {:?}",
            client.err()
        );
    }
}
