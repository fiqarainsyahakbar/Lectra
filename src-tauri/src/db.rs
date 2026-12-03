use std::path::Path;

use chrono::Local;
use lectra_shared::{
    default_grade_scales, grade_to_points, AppSettings, Course, CourseInput, GradeScaleEntry, Task,
    TaskInput, TaskPriority, TaskStatus,
};
use sqlx::{
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions},
    SqlitePool,
};

use crate::error::AppError;
use crate::models::{CourseRow, GradeScaleRow, SettingsRow, TaskRow};

pub async fn init_db(db_path: &Path) -> Result<SqlitePool, AppError> {
    if let Some(parent) = db_path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    let options = SqliteConnectOptions::new()
        .filename(db_path)
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .foreign_keys(true)
        .busy_timeout(std::time::Duration::from_secs(5));

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}

pub async fn init_memory_db() -> Result<SqlitePool, AppError> {
    let options = SqliteConnectOptions::new()
        .filename(":memory:")
        .journal_mode(SqliteJournalMode::Wal)
        .foreign_keys(true);

    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}

fn parse_hhmm(raw: &str) -> Result<u32, AppError> {
    let trimmed = raw.trim();
    let parts: Vec<&str> = trimmed.split(':').collect();
    if parts.len() != 2 || parts[0].len() != 2 || parts[1].len() != 2 {
        return Err(AppError::Validation(format!(
            "Format waktu harus HH:MM, diterima: {trimmed}"
        )));
    }
    let hour: u32 = parts[0].parse().map_err(|_| {
        AppError::Validation(format!("Jam tidak valid pada waktu: {trimmed}"))
    })?;
    let minute: u32 = parts[1].parse().map_err(|_| {
        AppError::Validation(format!("Menit tidak valid pada waktu: {trimmed}"))
    })?;
    if hour > 23 || minute > 59 {
        return Err(AppError::Validation(format!(
            "Rentang waktu tidak valid (00:00 - 23:59): {trimmed}"
        )));
    }
    Ok(hour * 60 + minute)
}

fn validate_hex_color(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.len() == 7
        && trimmed.starts_with('#')
        && trimmed[1..].chars().all(|c| c.is_ascii_hexdigit())
    {
        Ok(trimmed.to_uppercase())
    } else {
        Err(AppError::Validation(format!(
            "Warna harus format hex #RRGGBB, diterima: {trimmed}"
        )))
    }
}

pub fn normalize_optional_grade(grade: Option<&str>) -> Result<Option<String>, AppError> {
    match grade {
        None => Ok(None),
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return Ok(None);
            }
            let upper = trimmed.to_uppercase();
            if grade_to_points(&upper).is_none() {
                return Err(AppError::Validation(format!(
                    "Nilai huruf tidak valid: {trimmed}"
                )));
            }
            Ok(Some(upper))
        }
    }
}

pub fn validate_course_input(input: &CourseInput) -> Result<CourseInput, AppError> {
    let code = input.code.trim().to_string();
    let name = input.name.trim().to_string();
    if code.is_empty() {
        return Err(AppError::Validation(
            "Kode mata kuliah wajib diisi".to_string(),
        ));
    }
    if name.is_empty() {
        return Err(AppError::Validation(
            "Nama mata kuliah wajib diisi".to_string(),
        ));
    }
    if !(1..=12).contains(&input.sks) {
        return Err(AppError::Validation(
            "SKS harus berada di antara 1 sampai 12".to_string(),
        ));
    }
    if !(1..=6).contains(&input.day_of_week) {
        return Err(AppError::Validation(
            "Hari kuliah harus Senin (1) sampai Sabtu (6)".to_string(),
        ));
    }
    if !(1..=14).contains(&input.semester) {
        return Err(AppError::Validation(
            "Semester harus berada di antara 1 sampai 14".to_string(),
        ));
    }

    let start_min = parse_hhmm(&input.start_time)?;
    let end_min = parse_hhmm(&input.end_time)?;
    if end_min <= start_min {
        return Err(AppError::Validation(
            "Jam selesai harus lebih besar dari jam mulai".to_string(),
        ));
    }

    let color = validate_hex_color(&input.color)?;
    let grade = normalize_optional_grade(input.grade.as_deref())?;

    Ok(CourseInput {
        code,
        name,
        sks: input.sks,
        lecturer: input.lecturer.trim().to_string(),
        room: input.room.trim().to_string(),
        day_of_week: input.day_of_week,
        start_time: input.start_time.trim().to_string(),
        end_time: input.end_time.trim().to_string(),
        color,
        semester: input.semester,
        grade,
    })
}

