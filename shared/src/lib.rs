use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Todo,
    InProgress,
    Done,
}

impl TaskStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::InProgress => "in_progress",
            Self::Done => "done",
        }
    }

    pub fn from_db(value: &str) -> Option<Self> {
        match value {
            "todo" => Some(Self::Todo),
            "in_progress" => Some(Self::InProgress),
            "done" => Some(Self::Done),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Todo => "To Do",
            Self::InProgress => "In Progress",
            Self::Done => "Done",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskPriority {
    Low,
    Medium,
    High,
}

impl TaskPriority {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
        }
    }

    pub fn from_db(value: &str) -> Option<Self> {
        match value {
            "Low" => Some(Self::Low),
            "Medium" => Some(Self::Medium),
            "High" => Some(Self::High),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Course {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub sks: i64,
    pub lecturer: String,
    pub room: String,
    /// 1 = Senin ..= 6 = Sabtu
    pub day_of_week: i64,
    /// Format "HH:MM"
    pub start_time: String,
    /// Format "HH:MM"
    pub end_time: String,
    /// Hex color e.g. "#38BDF8"
    pub color: String,
    pub semester: i64,
    pub grade: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CourseInput {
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: i64,
    pub course_id: Option<i64>,
    pub title: String,
    pub description: String,
    pub status: TaskStatus,
    pub priority: TaskPriority,
    /// ISO-8601 local datetime "YYYY-MM-DDTHH:MM"
    pub due_date: Option<String>,
    /// Bitmask: 0 = none, 1 = 24h sent, 2 = 2h sent, 3 = both
    pub notified: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskInput {
    pub course_id: Option<i64>,
    pub title: String,
    pub description: String,
    pub status: TaskStatus,
    pub priority: TaskPriority,
    pub due_date: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GradeScaleEntry {
    pub letter: String,
    pub points: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub notifications_enabled: bool,
    pub class_reminder_minutes: i64,
    pub task_reminder_24h: bool,
    pub task_reminder_2h: bool,
    pub minimize_to_tray: bool,
    pub start_on_boot: bool,
    pub theme_mode: String,
    pub accent_color: String,
    pub glass_blur: i64,
    pub glass_opacity: i64,
    pub bg_style: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            notifications_enabled: true,
            class_reminder_minutes: 15,
            task_reminder_24h: true,
            task_reminder_2h: true,
            minimize_to_tray: true,
            start_on_boot: true,
            theme_mode: "dark".to_string(),
            accent_color: "#38BDF8".to_string(),
            glass_blur: 18,
            glass_opacity: 10,
            bg_style: "grid".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GradeOverride {
    pub course_id: i64,
    pub grade: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SemesterGpa {
    pub semester: i64,
    pub total_sks: i64,
    pub graded_sks: i64,
    pub total_points: f64,
    pub ips: f64,
    pub course_count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GpaSummary {
    pub total_sks_all: i64,
    pub graded_sks_all: i64,
    pub ipk: f64,
    pub selected_semester: Option<i64>,
    pub selected_ips: f64,
    pub selected_sks: i64,
    pub semesters: Vec<SemesterGpa>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiErrorPayload {
    pub code: String,
    pub message: String,
}

pub const VALID_GRADES: &[(&str, f64)] = &[
    ("A", 4.00),
    ("A-", 3.75),
    ("AB", 3.50),
    ("B+", 3.25),
    ("B", 3.00),
    ("B-", 2.75),
    ("BC", 2.50),
    ("C+", 2.25),
    ("C", 2.00),
    ("D", 1.00),
    ("E", 0.00),
];

pub fn grade_to_points(grade: &str) -> Option<f64> {
    let normalized = grade.trim().to_uppercase();
    VALID_GRADES
        .iter()
        .find(|(label, _)| *label == normalized)
        .map(|(_, pts)| *pts)
}

pub fn grade_to_points_with_scales(grade: &str, scales: &[GradeScaleEntry]) -> Option<f64> {
    let normalized = grade.trim().to_uppercase();
    scales
        .iter()
        .find(|s| s.letter.trim().eq_ignore_ascii_case(&normalized))
        .map(|s| s.points)
        .or_else(|| grade_to_points(&normalized))
}

pub fn default_grade_scales() -> Vec<GradeScaleEntry> {
    VALID_GRADES
        .iter()
        .map(|(letter, points)| GradeScaleEntry {
            letter: (*letter).to_string(),
            points: *points,
        })
        .collect()
}

pub fn day_name_id(day: i64) -> &'static str {
    match day {
        1 => "Senin",
        2 => "Selasa",
        3 => "Rabu",
        4 => "Kamis",
        5 => "Jumat",
        6 => "Sabtu",
        _ => "Lainnya",
    }
}
