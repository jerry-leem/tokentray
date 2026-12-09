use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

/// Persisted local application settings, stored as JSON in the app
/// config directory (`settings.json`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    #[serde(default)]
    pub custom_path: Option<String>,
    #[serde(default)]
    pub agent_paths: std::collections::BTreeMap<crate::models::AgentId, String>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub proxy_url: Option<String>,
    #[serde(default)]
    pub theme: Option<tauri::Theme>,
}

/// Trim string options and treat empty/whitespace-only values as `None`.
fn normalize_option(value: Option<String>) -> Option<String> {
    value
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

impl AppSettings {
    /// Returns a copy with `custom_path`, `language`, and `proxy_url` trimmed;
    /// blank values become `None`.
    pub fn normalized(self) -> Self {
        Self {
            custom_path: normalize_option(self.custom_path),
            agent_paths: self
                .agent_paths
                .into_iter()
                .filter_map(|(id, path)| normalize_option(Some(path)).map(|p| (id, p)))
                .collect(),
            language: normalize_option(self.language),
            proxy_url: normalize_option(self.proxy_url),
            theme: self.theme,
        }
    }
}

/// Path of the settings file inside the app config directory.
pub fn settings_file_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("Failed to resolve app config dir: {e}"))?;
    Ok(dir.join("settings.json"))
}

/// Load settings from `path`. A missing file yields [`AppSettings::default`].
pub fn load_settings_from_path(path: &Path) -> Result<AppSettings, String> {
    if !path.exists() {
        return Ok(AppSettings::default());
    }
    let content =
        fs::read_to_string(path).map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
    let settings: AppSettings = serde_json::from_str(&content)
        .map_err(|e| format!("Failed to parse {}: {e}", path.display()))?;
    Ok(settings.normalized())
}

/// Normalize and persist `settings` to `path`, creating parent
/// directories as needed. Returns the stored (normalized) settings.
pub fn save_settings_to_path(path: &Path, settings: &AppSettings) -> Result<AppSettings, String> {
    let mut settings = settings.clone().normalized();
    if let Some(legacy) = settings.custom_path.take() {
        settings
            .agent_paths
            .entry(crate::models::AgentId::Opencode)
            .or_insert(legacy);
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
    }
    let json =
        serde_json::to_string_pretty(&settings).map_err(|e| format!("Failed to serialize: {e}"))?;
    fs::write(path, json).map_err(|e| format!("Failed to write {}: {e}", path.display()))?;
    Ok(settings)
}

/// Load settings from the app config directory.
pub fn load_settings(app: &AppHandle) -> Result<AppSettings, String> {
    load_settings_from_path(&settings_file_path(app)?)
}

/// Save settings to the app config directory.
pub fn save_settings(app: &AppHandle, settings: &AppSettings) -> Result<AppSettings, String> {
    save_settings_to_path(&settings_file_path(app)?, settings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn load_missing_file_returns_default() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let loaded = load_settings_from_path(&path).unwrap();
        assert_eq!(loaded, AppSettings::default());
    }

    #[test]
    fn round_trip_preserves_fields() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("nested").join("settings.json");
        let original = AppSettings {
            agent_paths: [
                (
                    crate::models::AgentId::Opencode,
                    "/Users/dev/.opencode".to_string(),
                ),
                (crate::models::AgentId::Claude, "/data/claude".to_string()),
            ]
            .into_iter()
            .collect(),
            custom_path: None,
            language: Some("ko".to_string()),
            proxy_url: Some("http://proxy.corp.local:8080".to_string()),
            theme: Some(tauri::Theme::Light),
        };
        let saved = save_settings_to_path(&path, &original).unwrap();
        assert_eq!(saved, original);
        let loaded = load_settings_from_path(&path).unwrap();
        assert_eq!(loaded, original);
    }

    #[test]
    fn save_creates_missing_parent_directories() {
        let dir = tempdir().unwrap();
        let path = dir
            .path()
            .join("a")
            .join("b")
            .join("c")
            .join("settings.json");
        let settings = AppSettings {
            agent_paths: Default::default(),
            custom_path: Some("/data".to_string()),
            language: None,
            proxy_url: None,
            theme: None,
        };
        let saved = save_settings_to_path(&path, &settings).unwrap();
        assert_eq!(
            saved
                .agent_paths
                .get(&crate::models::AgentId::Opencode)
                .map(String::as_str),
            Some("/data")
        );
        assert!(saved.custom_path.is_none());
        assert_eq!(load_settings_from_path(&path).unwrap(), saved);
    }

    #[test]
    fn blank_values_are_normalized_to_none() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(
            &path,
            r#"{"customPath": "   ", "language": "\t\n", "proxyUrl": "  "}"#,
        )
        .unwrap();
        let loaded = load_settings_from_path(&path).unwrap();
        assert_eq!(loaded, AppSettings::default());

        let normalized = AppSettings {
            agent_paths: Default::default(),
            custom_path: Some("".to_string()),
            language: Some("  ".to_string()),
            proxy_url: Some("\n".to_string()),
            theme: None,
        }
        .normalized();
        assert_eq!(normalized, AppSettings::default());
    }

    #[test]
    fn normalization_trims_values() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(
            &path,
            r#"{"customPath": "  /data/oc  ", "language": " ko ", "proxyUrl": "  http://10.0.0.1:8080  "}"#,
        )
        .unwrap();
        let loaded = load_settings_from_path(&path).unwrap();
        assert_eq!(loaded.custom_path.as_deref(), Some("/data/oc"));
        assert_eq!(loaded.language.as_deref(), Some("ko"));
        assert_eq!(loaded.proxy_url.as_deref(), Some("http://10.0.0.1:8080"));
    }

    #[test]
    fn invalid_json_returns_err() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, "{ not valid json").unwrap();
        assert!(load_settings_from_path(&path).is_err());
    }

    #[test]
    fn serialization_uses_camel_case() {
        let settings = AppSettings {
            agent_paths: Default::default(),
            custom_path: Some("/data".to_string()),
            language: Some("en".to_string()),
            proxy_url: Some("http://proxy:8080".to_string()),
            theme: Some(tauri::Theme::Dark),
        };
        let json = serde_json::to_string(&settings).unwrap();
        assert!(json.contains("\"customPath\""));
        assert!(json.contains("\"language\""));
        assert!(json.contains("\"proxyUrl\""));
        assert_eq!(serde_json::to_value(&settings).unwrap()["theme"], "dark");
        assert!(!json.contains("custom_path"));
        assert!(!json.contains("proxy_url"));

        // Older settings files without `proxyUrl` still deserialize cleanly.
        let parsed: AppSettings =
            serde_json::from_str(r#"{"customPath":"/x","language":"ko"}"#).unwrap();
        assert_eq!(parsed.custom_path.as_deref(), Some("/x"));
        assert_eq!(parsed.language.as_deref(), Some("ko"));
        assert_eq!(parsed.proxy_url, None);
        assert_eq!(parsed.theme, None);
    }
}
