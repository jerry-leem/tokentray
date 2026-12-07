use tauri::{
    image::Image,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager,
};

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let open_item = MenuItem::with_id(app, "open", "Open TokenTray", true, None::<&str>)?;
    let refresh_item = MenuItem::with_id(app, "refresh", "Refresh Data", true, None::<&str>)?;
    let settings_item = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
    let language_item = MenuItem::with_id(app, "language", "Language", true, None::<&str>)?;
    let check_updates_item = MenuItem::with_id(
        app,
        "check_updates",
        "Check for Updates",
        true,
        None::<&str>,
    )?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &open_item,
            &refresh_item,
            &settings_item,
            &language_item,
            &check_updates_item,
            &separator,
            &quit_item,
        ],
    )?;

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

fn handle_menu_event(app: &AppHandle, event: MenuEvent) {
    match event.id().as_ref() {
        "open" => show_main_window(app),
        "refresh" => emit_to_main(app, "tray-refresh"),
        "settings" => {
            show_main_window(app);
            emit_to_main(app, "tray-open-settings");
        }
        "language" => {
            show_main_window(app);
            emit_to_main(app, "tray-open-settings");
        }
        "check_updates" => emit_to_main(app, "tray-check-updates"),
        "quit" => app.exit(0),
        _ => {}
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
