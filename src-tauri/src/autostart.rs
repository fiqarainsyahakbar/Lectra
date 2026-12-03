use crate::error::AppError;

#[cfg(target_os = "windows")]
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(target_os = "windows")]
const APP_RUN_NAME: &str = "Lectra";

pub fn is_minimized_launch() -> bool {
    std::env::args().any(|arg| arg == "--minimized" || arg == "--background")
}

/// Registers or removes Lectra in Windows user startup (`HKCU\...\Run`)
/// launching silently with `--minimized` so reminders run in the background on boot.
pub fn sync_autostart(enabled: bool) -> Result<(), AppError> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        if enabled {
            let exe = std::env::current_exe()?;
            let command_val = format!("\"{}\" --minimized", exe.display());
            let output = std::process::Command::new("reg")
                .args([
                    "add",
                    RUN_KEY,
                    "/v",
                    APP_RUN_NAME,
                    "/t",
                    "REG_SZ",
                    "/d",
                    &command_val,
                    "/f",
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .output()?;

            if !output.status.success() {
                let err_msg = String::from_utf8_lossy(&output.stderr);
                return Err(AppError::Internal(format!(
                    "Gagal mengatur startup Windows: {err_msg}"
                )));
            }
        } else {
            let _ = std::process::Command::new("reg")
                .args(["delete", RUN_KEY, "/v", APP_RUN_NAME, "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        }
    }

    #[cfg(not(target_os = "windows"))]
    let _ = enabled;

    Ok(())
}
