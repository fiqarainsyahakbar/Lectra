use std::collections::HashSet;

use chrono::{NaiveDate, NaiveDateTime};
use lectra_lib::{db, gpa, scheduler};
use lectra_shared::{
    AppSettings, Course, CourseInput, GradeOverride, GradeScaleEntry, Task, TaskInput,
    TaskPriority, TaskStatus,
};

fn sample_course_input(code: &str, semester: i64, day: i64, grade: Option<&str>) -> CourseInput {
    CourseInput {
        code: code.to_string(),
        name: format!("Mata Kuliah {code}"),
        sks: 3,
        lecturer: "Dr. Budi".to_string(),
        room: "R. 101".to_string(),
        day_of_week: day,
        start_time: "08:00".to_string(),
        end_time: "10:30".to_string(),
        color: "#38BDF8".to_string(),
        semester,
        grade: grade.map(str::to_string),
    }
}

#[tokio::test]
async fn sqlite_migrations_and_course_task_crud() {
    let pool = db::init_memory_db()
        .await
        .expect("in-memory SQLite migration should succeed");

    let default_settings = db::get_settings(&pool)
        .await
        .expect("default settings should load");
    assert!(default_settings.notifications_enabled);
    assert_eq!(default_settings.class_reminder_minutes, 15);
    assert!(default_settings.minimize_to_tray);
    assert_eq!(default_settings.theme_mode, "dark");
    assert_eq!(default_settings.accent_color, "#38BDF8");
    assert_eq!(default_settings.glass_blur, 18);
    assert_eq!(default_settings.glass_opacity, 10);
    assert_eq!(default_settings.bg_style, "grid");

    let updated_settings = db::update_settings(
        &pool,
        &AppSettings {
            theme_mode: "light".into(),
            accent_color: "#10b981".into(),
            glass_blur: 24,
            glass_opacity: 28,
            bg_style: "aurora".into(),
            ..default_settings.clone()
        },
    )
    .await
    .expect("update theme settings");
    assert_eq!(updated_settings.theme_mode, "light");
    assert_eq!(updated_settings.accent_color, "#10B981");
    assert_eq!(updated_settings.glass_blur, 24);
    assert_eq!(updated_settings.glass_opacity, 28);
    assert_eq!(updated_settings.bg_style, "aurora");

    // Reject invalid theme mode
    let invalid_theme = AppSettings {
        theme_mode: "neon".into(),
        ..updated_settings
    };
    assert!(db::update_settings(&pool, &invalid_theme).await.is_err());

    // Create courses
    let c1 = db::create_course(&pool, &sample_course_input("IF101", 1, 1, Some("A")))
        .await
        .expect("create course 1");
    let c2 = db::create_course(&pool, &sample_course_input("IF102", 1, 2, None))
        .await
        .expect("create course 2");

    let all_courses = db::list_courses(&pool).await.expect("list courses");
    assert_eq!(all_courses.len(), 2);
    assert_eq!(all_courses[0].code, "IF101");

    // Update course & grade
    let mut updated_input = sample_course_input("IF102", 1, 3, Some("B+"));
    updated_input.room = "Lab 4".to_string();
    let updated = db::update_course(&pool, c2.id, &updated_input)
        .await
        .expect("update course");
    assert_eq!(updated.room, "Lab 4");
    assert_eq!(updated.grade.as_deref(), Some("B+"));

    let graded = db::update_course_grade(&pool, c1.id, Some("AB".to_string()))
        .await
        .expect("update grade");
    assert_eq!(graded.grade.as_deref(), Some("AB"));

    // Validation rejection
    let mut bad_time = sample_course_input("IF999", 1, 1, None);
    bad_time.start_time = "11:00".to_string();
    bad_time.end_time = "09:00".to_string();
    assert!(db::create_course(&pool, &bad_time).await.is_err());

    // Create, update, move status on tasks
    let task_in = TaskInput {
        course_id: Some(c1.id),
        title: "Laporan Praktikum 1".to_string(),
        description: "Bab 1 sampai 3".to_string(),
        status: TaskStatus::Todo,
        priority: TaskPriority::High,
        due_date: Some("2026-12-10T23:59".to_string()),
    };
    let created_task = db::create_task(&pool, &task_in)
        .await
        .expect("create task");
    assert_eq!(created_task.status, TaskStatus::Todo);
    assert_eq!(created_task.course_id, Some(c1.id));

    let moved = db::update_task_status(&pool, created_task.id, TaskStatus::InProgress)
        .await
        .expect("move task status");
    assert_eq!(moved.status, TaskStatus::InProgress);

    // Deleting linked course sets task.course_id = NULL via ON DELETE SET NULL
    db::delete_course(&pool, c1.id)
        .await
        .expect("delete course");
    let tasks_after_course_del = db::list_tasks(&pool).await.expect("list tasks");
    assert_eq!(tasks_after_course_del.len(), 1);
    assert_eq!(tasks_after_course_del[0].course_id, None);

    // Delete task
    db::delete_task(&pool, created_task.id)
        .await
        .expect("delete task");
    assert!(db::list_tasks(&pool).await.expect("list tasks").is_empty());

    // Custom grade scales CRUD + reset
    let scales = db::list_grade_scales(&pool).await.expect("list scales");
    assert_eq!(scales.len(), 11);
    let custom_scales = vec![
        GradeScaleEntry {
            letter: "A".into(),
            points: 4.0,
        },
        GradeScaleEntry {
            letter: "A-".into(),
            points: 3.7,
        },
    ];
    let saved_scales = db::update_grade_scales(&pool, &custom_scales)
        .await
        .expect("update custom scales");
    assert_eq!(saved_scales.len(), 2);
    assert!((saved_scales[1].points - 3.7).abs() < 0.001);

    let reset_scales = db::reset_grade_scales(&pool).await.expect("reset scales");
    assert_eq!(reset_scales.len(), 11);
}