pub fn validate_due_date(raw: Option<&str>) -> Result<Option<String>, AppError> {
    match raw {
        None => Ok(None),
        Some(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                return Ok(None);
            }
            if crate::scheduler::parse_due_datetime(trimmed).is_none() {
                return Err(AppError::Validation(format!(
                    "Format tanggal deadline tidak valid: {trimmed}"
                )));
            }
            Ok(Some(trimmed.to_string()))
        }
    }
}

pub fn validate_task_input(input: &TaskInput) -> Result<TaskInput, AppError> {
    let title = input.title.trim().to_string();
    if title.is_empty() {
        return Err(AppError::Validation("Judul tugas wajib diisi".to_string()));
    }
    let due_date = validate_due_date(input.due_date.as_deref())?;
    Ok(TaskInput {
        course_id: input.course_id,
        title,
        description: input.description.trim().to_string(),
        status: input.status,
        priority: input.priority,
        due_date,
    })
}

pub async fn list_courses(pool: &SqlitePool) -> Result<Vec<Course>, AppError> {
    let rows = sqlx::query_as::<_, CourseRow>(
        "SELECT id, code, name, sks, lecturer, room, day_of_week, start_time, end_time, color, semester, grade
         FROM courses
         ORDER BY day_of_week ASC, start_time ASC, code ASC",
    )
    .fetch_all(pool)
    .await?;

    Ok(rows.into_iter().map(Course::from).collect())
}

pub async fn create_course(pool: &SqlitePool, input: &CourseInput) -> Result<Course, AppError> {
    let valid = validate_course_input(input)?;
    let row = sqlx::query_as::<_, CourseRow>(
        "INSERT INTO courses (code, name, sks, lecturer, room, day_of_week, start_time, end_time, color, semester, grade)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         RETURNING id, code, name, sks, lecturer, room, day_of_week, start_time, end_time, color, semester, grade",
    )
    .bind(&valid.code)
    .bind(&valid.name)
    .bind(valid.sks)
    .bind(&valid.lecturer)
    .bind(&valid.room)
    .bind(valid.day_of_week)
    .bind(&valid.start_time)
    .bind(&valid.end_time)
    .bind(&valid.color)
    .bind(valid.semester)
    .bind(&valid.grade)
    .fetch_one(pool)
    .await?;

    Ok(Course::from(row))
}

pub async fn update_course(
    pool: &SqlitePool,
    id: i64,
    input: &CourseInput,
) -> Result<Course, AppError> {
    let valid = validate_course_input(input)?;
    let row = sqlx::query_as::<_, CourseRow>(
        "UPDATE courses
         SET code = ?1, name = ?2, sks = ?3, lecturer = ?4, room = ?5,
             day_of_week = ?6, start_time = ?7, end_time = ?8, color = ?9,
             semester = ?10, grade = ?11
         WHERE id = ?12
         RETURNING id, code, name, sks, lecturer, room, day_of_week, start_time, end_time, color, semester, grade",
    )
    .bind(&valid.code)
    .bind(&valid.name)
    .bind(valid.sks)
    .bind(&valid.lecturer)
    .bind(&valid.room)
    .bind(valid.day_of_week)
    .bind(&valid.start_time)
    .bind(&valid.end_time)
    .bind(&valid.color)
    .bind(valid.semester)
    .bind(&valid.grade)
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound(format!("Mata kuliah dengan id {id} tidak ditemukan")))?;

    Ok(Course::from(row))
}

pub async fn update_course_grade(
    pool: &SqlitePool,
    id: i64,
    grade: Option<String>,
) -> Result<Course, AppError> {
    let normalized = normalize_optional_grade(grade.as_deref())?;
    let row = sqlx::query_as::<_, CourseRow>(
        "UPDATE courses
         SET grade = ?1
         WHERE id = ?2
         RETURNING id, code, name, sks, lecturer, room, day_of_week, start_time, end_time, color, semester, grade",
    )
    .bind(&normalized)
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound(format!("Mata kuliah dengan id {id} tidak ditemukan")))?;

    Ok(Course::from(row))
}

pub async fn delete_course(pool: &SqlitePool, id: i64) -> Result<(), AppError> {
    let result = sqlx::query("DELETE FROM courses WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound(format!(
            "Mata kuliah dengan id {id} tidak ditemukan"
        )));
    }
    Ok(())
}

pub async fn list_tasks(pool: &SqlitePool) -> Result<Vec<Task>, AppError> {
    let rows = sqlx::query_as::<_, TaskRow>(
        "SELECT id, course_id, title, description, status, priority, due_date, notified, created_at
         FROM tasks
         ORDER BY
            CASE WHEN due_date IS NULL THEN 1 ELSE 0 END ASC,
            due_date ASC,
            id DESC",
    )
    .fetch_all(pool)
    .await?;

    rows.into_iter().map(Task::try_from).collect()
}

