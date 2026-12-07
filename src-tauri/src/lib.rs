mod tray;

pub mod models;
pub mod parser;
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
    settings::save_settings(&app, &settings)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            tray::setup_tray(app.handle())?;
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
            get_analytics,
            get_settings,
            save_settings
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
