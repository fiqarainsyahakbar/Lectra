use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use lectra_shared::{
    AppSettings, Course, CourseInput, GpaSummary, GradeOverride, GradeScaleEntry, Task, TaskInput,
    TaskStatus,
};
use sqlx::SqlitePool;
use tauri::{AppHandle, State};

use crate::autostart;
use crate::db;
use crate::error::AppError;
use crate::gpa;
use crate::notifier;

pub struct AppState {
    pub pool: SqlitePool,
    pub minimize_to_tray: Arc<AtomicBool>,
}

#[tauri::command]
pub async fn get_courses(state: State<'_, AppState>) -> Result<Vec<Course>, AppError> {
    db::list_courses(&state.pool).await
}

#[tauri::command]
pub async fn create_course(
    state: State<'_, AppState>,
    input: CourseInput,
) -> Result<Course, AppError> {
    db::create_course(&state.pool, &input).await
}

#[tauri::command]
pub async fn update_course(
    state: State<'_, AppState>,
    id: i64,
    input: CourseInput,
) -> Result<Course, AppError> {
    db::update_course(&state.pool, id, &input).await
}

#[tauri::command]
pub async fn update_course_grade(
    state: State<'_, AppState>,
    id: i64,
    grade: Option<String>,
) -> Result<Course, AppError> {
    db::update_course_grade(&state.pool, id, grade).await
}

#[tauri::command]
pub async fn delete_course(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    db::delete_course(&state.pool, id).await
}

#[tauri::command]
pub async fn get_tasks(state: State<'_, AppState>) -> Result<Vec<Task>, AppError> {
    db::list_tasks(&state.pool).await
}

#[tauri::command]
pub async fn create_task(state: State<'_, AppState>, input: TaskInput) -> Result<Task, AppError> {
    db::create_task(&state.pool, &input).await
}

#[tauri::command]
pub async fn update_task(
    state: State<'_, AppState>,
    id: i64,
    input: TaskInput,
) -> Result<Task, AppError> {
    db::update_task(&state.pool, id, &input).await
}

#[tauri::command]
pub async fn update_task_status(
    state: State<'_, AppState>,
    id: i64,
    status: TaskStatus,
) -> Result<Task, AppError> {
    db::update_task_status(&state.pool, id, status).await
}

#[tauri::command]
pub async fn delete_task(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    db::delete_task(&state.pool, id).await
}

#[tauri::command]
pub async fn calculate_gpa(
    state: State<'_, AppState>,
    semester: Option<i64>,
    overrides: Option<Vec<GradeOverride>>,
) -> Result<GpaSummary, AppError> {
    let courses = db::list_courses(&state.pool).await?;
    let scales = db::list_grade_scales(&state.pool).await?;
    let override_slice = overrides.unwrap_or_default();
    gpa::calculate_gpa_with_scales(&courses, semester, &override_slice, &scales)
}

#[tauri::command]
pub async fn get_grade_scales(
    state: State<'_, AppState>,
) -> Result<Vec<GradeScaleEntry>, AppError> {
    db::list_grade_scales(&state.pool).await
}

#[tauri::command]
pub async fn update_grade_scales(
    state: State<'_, AppState>,
    entries: Vec<GradeScaleEntry>,
) -> Result<Vec<GradeScaleEntry>, AppError> {
    db::update_grade_scales(&state.pool, &entries).await
}

#[tauri::command]
pub async fn reset_grade_scales(
    state: State<'_, AppState>,
) -> Result<Vec<GradeScaleEntry>, AppError> {
    db::reset_grade_scales(&state.pool).await
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, AppError> {
    db::get_settings(&state.pool).await
}

#[tauri::command]
pub async fn update_settings(
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSettings, AppError> {
    let updated = db::update_settings(&state.pool, &settings).await?;
    state
        .minimize_to_tray
        .store(updated.minimize_to_tray, Ordering::Relaxed);
    if let Err(err) = autostart::sync_autostart(updated.start_on_boot) {
        eprintln!("[Lectra autostart] sync warning: {err}");
    }
    Ok(updated)
}

#[tauri::command]
pub fn shutdown_app(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
pub async fn send_test_notification(app: AppHandle) -> Result<(), AppError> {
    notifier::send_device_notification(
        &app,
        "Lectra — Pengingat Aktif",
        "Notifikasi perangkat berhasil terhubung. Pengingat kelas dan tugas berjalan di latar belakang.",
    )
}

#[tauri::command]
pub async fn seed_demo_data(state: State<'_, AppState>) -> Result<(), AppError> {
    db::seed_demo_data(&state.pool).await
}
