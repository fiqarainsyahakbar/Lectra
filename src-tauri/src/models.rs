pub use lectra_shared::{
    default_grade_scales, AppSettings, Course, CourseInput, GpaSummary, GradeOverride,
    GradeScaleEntry, SemesterGpa, Task, TaskInput, TaskPriority, TaskStatus,
};

use crate::error::AppError;
use sqlx::FromRow;

#[derive(Debug, Clone, FromRow)]
pub struct CourseRow {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub sks: i64,
    pub lecturer: String,
    pub room: String,
    pub day_of_week: i64,
    pub start_time: String,
    pub end_time: String,
    pub color: String,
    pub semester: i64,
    pub grade: Option<String>,
}

impl From<CourseRow> for Course {
    fn from(row: CourseRow) -> Self {
        Self {
            id: row.id,
            code: row.code,
            name: row.name,
            sks: row.sks,
            lecturer: row.lecturer,
            room: row.room,
            day_of_week: row.day_of_week,
            start_time: row.start_time,
            end_time: row.end_time,
            color: row.color,
            semester: row.semester,
            grade: row.grade,
        }
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct TaskRow {
    pub id: i64,
    pub course_id: Option<i64>,
    pub title: String,
    pub description: String,
    pub status: String,
    pub priority: String,
    pub due_date: Option<String>,
    pub notified: i64,
    pub created_at: String,
}

impl TryFrom<TaskRow> for Task {
    type Error = AppError;

    fn try_from(row: TaskRow) -> Result<Self, Self::Error> {
        let status = TaskStatus::from_db(&row.status).ok_or_else(|| {
            AppError::Internal(format!("Invalid task status in database: {}", row.status))
        })?;
        let priority = TaskPriority::from_db(&row.priority).ok_or_else(|| {
            AppError::Internal(format!(
                "Invalid task priority in database: {}",
                row.priority
            ))
        })?;

        Ok(Self {
            id: row.id,
            course_id: row.course_id,
            title: row.title,
            description: row.description,
            status,
            priority,
            due_date: row.due_date,
            notified: row.notified,
            created_at: row.created_at,
        })
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct SettingsRow {
    pub notifications_enabled: i64,
    pub class_reminder_minutes: i64,
    pub task_reminder_24h: i64,
    pub task_reminder_2h: i64,
    pub minimize_to_tray: i64,
    pub start_on_boot: i64,
    pub theme_mode: String,
    pub accent_color: String,
    pub glass_blur: i64,
    pub glass_opacity: i64,
    pub bg_style: String,
}

impl From<SettingsRow> for AppSettings {
    fn from(row: SettingsRow) -> Self {
        Self {
            notifications_enabled: row.notifications_enabled != 0,
            class_reminder_minutes: row.class_reminder_minutes,
            task_reminder_24h: row.task_reminder_24h != 0,
            task_reminder_2h: row.task_reminder_2h != 0,
            minimize_to_tray: row.minimize_to_tray != 0,
            start_on_boot: row.start_on_boot != 0,
            theme_mode: row.theme_mode,
            accent_color: row.accent_color,
            glass_blur: row.glass_blur,
            glass_opacity: row.glass_opacity,
            bg_style: row.bg_style,
        }
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct GradeScaleRow {
    pub letter: String,
    pub points: f64,
}

impl From<GradeScaleRow> for GradeScaleEntry {
    fn from(row: GradeScaleRow) -> Self {
        Self {
            letter: row.letter,
            points: row.points,
        }
    }
}
