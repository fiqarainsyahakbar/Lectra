pub mod autostart;
pub mod commands;
pub mod db;
pub mod error;
pub mod gpa;
pub mod models;
pub mod notifier;
pub mod scheduler;
pub mod tray;

use std::io::Write;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

use tauri::{Manager, WindowEvent};

use crate::commands::AppState;

fn log_step(msg: &str) {
    println!("[Lectra] {msg}");
    let _ = std::io::stdout().flush();
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    log_step("1/8 Before tauri::Builder::default()");

    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            log_step("2/8 Entering .setup()");

            let app_data_dir = app.path().app_data_dir().map_err(|e| {
                eprintln!("[Lectra setup] Failed to resolve app_data_dir: {e}");
                Box::new(e) as Box<dyn std::error::Error>
            })?;
            let db_path = app_data_dir.join("lectra.db");

            log_step(&format!(
                "3/8 Before SQLite connect & migrate ({})",
                db_path.display()
            ));

            let (pool, settings) = tauri::async_runtime::block_on(async {
                tokio::time::timeout(Duration::from_secs(10), async {
                    let pool = db::init_db(&db_path).await?;
                    let settings = db::get_settings(&pool).await?;
                    Ok::<_, crate::error::AppError>((pool, settings))
                })
                .await
                .map_err(|_| {
                    crate::error::AppError::Internal(
                        "SQLite initialization timed out after 10 seconds".to_string(),
                    )
                })?
            })
            .map_err(|e| {
                eprintln!(
                    "[Lectra setup] Database initialization failed ({}): {e}",
                    db_path.display()
                );
                Box::new(e) as Box<dyn std::error::Error>
            })?;

            log_step("4/8 After SQLite connect & migrate");

            let minimize_to_tray = Arc::new(AtomicBool::new(settings.minimize_to_tray));
            let state = AppState {
                pool: pool.clone(),
                minimize_to_tray: minimize_to_tray.clone(),
            };
            app.manage(state);

            log_step("5/8 Before tray::setup_tray()");
            if let Err(e) = tray::setup_tray(app.handle()) {
                eprintln!("[Lectra setup] System tray initialization failed: {e}");
                return Err(Box::new(e));
            }
            log_step("6/8 After tray::setup_tray()");

            notifier::init_device_notifications(app.handle());
            if let Err(err) = autostart::sync_autostart(settings.start_on_boot) {
                eprintln!("[Lectra setup] Autostart registration warning: {err}");
            }
            scheduler::spawn_scheduler(app.handle().clone(), pool);

            let launched_minimized = autostart::is_minimized_launch();
            log_step("7/8 Before main window visibility check");
            if launched_minimized {
                log_step("8/8 Launched with --minimized; staying hidden in system tray");
            } else {
                if let Some(window) = app.get_webview_window("main") {
                    if let Err(e) = window.unminimize() {
                        eprintln!("[Lectra setup] window.unminimize() warning: {e}");
                    }
                    if let Err(e) = window.show() {
                        eprintln!("[Lectra setup] window.show() warning: {e}");
                    }
                    if let Err(e) = window.set_focus() {
                        eprintln!("[Lectra setup] window.set_focus() warning: {e}");
                    }
                } else {
                    eprintln!("[Lectra setup] Main webview window 'main' not found");
                }
                log_step("8/8 After main window show() & set_focus()");
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                // Always keep Lectra alive in system tray when window is closed;
                // user exits explicitly via Tray -> Keluar or Pengaturan -> Matikan Aplikasi.
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_courses,
            commands::create_course,
            commands::update_course,
            commands::update_course_grade,
            commands::delete_course,
            commands::get_tasks,
            commands::create_task,
            commands::update_task,
            commands::update_task_status,
            commands::delete_task,
            commands::calculate_gpa,
            commands::get_grade_scales,
            commands::update_grade_scales,
            commands::reset_grade_scales,
            commands::get_settings,
            commands::update_settings,
            commands::send_test_notification,
            commands::seed_demo_data,
            commands::shutdown_app,
        ])
        .run(tauri::generate_context!())
        .unwrap_or_else(|err| {
            eprintln!("Fatal Tauri error while running Lectra: {err}");
            std::process::exit(1);
        });
}