pub async fn create_task(pool: &SqlitePool, input: &TaskInput) -> Result<Task, AppError> {
    let valid = validate_task_input(input)?;
    if let Some(cid) = valid.course_id {
        let exists: Option<(i64,)> = sqlx::query_as("SELECT id FROM courses WHERE id = ?1")
            .bind(cid)
            .fetch_optional(pool)
            .await?;
        if exists.is_none() {
            return Err(AppError::Validation(format!(
                "Mata kuliah referensi (id {cid}) tidak ditemukan"
            )));
        }
    }

    let created_at = Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
    let row = sqlx::query_as::<_, TaskRow>(
        "INSERT INTO tasks (course_id, title, description, status, priority, due_date, notified, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7)
         RETURNING id, course_id, title, description, status, priority, due_date, notified, created_at",
    )
    .bind(valid.course_id)
    .bind(&valid.title)
    .bind(&valid.description)
    .bind(valid.status.as_str())
    .bind(valid.priority.as_str())
    .bind(&valid.due_date)
    .bind(&created_at)
    .fetch_one(pool)
    .await?;

    Task::try_from(row)
}

pub async fn update_task(
    pool: &SqlitePool,
    id: i64,
    input: &TaskInput,
) -> Result<Task, AppError> {
    let valid = validate_task_input(input)?;
    if let Some(cid) = valid.course_id {
        let exists: Option<(i64,)> = sqlx::query_as("SELECT id FROM courses WHERE id = ?1")
            .bind(cid)
            .fetch_optional(pool)
            .await?;
        if exists.is_none() {
            return Err(AppError::Validation(format!(
                "Mata kuliah referensi (id {cid}) tidak ditemukan"
            )));
        }
    }

    let existing = sqlx::query_as::<_, TaskRow>(
        "SELECT id, course_id, title, description, status, priority, due_date, notified, created_at
         FROM tasks WHERE id = ?1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound(format!("Tugas dengan id {id} tidak ditemukan")))?;

    // Reset notification flags if the due date changed so new reminders fire accurately.
    let notified = if existing.due_date != valid.due_date {
        0
    } else {
        existing.notified
    };

    let row = sqlx::query_as::<_, TaskRow>(
        "UPDATE tasks
         SET course_id = ?1, title = ?2, description = ?3, status = ?4,
             priority = ?5, due_date = ?6, notified = ?7
         WHERE id = ?8
         RETURNING id, course_id, title, description, status, priority, due_date, notified, created_at",
    )
    .bind(valid.course_id)
    .bind(&valid.title)
    .bind(&valid.description)
    .bind(valid.status.as_str())
    .bind(valid.priority.as_str())
    .bind(&valid.due_date)
    .bind(notified)
    .bind(id)
    .fetch_one(pool)
    .await?;

    Task::try_from(row)
}

pub async fn update_task_status(
    pool: &SqlitePool,
    id: i64,
    status: TaskStatus,
) -> Result<Task, AppError> {
    let row = sqlx::query_as::<_, TaskRow>(
        "UPDATE tasks
         SET status = ?1
         WHERE id = ?2
         RETURNING id, course_id, title, description, status, priority, due_date, notified, created_at",
    )
    .bind(status.as_str())
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound(format!("Tugas dengan id {id} tidak ditemukan")))?;

    Task::try_from(row)
}

pub async fn mark_task_notified(
    pool: &SqlitePool,
    id: i64,
    new_mask: i64,
) -> Result<(), AppError> {
    sqlx::query("UPDATE tasks SET notified = notified | ?1 WHERE id = ?2")
        .bind(new_mask)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn delete_task(pool: &SqlitePool, id: i64) -> Result<(), AppError> {
    let result = sqlx::query("DELETE FROM tasks WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound(format!(
            "Tugas dengan id {id} tidak ditemukan"
        )));
    }
    Ok(())
}

pub async fn get_settings(pool: &SqlitePool) -> Result<AppSettings, AppError> {
    let row = sqlx::query_as::<_, SettingsRow>(
        "SELECT notifications_enabled, class_reminder_minutes, task_reminder_24h, task_reminder_2h, minimize_to_tray,
                start_on_boot, theme_mode, accent_color, glass_blur, glass_opacity, bg_style
         FROM settings WHERE id = 1",
    )
    .fetch_optional(pool)
    .await?;

    Ok(row.map(AppSettings::from).unwrap_or_default())
}

