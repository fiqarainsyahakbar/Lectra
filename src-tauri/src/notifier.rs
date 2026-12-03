use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt;

use crate::error::AppError;
use crate::tray;

#[cfg(target_os = "windows")]
const APP_AUMID: &str = "com.lectra.app";

#[cfg(target_os = "windows")]
const EMBEDDED_ICON: &[u8] = include_bytes!("../icons/128x128.png");

#[cfg(target_os = "windows")]
fn icon_file_path(app: &AppHandle) -> Option<std::path::PathBuf> {
    use tauri::Manager;
    let dir = app.path().app_data_dir().ok()?;
    Some(dir.join("lectra-icon.png"))
}

/// Ensures Windows 10/11 has an AppUserModelId entry for Lectra so native
/// Toast notifications render under the "Lectra" name and icon in Action Center.
pub fn init_device_notifications(app: &AppHandle) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        if let Some(icon_path) = icon_file_path(app) {
            if let Some(parent) = icon_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if !icon_path.exists() {
                let _ = std::fs::write(&icon_path, EMBEDDED_ICON);
            }

            let reg_key = format!("HKCU\\Software\\Classes\\AppUserModelId\\{APP_AUMID}");
            let _ = std::process::Command::new("reg")
                .args(["add", &reg_key, "/v", "DisplayName", "/t", "REG_SZ", "/d", "Lectra", "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .output();

            let icon_str = icon_path.to_string_lossy().to_string();
            let _ = std::process::Command::new("reg")
                .args(["add", &reg_key, "/v", "IconUri", "/t", "REG_SZ", "/d", &icon_str, "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        }
    }

    let handle = app.clone();
    let _ = app.notification().on_action(move |_| {
        tray::show_main_window(&handle);
    });
}

/// Dispatches an OS-native notification with click-to-open integration.
pub fn send_device_notification(app: &AppHandle, title: &str, body: &str) -> Result<(), AppError> {
    #[cfg(target_os = "windows")]
    {
        use tauri_winrt_notification::{Duration, IconCrop, Sound, Toast};

        let mut toast = Toast::new(APP_AUMID)
            .title(title)
            .text1(body)
            .sound(Some(Sound::Reminder))
            .duration(Duration::Short);

        if let Some(icon_path) = icon_file_path(app) {
            if icon_path.exists() {
                toast = toast.icon(&icon_path, IconCrop::Square, "Lectra");
            }
        }

        let handle = app.clone();
        toast = toast.on_activated(move |_| {
            tray::show_main_window(&handle);
            Ok(())
        });

        if toast.show().is_ok() {
            return Ok(());
        }
    }

    app.notification()
        .builder()
        .title(title)
        .body(body)
        .sound("Default")
        .show()
        .map_err(|e| AppError::Notification(e.to_string()))?;

    Ok(())
}
