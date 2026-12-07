use tauri::{
    image::Image,
    menu::{CheckMenuItem, IsMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager,
};

/// Localized tray menu labels for one language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrayLabels {
    pub open: &'static str,
    pub refresh: &'static str,
    pub settings: &'static str,
    pub language: &'static str,
    pub check_updates: &'static str,
    pub quit: &'static str,
}

/// Menu entry of the Language submenu: (menu id, language code, display name).
const LANGUAGE_OPTIONS: [(&str, &str, &str); 5] = [
    ("lang_ko", "ko", "한국어"),
    ("lang_en", "en", "English"),
    ("lang_ja", "ja", "日本語"),
    ("lang_zh-CN", "zh-CN", "简体中文"),
    ("lang_vi", "vi", "Tiếng Việt"),
];

/// Normalize a raw locale string to one of the five supported language
/// codes: `ko`, `en`, `ja`, `zh-CN`, `vi`. Unknown or empty values fall
/// back to `en`.
pub fn normalize_language(raw: &str) -> &'static str {
    let lowered = raw.trim().to_lowercase().replace('_', "-");
    let base = lowered.split('-').next().unwrap_or("");
    match base {
        "ko" => "ko",
        "ja" => "ja",
        "zh" => "zh-CN",
        "vi" => "vi",
        _ => "en",
    }
}

/// Tray menu labels for `lang`, falling back to English for unknown locales.
pub fn tray_labels(lang: &str) -> TrayLabels {
    match normalize_language(lang) {
        "ko" => TrayLabels {
            open: "TokenTray 열기",
            refresh: "데이터 새로고침",
            settings: "설정",
            language: "언어",
            check_updates: "업데이트 확인",
            quit: "종료",
        },
        "ja" => TrayLabels {
            open: "TokenTrayを開く",
            refresh: "データを更新",
            settings: "設定",
            language: "言語",
            check_updates: "アップデートを確認",
            quit: "終了",
        },
        "zh-CN" => TrayLabels {
            open: "打开 TokenTray",
            refresh: "刷新数据",
            settings: "设置",
            language: "语言",
            check_updates: "检查更新",
            quit: "退出",
        },
        "vi" => TrayLabels {
            open: "Mở TokenTray",
            refresh: "Làm mới dữ liệu",
            settings: "Cài đặt",
            language: "Ngôn ngữ",
            check_updates: "Kiểm tra cập nhật",
            quit: "Thoát",
        },
        _ => TrayLabels {
            open: "Open TokenTray",
            refresh: "Refresh Data",
            settings: "Settings",
            language: "Language",
            check_updates: "Check for Updates",
            quit: "Quit",
        },
    }
}

/// Language code behind a Language submenu item id, if any.
fn language_code_for_menu_id(id: &str) -> Option<&'static str> {
    LANGUAGE_OPTIONS
        .iter()
        .find(|(menu_id, _, _)| *menu_id == id)
        .map(|(_, code, _)| *code)
}

/// Build the full tray menu with labels in `lang` and a checkmark on the
/// currently selected language.
fn build_tray_menu(app: &AppHandle, lang: &str) -> tauri::Result<Menu<tauri::Wry>> {
    let current = normalize_language(lang);
    let labels = tray_labels(current);

    let open_item = MenuItem::with_id(app, "open", labels.open, true, None::<&str>)?;
    let refresh_item = MenuItem::with_id(app, "refresh", labels.refresh, true, None::<&str>)?;
    let settings_item = MenuItem::with_id(app, "settings", labels.settings, true, None::<&str>)?;

    let mut lang_items: Vec<CheckMenuItem<tauri::Wry>> = Vec::new();
    for (id, code, name) in LANGUAGE_OPTIONS {
        lang_items.push(CheckMenuItem::with_id(
            app,
            id,
            name,
            true,
            code == current,
            None::<&str>,
        )?);
    }
    let lang_refs: Vec<&dyn IsMenuItem<tauri::Wry>> = lang_items
        .iter()
        .map(|item| item as &dyn IsMenuItem<tauri::Wry>)
        .collect();
    let language_menu =
        Submenu::with_id_and_items(app, "language", labels.language, true, &lang_refs)?;

    let check_updates_item = MenuItem::with_id(
        app,
        "check_updates",
        labels.check_updates,
        true,
        None::<&str>,
    )?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", labels.quit, true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &open_item,
            &refresh_item,
            &settings_item,
            &language_menu,
            &check_updates_item,
            &separator,
            &quit_item,
        ],
    )?;
    Ok(menu)
}