#[test]
fn gpa_calculation_and_simulation_overrides() {
    let courses = vec![
        Course {
            id: 1,
            code: "IF101".into(),
            name: "Dasar Pemrograman".into(),
            sks: 4,
            lecturer: String::new(),
            room: String::new(),
            day_of_week: 1,
            start_time: "08:00".into(),
            end_time: "10:00".into(),
            color: "#38BDF8".into(),
            semester: 1,
            grade: Some("A".into()), // 4 * 4.00 = 16.00
        },
        Course {
            id: 2,
            code: "IF102".into(),
            name: "Matematika Diskrit".into(),
            sks: 3,
            lecturer: String::new(),
            room: String::new(),
            day_of_week: 2,
            start_time: "08:00".into(),
            end_time: "10:00".into(),
            color: "#34D399".into(),
            semester: 1,
            grade: Some("B".into()), // 3 * 3.00 = 9.00
        },
        Course {
            id: 3,
            code: "IF201".into(),
            name: "Basis Data".into(),
            sks: 3,
            lecturer: String::new(),
            room: String::new(),
            day_of_week: 3,
            start_time: "10:00".into(),
            end_time: "12:00".into(),
            color: "#F59E0B".into(),
            semester: 2,
            grade: None, // ungraded
        },
    ];

    // Base summary without overrides: 7 graded SKS, 25.00 points -> 3.57
    let base = gpa::calculate_gpa(&courses, Some(1), &[]).expect("base gpa");
    assert_eq!(base.total_sks_all, 10);
    assert_eq!(base.graded_sks_all, 7);
    assert!((base.ipk - 3.57).abs() < 0.001);
    assert!((base.selected_ips - 3.57).abs() < 0.001);
    assert_eq!(base.semesters.len(), 2);

    // Simulate course 3 = A- (3.75 * 3 = 11.25) -> total 36.25 / 10 = 3.625 -> 3.63
    let simulated = gpa::calculate_gpa(
        &courses,
        Some(2),
        &[GradeOverride {
            course_id: 3,
            grade: Some("A-".into()),
        }],
    )
    .expect("simulated gpa");
    assert_eq!(simulated.graded_sks_all, 10);
    assert!((simulated.selected_ips - 3.75).abs() < 0.001);
    assert!((simulated.ipk - 3.63).abs() < 0.001);
}

