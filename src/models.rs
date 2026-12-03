pub use lectra_shared::{
    day_name_id, default_grade_scales, grade_to_points_with_scales, AppSettings, Course,
    CourseInput, GpaSummary, GradeOverride, GradeScaleEntry, Task, TaskInput, TaskPriority,
    TaskStatus,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Schedule,
    Kanban,
    Gpa,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastItem {
    pub id: u64,
    pub kind: ToastKind,
    pub message: String,
}

pub const COURSE_COLOR_PRESETS: &[(&str, &str)] = &[
    ("#38BDF8", "Biru Langit"),
    ("#34D399", "Zamrud"),
    ("#F59E0B", "Amber"),
    ("#FB7185", "Mawar"),
    ("#A78BFA", "Lavender"),
    ("#2DD4BF", "Teal"),
];
