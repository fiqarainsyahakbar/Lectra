use std::collections::HashSet;
use std::time::Duration;

use chrono::{Datelike, Local, NaiveDate, NaiveDateTime, NaiveTime};
use lectra_shared::{AppSettings, Course, Task, TaskStatus};
use sqlx::SqlitePool;
use tauri::AppHandle;
use tokio::sync::Mutex;

use crate::db;
use crate::notifier;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassReminder {
    pub course_id: i64,
    pub date: NaiveDate,
    pub title: String,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskReminder {
    pub task_id: i64,
    /// Bitmask bit to record in `tasks.notified`: 1 = 24h, 2 = 2h
    pub notify_bit: i64,
    pub title: String,
    pub body: String,
}

pub fn parse_due_datetime(raw: &str) -> Option<NaiveDateTime> {
    let trimmed = raw.trim();
    NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%dT%H:%M")
        .or_else(|_| NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%dT%H:%M:%S"))
        .or_else(|_| NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%d %H:%M"))
        .or_else(|_| NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%d %H:%M:%S"))
        .or_else(|_| {
            chrono::DateTime::parse_from_rfc3339(trimmed)
                .map(|dt| dt.with_timezone(&Local).naive_local())
        })
        .ok()
}

pub fn evaluate_class_reminders(
    courses: &[Course],
    settings: &AppSettings,
    now: NaiveDateTime,
    sent_today: &HashSet<(i64, NaiveDate)>,
) -> Vec<ClassReminder> {
    if !settings.notifications_enabled {
        return Vec::new();
    }

    let today = now.date();
    let current_weekday = i64::from(today.weekday().number_from_monday());
    let window_secs = settings.class_reminder_minutes.max(1) * 60;
    let mut reminders = Vec::new();

    for course in courses {
        if course.day_of_week != current_weekday {
            continue;
        }
        if sent_today.contains(&(course.id, today)) {
            continue;
        }

        let Ok(start_time) = NaiveTime::parse_from_str(course.start_time.trim(), "%H:%M") else {
            continue;
        };
        let start_dt = NaiveDateTime::new(today, start_time);
        let secs_until = (start_dt - now).num_seconds();

        if secs_until > 0 && secs_until <= window_secs {
            let mins = (secs_until + 59) / 60;
            let room_text = if course.room.trim().is_empty() {
                "Ruang belum diatur".to_string()
            } else {
                format!("Ruang {}", course.room.trim())
            };

            reminders.push(ClassReminder {
                course_id: course.id,
                date: today,
                title: format!("Kelas Segera Dimulai: {} ({})", course.code, course.name),
                body: format!(
                    "Dimulai dalam {} menit ({}) · {}",
                    mins, course.start_time, room_text
                ),
            });
        }
    }

    reminders
}

pub fn evaluate_task_reminders(
    tasks: &[Task],
    settings: &AppSettings,
    now: NaiveDateTime,
) -> Vec<TaskReminder> {
    if !settings.notifications_enabled {
        return Vec::new();
    }

    let mut reminders = Vec::new();

    for task in tasks {
        if task.status == TaskStatus::Done {
            continue;
        }
        let Some(due_raw) = task.due_date.as_deref() else {
            continue;
        };
        let Some(due_dt) = parse_due_datetime(due_raw) else {
            continue;
        };

        let secs_until = (due_dt - now).num_seconds();
        if secs_until <= 0 {
            continue;
        }

        // Check 2-hour urgent threshold first so close deadlines trigger the urgent alert.
        if settings.task_reminder_2h && (task.notified & 2) == 0 && secs_until <= 2 * 3600 {
            let mins = (secs_until + 59) / 60;
            reminders.push(TaskReminder {
                task_id: task.id,
                notify_bit: 2,
                title: format!("Deadline Tugas < 2 Jam: {}", task.title),
                body: format!(
                    "Sisa waktu sekitar {} menit (tenggat {})",
                    mins,
                    due_dt.format("%d/%m %H:%M")
                ),
            });
        } else if settings.task_reminder_24h
            && (task.notified & 1) == 0
            && secs_until <= 24 * 3600
        {
            let hours = (secs_until + 3599) / 3600;
            reminders.push(TaskReminder {
                task_id: task.id,
                notify_bit: 1,
                title: format!("Pengingat Tugas H-1: {}", task.title),
                body: format!(
                    "Jatuh tempo dalam ~{} jam ({})",
                    hours,
                    due_dt.format("%d/%m %H:%M")
                ),
            });
        }
    }

    reminders
}

pub fn spawn_scheduler(app: AppHandle, pool: SqlitePool) {
    let sent_classes = std::sync::Arc::new(Mutex::new(HashSet::<(i64, NaiveDate)>::new()));

    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(3)).await;
        let mut ticker = tokio::time::interval(Duration::from_secs(30));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            ticker.tick().await;
            if let Err(err) = run_tick(&app, &pool, &sent_classes).await {
                eprintln!("[Lectra scheduler] tick error: {err}");
            }
        }
    });
}

async fn run_tick(
    app: &AppHandle,
    pool: &SqlitePool,
    sent_classes: &Mutex<HashSet<(i64, NaiveDate)>>,
) -> Result<(), crate::error::AppError> {
    let settings = db::get_settings(pool).await?;
    if !settings.notifications_enabled {
        return Ok(());
    }

    let now = Local::now().naive_local();
    let today = now.date();
    let courses = db::list_courses(pool).await?;
    let tasks = db::list_tasks(pool).await?;

    let class_reminders = {
        let mut guard = sent_classes.lock().await;
        guard.retain(|(_, date)| *date == today);
        evaluate_class_reminders(&courses, &settings, now, &guard)
    };

    for reminder in class_reminders {
        if let Err(err) =
            notifier::send_device_notification(app, &reminder.title, &reminder.body)
        {
            eprintln!("[Lectra notification] class alert failed: {err}");
        } else {
            let mut guard = sent_classes.lock().await;
            guard.insert((reminder.course_id, reminder.date));
        }
    }

    let task_reminders = evaluate_task_reminders(&tasks, &settings, now);
    for reminder in task_reminders {
        if let Err(err) =
            notifier::send_device_notification(app, &reminder.title, &reminder.body)
        {
            eprintln!("[Lectra notification] task alert failed: {err}");
        } else {
            db::mark_task_notified(pool, reminder.task_id, reminder.notify_bit).await?;
        }
    }

    Ok(())
}