#[test]
fn scheduler_class_reminder_eligibility() {
    // 2026-12-07 is a Monday (day_of_week = 1)
    let now = NaiveDateTime::parse_from_str("2026-12-07T07:48:00", "%Y-%m-%dT%H:%M:%S").unwrap();
    let today = NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();

    let courses = vec![
        Course {
            id: 10,
            code: "IF301".into(),
            name: "Algoritma".into(),
            sks: 3,
            lecturer: "Dr. A".into(),
            room: "Lab 1".into(),
            day_of_week: 1, // Monday -> 12 mins away (eligible for 15m window)
            start_time: "08:00".into(),
            end_time: "10:00".into(),
            color: "#38BDF8".into(),
            semester: 3,
            grade: None,
        },
        Course {
            id: 11,
            code: "IF302".into(),
            name: "Jaringan".into(),
            sks: 3,
            lecturer: "Dr. B".into(),
            room: "R. 2".into(),
            day_of_week: 1, // Monday -> 72 mins away (outside 15m window)
            start_time: "09:00".into(),
            end_time: "11:00".into(),
            color: "#34D399".into(),
            semester: 3,
            grade: None,
        },
        Course {
            id: 12,
            code: "IF303".into(),
            name: "Basis Data".into(),
            sks: 3,
            lecturer: "Dr. C".into(),
            room: "R. 3".into(),
            day_of_week: 2, // Tuesday -> wrong day
            start_time: "08:00".into(),
            end_time: "10:00".into(),
            color: "#F59E0B".into(),
            semester: 3,
            grade: None,
        },
    ];

    let settings = AppSettings::default();
    let mut sent = HashSet::new();

    let first_pass = scheduler::evaluate_class_reminders(&courses, &settings, now, &sent);
    assert_eq!(first_pass.len(), 1);
    assert_eq!(first_pass[0].course_id, 10);

    // Once marked sent for today, should not re-trigger
    sent.insert((10, today));
    let second_pass = scheduler::evaluate_class_reminders(&courses, &settings, now, &sent);
    assert!(second_pass.is_empty());

    // Disabled notifications should yield zero alerts
    let disabled = AppSettings {
        notifications_enabled: false,
        ..settings
    };
    assert!(scheduler::evaluate_class_reminders(&courses, &disabled, now, &HashSet::new()).is_empty());
}

#[test]
fn scheduler_task_reminder_24h_and_2h_logic() {
    let now = NaiveDateTime::parse_from_str("2026-12-07T10:00:00", "%Y-%m-%dT%H:%M:%S").unwrap();
    let settings = AppSettings::default();

    let tasks = vec![
        // 10h away, notified = 0 -> triggers 24h alert (bit 1)
        Task {
            id: 1,
            course_id: None,
            title: "Tugas H-1".into(),
            description: String::new(),
            status: TaskStatus::Todo,
            priority: TaskPriority::Medium,
            due_date: Some("2026-12-07T20:00".into()),
            notified: 0,
            created_at: "2026-12-01T08:00:00".into(),
        },
        // 90m away, notified = 1 (24h already sent) -> triggers 2h alert (bit 2)
        Task {
            id: 2,
            course_id: None,
            title: "Tugas Mendesak".into(),
            description: String::new(),
            status: TaskStatus::InProgress,
            priority: TaskPriority::High,
            due_date: Some("2026-12-07T11:30".into()),
            notified: 1,
            created_at: "2026-12-01T08:00:00".into(),
        },
        // 90m away, notified = 3 (both sent) -> no duplicate
        Task {
            id: 3,
            course_id: None,
            title: "Sudah Dinotifikasi".into(),
            description: String::new(),
            status: TaskStatus::Todo,
            priority: TaskPriority::High,
            due_date: Some("2026-12-07T11:30".into()),
            notified: 3,
            created_at: "2026-12-01T08:00:00".into(),
        },
        // Done task -> skipped even if due in 1h
        Task {
            id: 4,
            course_id: None,
            title: "Sudah Selesai".into(),
            description: String::new(),
            status: TaskStatus::Done,
            priority: TaskPriority::Low,
            due_date: Some("2026-12-07T11:00".into()),
            notified: 0,
            created_at: "2026-12-01T08:00:00".into(),
        },
    ];

    let alerts = scheduler::evaluate_task_reminders(&tasks, &settings, now);
    assert_eq!(alerts.len(), 2);
    assert_eq!(alerts[0].task_id, 1);
    assert_eq!(alerts[0].notify_bit, 1);
    assert_eq!(alerts[1].task_id, 2);
    assert_eq!(alerts[1].notify_bit, 2);
}