pub async fn update_settings(
    pool: &SqlitePool,
    settings: &AppSettings,
) -> Result<AppSettings, AppError> {
    if !(1..=120).contains(&settings.class_reminder_minutes) {
        return Err(AppError::Validation(
            "Waktu pengingat kelas harus antara 1 sampai 120 menit".to_string(),
        ));
    }

    let theme_mode = match settings.theme_mode.trim().to_lowercase().as_str() {
        "dark" => "dark",
        "light" => "light",
        other => {
            return Err(AppError::Validation(format!(
                "Mode tema hanya mendukung dark atau light, diterima: {other}"
            )))
        }
    };

    let bg_style = match settings.bg_style.trim().to_lowercase().as_str() {
        "grid" => "grid",
        "aurora" => "aurora",
        "plain" => "plain",
        other => {
            return Err(AppError::Validation(format!(
                "Gaya latar belakang tidak valid: {other}"
            )))
        }
    };

    let accent_color = validate_hex_color(&settings.accent_color)?;
    if !(0..=36).contains(&settings.glass_blur) {
        return Err(AppError::Validation(
            "Efek buram kaca harus antara 0 sampai 36 px".to_string(),
        ));
    }
    if !(2..=40).contains(&settings.glass_opacity) {
        return Err(AppError::Validation(
            "Ketebalan kaca harus antara 2% sampai 40%".to_string(),
        ));
    }

    sqlx::query(
        "INSERT INTO settings (id, notifications_enabled, class_reminder_minutes, task_reminder_24h, task_reminder_2h, minimize_to_tray,
                               start_on_boot, theme_mode, accent_color, glass_blur, glass_opacity, bg_style)
         VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         ON CONFLICT(id) DO UPDATE SET
            notifications_enabled = excluded.notifications_enabled,
            class_reminder_minutes = excluded.class_reminder_minutes,
            task_reminder_24h = excluded.task_reminder_24h,
            task_reminder_2h = excluded.task_reminder_2h,
            minimize_to_tray = excluded.minimize_to_tray,
            start_on_boot = excluded.start_on_boot,
            theme_mode = excluded.theme_mode,
            accent_color = excluded.accent_color,
            glass_blur = excluded.glass_blur,
            glass_opacity = excluded.glass_opacity,
            bg_style = excluded.bg_style",
    )
    .bind(i64::from(settings.notifications_enabled))
    .bind(settings.class_reminder_minutes)
    .bind(i64::from(settings.task_reminder_24h))
    .bind(i64::from(settings.task_reminder_2h))
    .bind(i64::from(settings.minimize_to_tray))
    .bind(i64::from(settings.start_on_boot))
    .bind(theme_mode)
    .bind(&accent_color)
    .bind(settings.glass_blur)
    .bind(settings.glass_opacity)
    .bind(bg_style)
    .execute(pool)
    .await?;

    get_settings(pool).await
}

pub async fn list_grade_scales(pool: &SqlitePool) -> Result<Vec<GradeScaleEntry>, AppError> {
    let rows = sqlx::query_as::<_, GradeScaleRow>(
        "SELECT letter, points FROM grade_scales ORDER BY sort_order ASC, points DESC",
    )
    .fetch_all(pool)
    .await?;

    if rows.is_empty() {
        return Ok(default_grade_scales());
    }
    Ok(rows.into_iter().map(GradeScaleEntry::from).collect())
}

