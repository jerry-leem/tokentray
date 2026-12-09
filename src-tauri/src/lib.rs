mod excel;
mod tray;

pub mod changelog;
pub mod models;
pub mod parser;
pub mod proxy;
pub mod settings;

use tauri::WindowEvent;

#[tauri::command]
fn get_analytics(
    app: tauri::AppHandle,
    filter: models::AnalyticsFilter,
    custom_path: Option<String>,
) -> Result<models::AnalyticsReport, String> {
    // Explicit argument wins; otherwise fall back to the saved setting.
    let effective_custom_path = match custom_path {
        Some(path) if !path.trim().is_empty() => Some(path.trim().to_string()),
        _ => settings::load_settings(&app)
            .ok()
            .and_then(|saved| saved.custom_path),
    };
    parser::load_analytics(effective_custom_path.as_deref(), &filter)
}

#[tauri::command]
fn get_settings(app: tauri::AppHandle) -> Result<settings::AppSettings, String> {
    settings::load_settings(&app)
}

#[tauri::command]
fn save_settings(
    app: tauri::AppHandle,
    settings: settings::AppSettings,
) -> Result<settings::AppSettings, String> {
    let saved = settings::save_settings(&app, &settings)?;
    app.set_theme(Some(saved.theme.unwrap_or(tauri::Theme::Dark)));
    Ok(saved)
}

#[tauri::command]
fn set_tray_language(app: tauri::AppHandle, language: String) -> Result<String, String> {
    tray::update_tray_language(&app, &language)
}

#[tauri::command]
async fn resolve_update_proxy(
    app: tauri::AppHandle,
    proxy_override: Option<String>,
) -> Result<Option<String>, String> {
    let manual_proxy = match proxy_override {
        Some(val) if !val.trim().is_empty() => Some(val),
        _ => settings::load_settings(&app)
            .ok()
            .and_then(|saved| saved.proxy_url),
    };
    tauri::async_runtime::spawn_blocking(move || {
        proxy::resolve_update_proxy(manual_proxy.as_deref(), proxy::UPDATE_CHECK_URL)
    })
    .await
    .map_err(|e| format!("Failed to resolve update proxy: {e}"))
}

#[tauri::command]
async fn get_changelog(app: tauri::AppHandle) -> Result<changelog::ChangelogResponse, String> {
    let manual_proxy = settings::load_settings(&app)
        .ok()
        .and_then(|saved| saved.proxy_url);
    changelog::fetch_changelog(manual_proxy).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut context = tauri::generate_context!();
    if cfg!(target_os = "macos") {
        if let Some(main) = context
            .config_mut()
            .app
            .windows
            .iter_mut()
            .find(|w| w.label == "main")
        {
            main.visible = false;
        }
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            let saved = settings::load_settings(app.handle()).unwrap_or_default();
            app.set_theme(Some(saved.theme.unwrap_or(tauri::Theme::Dark)));
            tray::setup_tray(app.handle(), saved.language.as_deref().unwrap_or("en"))?;
            Ok(())
        })
        .on_window_event(|window, event| {
            // Hide to tray instead of exiting when the main window is closed.
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            excel::export_excel,
            get_analytics,
            get_settings,
            save_settings,
            set_tray_language,
            resolve_update_proxy,
            get_changelog
        ])
        .run(context)
        .expect("error while running tauri application");
}
