use std::collections::{BTreeMap, BTreeSet};

use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::api;
use crate::components::ui::{EmptyState, LoadingState};
use crate::models::{
    grade_to_points_with_scales, Course, GpaSummary, GradeOverride, GradeScaleEntry, ToastKind,
};

#[component]
pub fn GpaPage(
    courses: ReadSignal<Vec<Course>>,
    grade_scales: ReadSignal<Vec<GradeScaleEntry>>,
    loading: ReadSignal<bool>,
    on_refresh: Callback<()>,
    on_toast: Callback<(ToastKind, String)>,
) -> impl IntoView {
    let (selected_semester, set_selected_semester) = signal::<Option<i64>>(None);
    let (overrides_map, set_overrides_map) = signal::<BTreeMap<i64, Option<String>>>(BTreeMap::new());
    let (gpa_summary, set_gpa_summary) = signal::<Option<GpaSummary>>(None);
    let (calc_loading, set_calc_loading) = signal(false);
    let (saving_all, set_saving_all) = signal(false);

    // Recompute via Tauri backend `calculate_gpa` whenever courses, grade scales, semester filter, or overrides change.
    Effect::new(move |_| {
        let _courses = courses.get();
        let _scales = grade_scales.get();
        let sem = selected_semester.get();
        let map = overrides_map.get();
        let overrides: Vec<GradeOverride> = map
            .into_iter()
            .map(|(course_id, grade)| GradeOverride { course_id, grade })
            .collect();

        set_calc_loading.set(true);
        spawn_local(async move {
            match api::calculate_gpa(sem, overrides).await {
                Ok(summary) => {
                    set_gpa_summary.set(Some(summary));
                }
                Err(err) => {
                    on_toast.run((ToastKind::Error, err.message));
                }
            }
            set_calc_loading.set(false);
        });
    });

    let semesters = Signal::derive(move || {
        let mut set = BTreeSet::new();
        for c in courses.get() {
            set.insert(c.semester);
        }
        set.into_iter().collect::<Vec<_>>()
    });

    let visible_courses = Signal::derive(move || {
        let mut list: Vec<Course> = match selected_semester.get() {
            Some(sem) => courses
                .get()
                .into_iter()
                .filter(|c| c.semester == sem)
                .collect(),
            None => courses.get(),
        };
        list.sort_by(|a, b| a.semester.cmp(&b.semester).then_with(|| a.code.cmp(&b.code)));
        list
    });

    let has_pending_overrides = Signal::derive(move || !overrides_map.get().is_empty());

    let save_single_grade = move |course_id: i64, grade: Option<String>| {
        spawn_local(async move {
            match api::update_course_grade(course_id, grade).await {
                Ok(_) => {
                    set_overrides_map.update(|m| {
                        m.remove(&course_id);
                    });
                    on_refresh.run(());
                    on_toast.run((ToastKind::Success, "Nilai mata kuliah disimpan".into()));
                }
                Err(err) => {
                    on_toast.run((ToastKind::Error, err.message));
                }
            }
        });
    };

    let save_all_overrides = move |_| {
        if saving_all.get_untracked() {
            return;
        }
        let entries: Vec<(i64, Option<String>)> = overrides_map.get_untracked().into_iter().collect();
        if entries.is_empty() {
            return;
        }

        set_saving_all.set(true);
        spawn_local(async move {
            let mut failed: Option<String> = None;
            for (id, grade) in entries {
                if let Err(err) = api::update_course_grade(id, grade).await {
                    failed = Some(err.message);
                    break;
                }
            }
            set_saving_all.set(false);
            if let Some(msg) = failed {
                on_toast.run((ToastKind::Error, msg));
            } else {
                set_overrides_map.set(BTreeMap::new());
                on_refresh.run(());
                on_toast.run((ToastKind::Success, "Semua perubahan nilai disimpan".into()));
            }
        });
    };

    view! {
        <div class="page-container">
            <div class="page-header">
                <div>
                    <h1 class="page-title">"Hitung SKS & Simulasi IPK"</h1>
                    <p class="page-subtitle">
                        "Coba ubah perkiraan nilai untuk melihat perubahan IPS dan IPK sebelum disimpan."
                    </p>
                </div>

                <div class="header-actions">
                    <select
                        class="select"
                        style="width: auto; min-width: 164px;"
                        on:change=move |ev| {
                            let val = event_target_value(&ev);
                            if val.is_empty() {
                                set_selected_semester.set(None);
                            } else if let Ok(s) = val.parse::<i64>() {
                                set_selected_semester.set(Some(s));
                            }
                        }
                    >
                        <option value="" selected=move || selected_semester.get().is_none()>
                            "Semua Semester"
                        </option>
                        <For
                            each=move || semesters.get()
                            key=|s| *s
                            children=move |sem| {
                                view! {
                                    <option
                                        value=sem.to_string()
                                        selected=move || selected_semester.get() == Some(sem)
                                    >
                                        {format!("Semester {sem}")}
                                    </option>
                                }
                            }
                        />
                    </select>

                    <Show when=move || has_pending_overrides.get()>
                        <button
                            type="button"
                            class="btn"
                            on:click=move |_| set_overrides_map.set(BTreeMap::new())
                        >
                            "Reset Simulasi"
                        </button>
                        <button
                            type="button"
                            class="btn btn-primary"
                            disabled=move || saving_all.get()
                            on:click=save_all_overrides
                        >
                            {move || if saving_all.get() { "Menyimpan..." } else { "Simpan Semua Nilai" }}
                        </button>
                    </Show>
                </div>
            </div>

            // Summary Stat Cards
            <div class="stat-grid">
                <div class="stat-card glass">
                    <div class="stat-label">"IPK Keseluruhan"</div>
                    <div class="stat-value mono">
                        {move || {
                            gpa_summary
                                .get()
                                .map(|s| format!("{:.2}", s.ipk))
                                .unwrap_or_else(|| "0.00".into())
                        }}
                    </div>
                    <div class="stat-meta">
                        {move || {
                            if has_pending_overrides.get() {
                                "Sedang mencoba simulasi"
                            } else if calc_loading.get() {
                                "Menghitung..."
                            } else {
                                "Skala nilai 4.00"
                            }
                        }}
                    </div>
                </div>

                <div class="stat-card glass">
                    <div class="stat-label">
                        {move || match selected_semester.get() {
                            Some(sem) => format!("IPS Semester {sem}"),
                            None => "Rata-rata IPS".to_string(),
                        }}
                    </div>
                    <div class="stat-value mono" style="color: var(--accent);">
                        {move || {
                            gpa_summary
                                .get()
                                .map(|s| format!("{:.2}", s.selected_ips))
                                .unwrap_or_else(|| "0.00".into())
                        }}
                    </div>
                    <div class="stat-meta">
                        {move || {
                            gpa_summary
                                .get()
                                .map(|s| format!("{} SKS di tampilan ini", s.selected_sks))
                                .unwrap_or_else(|| "0 SKS".into())
                        }}
                    </div>
                </div>

                <div class="stat-card glass">
                    <div class="stat-label">"SKS Sudah Dinilai"</div>
                    <div class="stat-value mono">
                        {move || {
                            gpa_summary
                                .get()
                                .map(|s| s.graded_sks_all.to_string())
                                .unwrap_or_else(|| "0".into())
                        }}
                    </div>
                    <div class="stat-meta">
                        {move || {
                            gpa_summary
                                .get()
                                .map(|s| format!("Dari total {} SKS yang diambil", s.total_sks_all))
                                .unwrap_or_else(|| "Dari total 0 SKS".into())
                        }}
                    </div>
                </div>

                <div class="stat-card glass">
                    <div class="stat-label">"Jumlah Semester"</div>
                    <div class="stat-value mono">{move || semesters.get().len()}</div>
                    <div class="stat-meta">"Tersimpan di aplikasi"</div>
                </div>
            </div>

            {move || {
                if loading.get() && courses.get().is_empty() {
                    return view! { <LoadingState label="Memuat data mata kuliah..." /> }.into_any();
                }

                if courses.get().is_empty() {
                    return view! {
                        <EmptyState
                            title="Belum ada mata kuliah"
                            description="Tambahkan mata kuliah di menu Jadwal Kuliah terlebih dahulu agar SKS dan nilai bisa dihitung."
                        >
                            <span></span>
                        </EmptyState>
                    }.into_any();
                }

                view! {
                    <>
                        // Semester Breakdown Strip
                        <Show when=move || gpa_summary.get().map(|s| !s.semesters.is_empty()).unwrap_or(false)>
                            <div style="display: flex; gap: 12px; flex-wrap: wrap;">
                                {move || {
                                    gpa_summary
                                        .get()
                                        .map(|s| s.semesters)
                                        .unwrap_or_default()
                                        .into_iter()
                                        .map(|sem| {
                                            let is_sel = selected_semester.get() == Some(sem.semester);
                                            let sem_num = sem.semester;
                                            let border = if is_sel {
                                                "padding: 12px 16px; min-width: 170px; cursor: pointer; --glass-edge-light: rgba(56, 189, 248, 0.72); --glass-tint-top: rgba(56, 189, 248, 0.16); text-align: left;"
                                            } else {
                                                "padding: 12px 16px; min-width: 170px; cursor: pointer; text-align: left;"
                                            };
                                            view! {
                                                <button
                                                    type="button"
                                                    class="surface glass"
                                                    style=border
                                                    on:click=move |_| {
                                                        if selected_semester.get_untracked() == Some(sem_num) {
                                                            set_selected_semester.set(None);
                                                        } else {
                                                            set_selected_semester.set(Some(sem_num));
                                                        }
                                                    }
                                                >
                                                    <div style="display: flex; justify-content: space-between; gap: 16px; align-items: baseline;">
                                                        <span style="font-size: 12px; color: var(--text-secondary);">
                                                            {format!("Semester {}", sem.semester)}
                                                        </span>
                                                        <span class="mono" style="font-size: 16px; font-weight: 600; color: var(--text-primary);">
                                                            {format!("{:.2}", sem.ips)}
                                                        </span>
                                                    </div>
                                                    <div class="mono" style="font-size: 11px; color: var(--text-muted); margin-top: 4px; text-align: left;">
                                                        {format!("{} / {} SKS · {} MK", sem.graded_sks, sem.total_sks, sem.course_count)}
                                                    </div>
                                                </button>
                                            }
                                        })
                                        .collect_view()
                                }}
                            </div>
                        </Show>

                        // Course Grades Table
                        <div class="table-wrap glass">
                            <table class="data-table">
                                <thead>
                                    <tr>
                                        <th>"Kode"</th>
                                        <th>"Mata Kuliah"</th>
                                        <th class="text-right">"Semester"</th>
                                        <th class="text-right">"SKS"</th>
                                        <th>"Nilai Asli"</th>
                                        <th>"Coba Nilai"</th>
                                        <th class="text-right">"Bobot"</th>
                                        <th class="text-right">"Simpan"</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    <For
                                        each=move || visible_courses.get()
                                        key=|c| c.id
                                        children=move |course| {
                                            let cid = course.id;
                                            let db_grade = course.grade.clone();
                                            let db_grade_for_diff = course.grade.clone();
                                            let sks = course.sks;

                                            let current_effective = Signal::derive(move || {
                                                overrides_map
                                                    .get()
                                                    .get(&cid)
                                                    .cloned()
                                                    .unwrap_or_else(|| db_grade.clone())
                                            });

                                            let is_modified = Signal::derive(move || {
                                                overrides_map
                                                    .get()
                                                    .get(&cid)
                                                    .is_some_and(|ov| ov != &db_grade_for_diff)
                                            });

                                            let quality_points = Signal::derive(move || {
                                                let scales = grade_scales.get();
                                                current_effective
                                                    .get()
                                                    .as_deref()
                                                    .and_then(|g| grade_to_points_with_scales(g, &scales))
                                                    .map(|pts| format!("{:.2}", pts * (sks as f64)))
                                                    .unwrap_or_else(|| "-".to_string())
                                            });

                                            view! {
                                                <tr>
                                                    <td class="mono" style="color: var(--text-secondary);">{course.code.clone()}</td>
                                                    <td style="font-weight: 500;">{course.name.clone()}</td>
                                                    <td class="text-right mono">{course.semester}</td>
                                                    <td class="text-right mono">{course.sks}</td>
                                                    <td class="mono" style="color: var(--text-secondary);">
                                                        {course.grade.clone().unwrap_or_else(|| "-".to_string())}
                                                    </td>
                                                    <td>
                                                        <select
                                                            class="select mono"
                                                            style="width: 164px; height: 34px;"
                                                            prop:value=move || current_effective.get().unwrap_or_default()
                                                            on:change=move |ev| {
                                                                let val = event_target_value(&ev);
                                                                let next = if val.is_empty() { None } else { Some(val) };
                                                                set_overrides_map.update(|m| {
                                                                    m.insert(cid, next);
                                                                });
                                                            }
                                                        >
                                                            <option value="">"Belum Ada Nilai"</option>
                                                            <For
                                                                each=move || grade_scales.get()
                                                                key=|s| s.letter.clone()
                                                                children=move |entry| {
                                                                    let val = entry.letter.clone();
                                                                    let label = format!("{} ({:.2})", entry.letter, entry.points);
                                                                    view! {
                                                                        <option value=val>{label}</option>
                                                                    }
                                                                }
                                                            />
                                                        </select>
                                                    </td>
                                                    <td class="text-right mono">{move || quality_points.get()}</td>
                                                    <td class="text-right">
                                                        <Show
                                                            when=move || is_modified.get()
                                                            fallback=|| view! {
                                                                <span style="font-size: 12px; color: var(--text-muted);">"Tersimpan"</span>
                                                            }
                                                        >
                                                            <button
                                                                type="button"
                                                                class="btn btn-sm btn-accent"
                                                                on:click=move |_| {
                                                                    save_single_grade(cid, current_effective.get_untracked())
                                                                }
                                                            >
                                                                "Simpan"
                                                            </button>
                                                        </Show>
                                                    </td>
                                                </tr>
                                            }
                                        }
                                    />
                                </tbody>
                            </table>
                        </div>

                        <div class="surface glass" style="padding: 14px 18px; display: flex; flex-wrap: wrap; gap: 12px; align-items: center; font-size: 12px; color: var(--text-secondary);">
                            <span style="color: var(--text-primary); font-weight: 500;">"Aturan Bobot Nilai:"</span>
                            <For
                                each=move || grade_scales.get()
                                key=|s| s.letter.clone()
                                children=move |entry| {
                                    view! {
                                        <span class="mono">{format!("{} = {:.2}", entry.letter, entry.points)}</span>
                                    }
                                }
                            />
                        </div>
                    </>
                }.into_any()
            }}
        </div>
    }
}
