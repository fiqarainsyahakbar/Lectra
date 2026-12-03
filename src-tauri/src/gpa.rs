use std::collections::{BTreeMap, HashMap};

use lectra_shared::{
    default_grade_scales, grade_to_points_with_scales, Course, GpaSummary, GradeOverride,
    GradeScaleEntry, SemesterGpa,
};

use crate::error::AppError;

pub fn calculate_gpa(
    courses: &[Course],
    selected_semester: Option<i64>,
    overrides: &[GradeOverride],
) -> Result<GpaSummary, AppError> {
    let defaults = default_grade_scales();
    calculate_gpa_with_scales(courses, selected_semester, overrides, &defaults)
}

/// Calculates cumulative IPK and per-semester IPS from courses using custom grade scales
/// and optional temporary grade overrides for simulation without mutating the database.
pub fn calculate_gpa_with_scales(
    courses: &[Course],
    selected_semester: Option<i64>,
    overrides: &[GradeOverride],
    scales: &[GradeScaleEntry],
) -> Result<GpaSummary, AppError> {
    let override_map: HashMap<i64, Option<String>> = overrides
        .iter()
        .map(|o| (o.course_id, o.grade.clone()))
        .collect();

    #[derive(Default)]
    struct Bucket {
        total_sks: i64,
        graded_sks: i64,
        total_points: f64,
        course_count: usize,
    }

    let mut by_semester: BTreeMap<i64, Bucket> = BTreeMap::new();
    let mut total_sks_all: i64 = 0;
    let mut graded_sks_all: i64 = 0;
    let mut total_points_all: f64 = 0.0;

    for course in courses {
        total_sks_all += course.sks;

        let effective_grade = override_map
            .get(&course.id)
            .cloned()
            .unwrap_or_else(|| course.grade.clone());

        let entry = by_semester.entry(course.semester).or_default();
        entry.total_sks += course.sks;
        entry.course_count += 1;

        if let Some(raw_grade) = effective_grade.as_deref() {
            let trimmed = raw_grade.trim();
            if !trimmed.is_empty() {
                let points = grade_to_points_with_scales(trimmed, scales).ok_or_else(|| {
                    AppError::Validation(format!("Nilai huruf tidak dikenali: {trimmed}"))
                })?;
                let weighted = points * (course.sks as f64);
                entry.graded_sks += course.sks;
                entry.total_points += weighted;
                graded_sks_all += course.sks;
                total_points_all += weighted;
            }
        }
    }

    let semesters: Vec<SemesterGpa> = by_semester
        .into_iter()
        .map(|(semester, b)| {
            let ips = if b.graded_sks > 0 {
                round_gpa(b.total_points / (b.graded_sks as f64))
            } else {
                0.0
            };
            SemesterGpa {
                semester,
                total_sks: b.total_sks,
                graded_sks: b.graded_sks,
                total_points: (b.total_points * 100.0).round() / 100.0,
                ips,
                course_count: b.course_count,
            }
        })
        .collect();

    let ipk = if graded_sks_all > 0 {
        round_gpa(total_points_all / (graded_sks_all as f64))
    } else {
        0.0
    };

    let (selected_ips, selected_sks) = match selected_semester {
        Some(sem) => semesters
            .iter()
            .find(|s| s.semester == sem)
            .map(|s| (s.ips, s.total_sks))
            .unwrap_or((0.0, 0)),
        None => (ipk, total_sks_all),
    };

    Ok(GpaSummary {
        total_sks_all,
        graded_sks_all,
        ipk,
        selected_semester,
        selected_ips,
        selected_sks,
        semesters,
    })
}

fn round_gpa(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}
