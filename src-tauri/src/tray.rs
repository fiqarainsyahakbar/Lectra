use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};

use crate::error::AppError;

pub const MENU_SHOW_ID: &str = "tray_show";
pub const MENU_HIDE_ID: &str = "tray_hide";
pub const MENU_QUIT_ID: &str = "tray_quit";

pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub fn hide_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

pub fn toggle_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        match window.is_visible() {
            Ok(true) => {
                let _ = window.hide();
            }
            _ => show_main_window(app),
        }
    }
}

pub fn setup_tray(app: &AppHandle) -> Result<(), AppError> {
    let show_item = MenuItem::with_id(app, MENU_SHOW_ID, "Buka Lectra", true, None::<&str>)
        .map_err(|e| AppError::Internal(e.to_string()))?;
    let hide_item = MenuItem::with_id(app, MENU_HIDE_ID, "Sembunyikan", true, None::<&str>)
        .map_err(|e| AppError::Internal(e.to_string()))?;
    let quit_item = MenuItem::with_id(app, MENU_QUIT_ID, "Keluar", true, None::<&str>)
        .map_err(|e| AppError::Internal(e.to_string()))?;

    let menu = Menu::with_items(app, &[&show_item, &hide_item, &quit_item])
        .map_err(|e| AppError::Internal(e.to_string()))?;

    let mut builder = TrayIconBuilder::with_id("lectra-tray")
        .menu(&menu)
        .tooltip("Lectra — Jadwal Kuliah & Tugas")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            MENU_SHOW_ID => show_main_window(app),
            MENU_HIDE_ID => hide_main_window(app),
            MENU_QUIT_ID => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder
        .build(app)
        .map_err(|e| AppError::Internal(e.to_string()))?;

    Ok(())
}