pub async fn update_grade_scales(
    pool: &SqlitePool,
    entries: &[GradeScaleEntry],
) -> Result<Vec<GradeScaleEntry>, AppError> {
    if entries.is_empty() {
        return Err(AppError::Validation(
            "Daftar aturan bobot nilai tidak boleh kosong".to_string(),
        ));
    }

    let mut cleaned = Vec::with_capacity(entries.len());
    for entry in entries {
        let letter = entry.letter.trim().to_uppercase();
        if letter.is_empty() || letter.len() > 8 {
            return Err(AppError::Validation(format!(
                "Huruf nilai tidak valid: {}",
                entry.letter
            )));
        }
        if !entry.points.is_finite() || !(0.0..=4.0).contains(&entry.points) {
            return Err(AppError::Validation(format!(
                "Bobot nilai {letter} harus berada di antara 0.00 sampai 4.00"
            )));
        }
        let rounded = (entry.points * 100.0).round() / 100.0;
        cleaned.push((letter, rounded));
    }

    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM grade_scales")
        .execute(&mut *tx)
        .await?;

    for (idx, (letter, points)) in cleaned.into_iter().enumerate() {
        sqlx::query(
            "INSERT INTO grade_scales (letter, points, sort_order) VALUES (?1, ?2, ?3)",
        )
        .bind(letter)
        .bind(points)
        .bind((idx + 1) as i64)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;

    list_grade_scales(pool).await
}

pub async fn reset_grade_scales(pool: &SqlitePool) -> Result<Vec<GradeScaleEntry>, AppError> {
    let defaults = default_grade_scales();
    update_grade_scales(pool, &defaults).await
}

pub async fn seed_demo_data(pool: &SqlitePool) -> Result<(), AppError> {
    let existing_count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM courses")
        .fetch_one(pool)
        .await?;
    if existing_count.0 > 0 {
        return Err(AppError::Validation(
            "Data contoh hanya dapat dimuat saat daftar mata kuliah masih kosong".to_string(),
        ));
    }

    let sample_courses = vec![
        CourseInput {
            code: "IF301".into(),
            name: "Algoritma & Struktur Data".into(),
            sks: 4,
            lecturer: "Dr. Hendra Wijaya".into(),
            room: "Lab Komputer 2".into(),
            day_of_week: 1,
            start_time: "08:00".into(),
            end_time: "10:30".into(),
            color: "#38BDF8".into(),
            semester: 3,
            grade: Some("A".into()),
        },
        CourseInput {
            code: "IF302".into(),
            name: "Basis Data Lanjut".into(),
            sks: 3,
            lecturer: "Siti Rahmawati, M.Kom".into(),
            room: "R. 304".into(),
            day_of_week: 2,
            start_time: "10:00".into(),
            end_time: "12:30".into(),
            color: "#34D399".into(),
            semester: 3,
            grade: Some("A-".into()),
        },
        CourseInput {
            code: "IF303".into(),
            name: "Jaringan Komputer".into(),
            sks: 3,
            lecturer: "Budi Santoso, M.T".into(),
            room: "Lab Jaringan".into(),
            day_of_week: 3,
            start_time: "13:00".into(),
            end_time: "15:30".into(),
            color: "#F59E0B".into(),
            semester: 3,
            grade: Some("B+".into()),
        },
        CourseInput {
            code: "IF304".into(),
            name: "Rekayasa Perangkat Lunak".into(),
            sks: 3,
            lecturer: "Dewi Lestari, Ph.D".into(),
            room: "R. 201".into(),
            day_of_week: 4,
            start_time: "09:00".into(),
            end_time: "11:30".into(),
            color: "#FB7185".into(),
            semester: 3,
            grade: Some("A".into()),
        },
        CourseInput {
            code: "IF305".into(),
            name: "Kecerdasan Buatan".into(),
            sks: 3,
            lecturer: "Prof. Arif Rahman".into(),
            room: "Auditorium B".into(),
            day_of_week: 5,
            start_time: "08:30".into(),
            end_time: "11:00".into(),
            color: "#A78BFA".into(),
            semester: 3,
            grade: None,
        },
    ];

    let mut created_ids = Vec::new();
    for course in sample_courses {
        let inserted = create_course(pool, &course).await?;
        created_ids.push(inserted.id);
    }

    let now = Local::now();
    let in_18h = (now + chrono::Duration::hours(18))
        .format("%Y-%m-%dT%H:%M")
        .to_string();
    let in_3d = (now + chrono::Duration::days(3))
        .format("%Y-%m-%dT%H:%M")
        .to_string();
    let in_5d = (now + chrono::Duration::days(5))
        .format("%Y-%m-%dT%H:%M")
        .to_string();

    let sample_tasks = vec![
        TaskInput {
            course_id: created_ids.first().copied(),
            title: "Implementasi B-Tree & Benchmark Query".into(),
            description: "Bandingkan waktu pencarian B-Tree vs HashMap untuk 100.000 entri.".into(),
            status: TaskStatus::InProgress,
            priority: TaskPriority::High,
            due_date: Some(in_18h),
        },
        TaskInput {
            course_id: created_ids.get(1).copied(),
            title: "Normalisasi Skema ERD Sistem Akademik".into(),
            description: "Pastikan relasi sampai bentuk BCNF dan sertakan skrip SQLite.".into(),
            status: TaskStatus::Todo,
            priority: TaskPriority::Medium,
            due_date: Some(in_3d),
        },
        TaskInput {
            course_id: created_ids.get(3).copied(),
            title: "Dokumen SRS Sprint 1".into(),
            description: "Lengkapi use-case diagram dan acceptance criteria modul jadwal.".into(),
            status: TaskStatus::Done,
            priority: TaskPriority::Low,
            due_date: Some(in_5d),
        },
    ];

    for task in sample_tasks {
        create_task(pool, &task).await?;
    }

    Ok(())
}