pub fn setup_tray(app: &AppHandle, initial_lang: &str) -> tauri::Result<()> {
    let menu = build_tray_menu(app, initial_lang)?;

    let icon = Image::from_bytes(include_bytes!("../icons/tray-icon.png"))?;

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .icon(icon)
        .tooltip("TokenTray")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(handle_menu_event)
        .on_tray_icon_event(handle_tray_icon_event);

    // Render the tray icon as a monochrome template on macOS menu bars.
    #[cfg(target_os = "macos")]
    {
        let template = Image::from_bytes(include_bytes!("../icons/tray-icon.png"))?;
        builder = builder.icon_templated(template);
    }

    builder.build(app)?;
    Ok(())
}

/// Rebuild the tray menu in `language` and return the normalized code.
pub fn update_tray_language(app: &AppHandle, language: &str) -> Result<String, String> {
    let normalized = normalize_language(language);
    let menu =
        build_tray_menu(app, normalized).map_err(|e| format!("Failed to build tray menu: {e}"))?;
    if let Some(tray) = app.tray_by_id("main-tray") {
        tray.set_menu(Some(menu))
            .map_err(|e| format!("Failed to update tray menu: {e}"))?;
    }
    Ok(normalized.to_string())
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn emit_to_main(app: &AppHandle, event: &str) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.emit(event, ());
    }
}

/// Persist `code` as the language setting and refresh the tray UI and
/// main window so both sides stay in sync.
fn select_language(app: &AppHandle, code: &str) {
    let mut updated = crate::settings::load_settings(app).unwrap_or_default();
    updated.language = Some(code.to_string());
    let _ = crate::settings::save_settings(app, &updated);
    let _ = update_tray_language(app, code);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.emit("tray-language-changed", code);
    }
}

fn handle_menu_event(app: &AppHandle, event: MenuEvent) {
    match event.id().as_ref() {
        "open" => show_main_window(app),
        "refresh" => emit_to_main(app, "tray-refresh"),
        "settings" => {
            show_main_window(app);
            emit_to_main(app, "tray-open-settings");
        }
        "check_updates" => {
            show_main_window(app);
            emit_to_main(app, "tray-check-updates");
        }
        "quit" => app.exit(0),
        id => {
            if let Some(code) = language_code_for_menu_id(id) {
                select_language(app, code);
            }
        }
    }
}

fn handle_tray_icon_event(tray: &tauri::tray::TrayIcon, event: TrayIconEvent) {
    // Left click toggles the window; right click opens the context menu.
    if let TrayIconEvent::Click {
        button: MouseButton::Left,
        button_state: MouseButtonState::Up,
        ..
    } = event
    {
        let app = tray.app_handle();
        let visible = app
            .get_webview_window("main")
            .and_then(|window| window.is_visible().ok())
            .unwrap_or(false);
        if visible {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.hide();
            }
        } else {
            show_main_window(app);
            emit_to_main(app, "tray-refresh");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_korean_variants() {
        for raw in ["ko", "ko-KR", "ko_KR", " KO ", "ko-KR-u-co-pyun"] {
            assert_eq!(normalize_language(raw), "ko", "input: {raw}");
        }
    }

    #[test]
    fn normalize_english_variants() {
        for raw in ["en", "en-US", "en_GB", "EN"] {
            assert_eq!(normalize_language(raw), "en", "input: {raw}");
        }
    }

    #[test]
    fn normalize_japanese_variants() {
        for raw in ["ja", "ja-JP", "ja_JP"] {
            assert_eq!(normalize_language(raw), "ja", "input: {raw}");
        }
    }

    #[test]
    fn normalize_chinese_variants() {
        for raw in ["zh", "zh-CN", "zh-Hans", "zh_CN", "zh-SG", "zh-TW"] {
            assert_eq!(normalize_language(raw), "zh-CN", "input: {raw}");
        }
    }

    #[test]
    fn normalize_vietnamese_variants() {
        for raw in ["vi", "vi-VN", "vi_VN"] {
            assert_eq!(normalize_language(raw), "vi", "input: {raw}");
        }
    }

    #[test]
    fn normalize_unknown_falls_back_to_english() {
        for raw in ["", "   ", "fr", "de-DE", "xx", "korean"] {
            assert_eq!(normalize_language(raw), "en", "input: {raw}");
        }
    }

    #[test]
    fn tray_labels_have_expected_translations() {
        let expected: [(&str, [&str; 6]); 5] = [
            (
                "en",
                [
                    "Open TokenTray",
                    "Refresh Data",
                    "Settings",
                    "Language",
                    "Check for Updates",
                    "Quit",
                ],
            ),
            (
                "ko",
                [
                    "TokenTray 열기",
                    "데이터 새로고침",
                    "설정",
                    "언어",
                    "업데이트 확인",
                    "종료",
                ],
            ),
            (
                "ja",
                [
                    "TokenTrayを開く",
                    "データを更新",
                    "設定",
                    "言語",
                    "アップデートを確認",
                    "終了",
                ],
            ),
            (
                "zh-CN",
                [
                    "打开 TokenTray",
                    "刷新数据",
                    "设置",
                    "语言",
                    "检查更新",
                    "退出",
                ],
            ),
            (
                "vi",
                [
                    "Mở TokenTray",
                    "Làm mới dữ liệu",
                    "Cài đặt",
                    "Ngôn ngữ",
                    "Kiểm tra cập nhật",
                    "Thoát",
                ],
            ),
        ];
        for (lang, labels) in expected {
            let actual = tray_labels(lang);
            let fields = [
                actual.open,
                actual.refresh,
                actual.settings,
                actual.language,
                actual.check_updates,
                actual.quit,
            ];
            assert_eq!(fields, labels, "language: {lang}");
        }
    }

    #[test]
    fn tray_labels_are_non_empty_for_every_language() {
        for (_, code, _) in LANGUAGE_OPTIONS {
            let labels = tray_labels(code);
            let fields = [
                labels.open,
                labels.refresh,
                labels.settings,
                labels.language,
                labels.check_updates,
                labels.quit,
            ];
            for field in fields {
                assert!(!field.is_empty(), "empty label for {code}");
            }
        }
    }

    #[test]
    fn tray_labels_fall_back_to_english_for_unsupported_locales() {
        let english = tray_labels("en");
        for raw in ["", "fr", "de-DE", "pt-BR"] {
            assert_eq!(tray_labels(raw), english, "input: {raw}");
        }
    }

    #[test]
    fn tray_labels_accept_regional_variants() {
        assert_eq!(tray_labels("ko-KR"), tray_labels("ko"));
        assert_eq!(tray_labels("ja_JP"), tray_labels("ja"));
        assert_eq!(tray_labels("zh-Hans-CN"), tray_labels("zh-CN"));
        assert_eq!(tray_labels("vi-VN"), tray_labels("vi"));
    }

    #[test]
    fn language_menu_ids_map_to_language_codes() {
        assert_eq!(language_code_for_menu_id("lang_ko"), Some("ko"));
        assert_eq!(language_code_for_menu_id("lang_en"), Some("en"));
        assert_eq!(language_code_for_menu_id("lang_ja"), Some("ja"));
        assert_eq!(language_code_for_menu_id("lang_zh-CN"), Some("zh-CN"));
        assert_eq!(language_code_for_menu_id("lang_vi"), Some("vi"));
        assert_eq!(language_code_for_menu_id("language"), None);
        assert_eq!(language_code_for_menu_id("open"), None);
        assert_eq!(language_code_for_menu_id(""), None);
    }

    #[test]
    fn language_option_codes_are_all_supported() {
        assert_eq!(LANGUAGE_OPTIONS.len(), 5);
        for (_, code, _) in LANGUAGE_OPTIONS {
            assert_eq!(normalize_language(code), code, "code: {code}");
        }
    }
}
