use std::collections::BTreeSet;

use chrono::{Datelike, Local, Timelike};
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::api;
use crate::components::icons::{
    IconClock, IconMapPin, IconPencil, IconPlus, IconTrash, IconUser,
};
use crate::components::ui::{EmptyState, LoadingState, Modal};
use crate::models::{
    day_name_id, Course, CourseInput, GradeScaleEntry, ToastKind, COURSE_COLOR_PRESETS,
};

fn parse_minutes(hhmm: &str) -> Option<i32> {
    let mut parts = hhmm.trim().split(':');
    let h: i32 = parts.next()?.parse().ok()?;
    let m: i32 = parts.next()?.parse().ok()?;
    Some(h * 60 + m)
}

fn format_remaining_minutes(mins: i32) -> String {
    if mins >= 60 {
        let h = mins / 60;
        let m = mins % 60;
        if m == 0 {
            format!("{h} jam")
        } else {
            format!("{h}j {m}m")
        }
    } else {
        format!("{mins} mnt")
    }
}

#[component]
pub fn SchedulePage(
    courses: ReadSignal<Vec<Course>>,
    grade_scales: ReadSignal<Vec<GradeScaleEntry>>,
    loading: ReadSignal<bool>,
    now_tick: ReadSignal<u64>,
    on_refresh: Callback<()>,
    on_toast: Callback<(ToastKind, String)>,
) -> impl IntoView {
    let (selected_semester, set_selected_semester) = signal::<Option<i64>>(None);
    let (detail_course, set_detail_course) = signal::<Option<Course>>(None);
    let (show_modal, set_show_modal) = signal(false);
    let (editing_id, set_editing_id) = signal::<Option<i64>>(None);
    let (saving, set_saving) = signal(false);
    let (form_error, set_form_error) = signal::<Option<String>>(None);

    // Form fields
    let (f_code, set_f_code) = signal(String::new());
    let (f_name, set_f_name) = signal(String::new());
    let (f_sks, set_f_sks) = signal("3".to_string());
    let (f_semester, set_f_semester) = signal("1".to_string());
    let (f_day, set_f_day) = signal("1".to_string());
    let (f_start, set_f_start) = signal("08:00".to_string());
    let (f_end, set_f_end) = signal("10:30".to_string());
    let (f_room, set_f_room) = signal(String::new());
    let (f_lecturer, set_f_lecturer) = signal(String::new());
    let (f_color, set_f_color) = signal("#38BDF8".to_string());
    let (f_grade, set_f_grade) = signal(String::new());

    let open_create = move |_| {
        set_editing_id.set(None);
        set_f_code.set(String::new());
        set_f_name.set(String::new());
        set_f_sks.set("3".to_string());
        set_f_semester.set(
            selected_semester
                .get_untracked()
                .map(|s| s.to_string())
                .unwrap_or_else(|| "1".to_string()),
        );
        set_f_day.set("1".to_string());
        set_f_start.set("08:00".to_string());
        set_f_end.set("10:30".to_string());
        set_f_room.set(String::new());
        set_f_lecturer.set(String::new());
        set_f_color.set("#38BDF8".to_string());
        set_f_grade.set(String::new());
        set_form_error.set(None);
        set_show_modal.set(true);
    };

    let open_edit = move |course: Course| {
        set_editing_id.set(Some(course.id));
        set_f_code.set(course.code);
        set_f_name.set(course.name);
        set_f_sks.set(course.sks.to_string());
        set_f_semester.set(course.semester.to_string());
        set_f_day.set(course.day_of_week.to_string());
        set_f_start.set(course.start_time);
        set_f_end.set(course.end_time);
        set_f_room.set(course.room);
        set_f_lecturer.set(course.lecturer);
        set_f_color.set(course.color);
        set_f_grade.set(course.grade.unwrap_or_default());
        set_form_error.set(None);
        set_show_modal.set(true);
    };

    let submit_form = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if saving.get_untracked() {
            return;
        }

        let sks = match f_sks.get_untracked().trim().parse::<i64>() {
            Ok(v) if (1..=12).contains(&v) => v,
            _ => {
                set_form_error.set(Some("SKS harus berupa angka 1 sampai 12".into()));
                return;
            }
        };
        let semester = match f_semester.get_untracked().trim().parse::<i64>() {
            Ok(v) if (1..=14).contains(&v) => v,
            _ => {
                set_form_error.set(Some("Semester harus berupa angka 1 sampai 14".into()));
                return;
            }
        };
        let day_of_week = match f_day.get_untracked().trim().parse::<i64>() {
            Ok(v) if (1..=6).contains(&v) => v,
            _ => {
                set_form_error.set(Some("Hari kuliah harus Senin sampai Sabtu".into()));
                return;
            }
        };

        let grade_val = f_grade.get_untracked().trim().to_string();
        let input = CourseInput {
            code: f_code.get_untracked(),
            name: f_name.get_untracked(),
            sks,
            lecturer: f_lecturer.get_untracked(),
            room: f_room.get_untracked(),
            day_of_week,
            start_time: f_start.get_untracked(),
            end_time: f_end.get_untracked(),
            color: f_color.get_untracked(),
            semester,
            grade: if grade_val.is_empty() {
                None
            } else {
                Some(grade_val)
            },
        };

        let edit_target = editing_id.get_untracked();
        set_saving.set(true);
        set_form_error.set(None);

        spawn_local(async move {
            let res = match edit_target {
                Some(id) => api::update_course(id, input).await,
                None => api::create_course(input).await,
            };
            set_saving.set(false);
            match res {
                Ok(_) => {
                    set_show_modal.set(false);
                    on_refresh.run(());
                    let msg = if edit_target.is_some() {
                        "Mata kuliah diperbarui"
                    } else {
                        "Mata kuliah ditambahkan"
                    };
                    on_toast.run((ToastKind::Success, msg.into()));
                }
                Err(err) => {
                    set_form_error.set(Some(err.message));
                }
            }
        });
    };

    let handle_delete = move |id: i64, name: String| {
        spawn_local(async move {
            match api::delete_course(id).await {
                Ok(()) => {
                    on_refresh.run(());
                    on_toast.run((ToastKind::Success, format!("Menghapus {name}")));
                }
                Err(err) => {
                    on_toast.run((ToastKind::Error, err.message));
                }
            }
        });
    };

    let handle_seed = move |_| {
        spawn_local(async move {
            match api::seed_demo_data().await {
                Ok(()) => {
                    on_refresh.run(());
                    on_toast.run((ToastKind::Success, "Data contoh kuliah dimuat".into()));
                }
                Err(err) => {
                    on_toast.run((ToastKind::Error, err.message));
                }
            }
        });
    };

    let semesters = Signal::derive(move || {
        let mut set = BTreeSet::new();
        for c in courses.get() {
            set.insert(c.semester);
        }
        set.into_iter().collect::<Vec<_>>()
    });

    let filtered_courses = Signal::derive(move || {
        let all = courses.get();
        match selected_semester.get() {
            Some(sem) => all.into_iter().filter(|c| c.semester == sem).collect(),
            None => all,
        }
    });

    let live_status = Signal::derive(move || {
        let _tick = now_tick.get();
        let now = Local::now();
        let today_weekday = i64::from(now.weekday().number_from_monday());
        let now_mins = (now.hour() as i32) * 60 + (now.minute() as i32);

        let list = filtered_courses.get();
        let mut ongoing: Option<(Course, i32)> = None;
        let mut next_up: Option<(Course, i32)> = None;

        for c in list {
            if c.day_of_week != today_weekday {
                continue;
            }
            let Some(start_m) = parse_minutes(&c.start_time) else {
                continue;
            };
            let Some(end_m) = parse_minutes(&c.end_time) else {
                continue;
            };

            if start_m <= now_mins && now_mins < end_m {
                ongoing = Some((c, end_m - now_mins));
            } else if start_m > now_mins {
                let diff = start_m - now_mins;
                match &next_up {
                    Some((_, best_diff)) if diff >= *best_diff => {}
                    _ => next_up = Some((c, diff)),
                }
            }
        }

        (today_weekday, now.format("%H:%M").to_string(), ongoing, next_up)
    });

    view! {
        <div class="page-container">
            <div class="page-header">
                <div>
                    <h1 class="page-title">"Jadwal Kuliah Mingguan"</h1>
                    <p class="page-subtitle">
                        {move || {
                            let (wd, time_str, _, _) = live_status.get();
                            let total_sks: i64 = filtered_courses.get().iter().map(|c| c.sks).sum();
                            let count = filtered_courses.get().len();
                            format!(
                                "{}, {} · {} mata kuliah · {} SKS",
                                day_name_id(wd),
                                time_str,
                                count,
                                total_sks
                            )
                        }}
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

                    <button type="button" class="btn btn-primary" on:click=open_create>
                        <IconPlus />
                        <span>"Tambah Mata Kuliah"</span>
                    </button>
                </div>
            </div>

            // Live class indicators
            <div class="live-grid">
                {move || {
                    let (_, _, ongoing, next_up) = live_status.get();
                    let ongoing_card = match ongoing {
                        Some((course, rem)) => view! {
                            <div class="live-card glass active-now">
                                <div>
                                    <div class="live-card-tag">
                                        <span class="live-dot"></span>
                                        <span>"Sedang Berlangsung"</span>
                                    </div>
                                    <div class="live-card-title">{format!("{} · {}", course.code, course.name)}</div>
                                    <div class="live-card-meta">
                                        {format!(
                                            "{} - {} · {} · {}",
                                            course.start_time,
                                            course.end_time,
                                            if course.room.is_empty() { "Tanpa ruang" } else { &course.room },
                                            if course.lecturer.is_empty() { "Tanpa dosen" } else { &course.lecturer }
                                        )}
                                    </div>
                                </div>
                                <div class="live-countdown">
                                    <div class="live-countdown-val mono">{format_remaining_minutes(rem)}</div>
                                    <div class="live-countdown-sub">"tersisa"</div>
                                </div>
                            </div>
                        }.into_any(),
                        None => view! {
                            <div class="live-card glass">
                                <div>
                                    <div class="live-card-tag">"Sedang Berlangsung"</div>
                                    <div class="live-card-title" style="color: var(--text-secondary);">
                                        "Tidak ada kelas saat ini"
                                    </div>
                                    <div class="live-card-meta">"Menunggu jam kuliah berikutnya"</div>
                                </div>
                            </div>
                        }.into_any(),
                    };

                    let next_card = match next_up {
                        Some((course, rem)) => view! {
                            <div class="live-card glass">
                                <div>
                                    <div class="live-card-tag" style="color: var(--accent);">
                                        <span>"Kelas Berikutnya Hari Ini"</span>
                                    </div>
                                    <div class="live-card-title">{format!("{} · {}", course.code, course.name)}</div>
                                    <div class="live-card-meta">
                                        {format!(
                                            "Mulai {} · {}",
                                            course.start_time,
                                            if course.room.is_empty() { "Ruang belum diisi" } else { &course.room }
                                        )}
                                    </div>
                                </div>
                                <div class="live-countdown">
                                    <div class="live-countdown-val mono" style="color: var(--accent);">
                                        {format_remaining_minutes(rem)}
                                    </div>
                                    <div class="live-countdown-sub">"lagi"</div>
                                </div>
                            </div>
                        }.into_any(),
                        None => view! {
                            <div class="live-card glass">
                                <div>
                                    <div class="live-card-tag">"Kelas Berikutnya Hari Ini"</div>
                                    <div class="live-card-title" style="color: var(--text-secondary);">
                                        "Tidak ada kelas lagi hari ini"
                                    </div>
                                    <div class="live-card-meta">"Buka menu Daftar Tugas untuk melihat tugas yang perlu dikerjakan"</div>
                                </div>
                            </div>
                        }.into_any(),
                    };

                    view! {
                        {ongoing_card}
                        {next_card}
                    }
                }}
            </div>

            // Main grid or empty/loading state
            {move || {
                if loading.get() && courses.get().is_empty() {
                    return view! { <LoadingState label="Memuat jadwal kuliah..." /> }.into_any();
                }

                let list = filtered_courses.get();
                if list.is_empty() {
                    return view! {
                        <EmptyState
                            title="Belum ada jadwal kuliah"
                            description="Tambahkan jadwal mata kuliah agar kalender mingguan, pengingat kelas, dan hitung IPK bisa langsung dipakai."
                        >
                            <button type="button" class="btn btn-primary" on:click=open_create>
                                <IconPlus />
                                <span>"Tambah Mata Kuliah"</span>
                            </button>
                            <Show when=move || courses.get().is_empty()>
                                <button type="button" class="btn" on:click=handle_seed>
                                    <span>"Muat Data Contoh"</span>
                                </button>
                            </Show>
                        </EmptyState>
                    }.into_any();
                }

                let (today_wd, _, _, _) = live_status.get();
                let days = [1_i64, 2, 3, 4, 5, 6];

                view! {
                    <div class="schedule-grid">
                        {days
                            .into_iter()
                            .map(|day| {
                                let mut day_courses: Vec<Course> = list
                                    .iter()
                                    .filter(|c| c.day_of_week == day)
                                    .cloned()
                                    .collect();
                                day_courses.sort_by(|a, b| a.start_time.cmp(&b.start_time));
                                let count = day_courses.len();
                                let col_class = if day == today_wd {
                                    "day-column glass today"
                                } else {
                                    "day-column glass"
                                };

                                view! {
                                    <div class=col_class>
                                        <div class="day-header">
                                            <span class="day-title">{day_name_id(day)}</span>
                                            <span class="day-count mono">{format!("{count}")}</span>
                                        </div>

                                        {if day_courses.is_empty() {
                                            view! {
                                                <div style="padding: 24px 8px; text-align: center; font-size: 12px; color: var(--text-muted);">
                                                    "Tidak ada kelas"
                                                </div>
                                            }.into_any()
                                        } else {
                                            day_courses
                                                .into_iter()
                                                .map(|course| {
                                                    let c_detail = course.clone();
                                                    let border_style = format!("border-left-color: {};", course.color);
                                                    let room_label = if course.room.trim().is_empty() {
                                                        "Ruang belum diisi".to_string()
                                                    } else {
                                                        course.room.clone()
                                                    };

                                                    view! {
                                                        <button
                                                            type="button"
                                                            class="course-card"
                                                            style=border_style
                                                            on:click=move |_| set_detail_course.set(Some(c_detail.clone()))
                                                        >
                                                            <div class="course-name">{course.name.clone()}</div>

                                                            <div class="course-meta-row mono">
                                                                <IconClock />
                                                                <span>{format!("{} - {}", course.start_time, course.end_time)}</span>
                                                            </div>

                                                            <div class="course-meta-row">
                                                                <IconMapPin />
                                                                <span>{room_label}</span>
                                                            </div>
                                                        </button>
                                                    }
                                                })
                                                .collect_view()
                                                .into_any()
                                        }}
                                    </div>
                                }
                            })
                            .collect_view()}
                    </div>
                }.into_any()
            }}

            <Show when=move || detail_course.get().is_some()>
                {move || {
                    detail_course.get().map(|course| {
                        let c_edit = course.clone();
                        let c_id = course.id;
                        let c_name = course.name.clone();
                        let color_dot = format!(
                            "width: 10px; height: 10px; border-radius: 9999px; background-color: {}; flex-shrink: 0;",
                            course.color
                        );
                        let room_text = if course.room.trim().is_empty() {
                            "Belum diisi".to_string()
                        } else {
                            course.room.clone()
                        };
                        let lecturer_text = if course.lecturer.trim().is_empty() {
                            "Belum diisi".to_string()
                        } else {
                            course.lecturer.clone()
                        };
                        let grade_text = course.grade.clone().unwrap_or_else(|| "Belum ada nilai".into());

                        view! {
                            <Modal
                                title="Detail Mata Kuliah".to_string()
                                on_close=Callback::new(move |_| set_detail_course.set(None))
                            >
                                <div class="modal-body">
                                    <div style="display: flex; align-items: center; gap: 10px;">
                                        <span style=color_dot></span>
                                        <div>
                                            <div style="font-size: 16px; font-weight: 600; color: var(--text-primary);">
                                                {course.name.clone()}
                                            </div>
                                            <div class="mono" style="font-size: 12px; color: var(--text-secondary); margin-top: 2px;">
                                                {course.code.clone()}
                                            </div>
                                        </div>
                                    </div>

                                    <div class="detail-list">
                                        <div class="detail-row">
                                            <span class="detail-label">
                                                <IconClock />
                                                <span>"Jadwal"</span>
                                            </span>
                                            <span class="detail-value mono">
                                                {format!("{}, {} - {}", day_name_id(course.day_of_week), course.start_time, course.end_time)}
                                            </span>
                                        </div>
                                        <div class="detail-row">
                                            <span class="detail-label">
                                                <IconMapPin />
                                                <span>"Lokasi"</span>
                                            </span>
                                            <span class="detail-value">{room_text}</span>
                                        </div>
                                        <div class="detail-row">
                                            <span class="detail-label">
                                                <IconUser />
                                                <span>"Dosen"</span>
                                            </span>
                                            <span class="detail-value">{lecturer_text}</span>
                                        </div>
                                        <div class="detail-row">
                                            <span class="detail-label"><span>"Beban SKS"</span></span>
                                            <span class="detail-value mono">{format!("{} SKS", course.sks)}</span>
                                        </div>
                                        <div class="detail-row">
                                            <span class="detail-label"><span>"Semester"</span></span>
                                            <span class="detail-value mono">{format!("Semester {}", course.semester)}</span>
                                        </div>
                                        <div class="detail-row">
                                            <span class="detail-label"><span>"Nilai"</span></span>
                                            <span class="detail-value mono">{grade_text}</span>
                                        </div>
                                    </div>
                                </div>

                                <div class="modal-footer" style="justify-content: space-between;">
                                    <button
                                        type="button"
                                        class="btn btn-danger"
                                        on:click=move |_| {
                                            set_detail_course.set(None);
                                            handle_delete(c_id, c_name.clone());
                                        }
                                    >
                                        <IconTrash />
                                        <span>"Hapus"</span>
                                    </button>
                                    <div style="display: flex; gap: 8px;">
                                        <button
                                            type="button"
                                            class="btn"
                                            on:click=move |_| set_detail_course.set(None)
                                        >
                                            "Tutup"
                                        </button>
                                        <button
                                            type="button"
                                            class="btn btn-primary"
                                            on:click=move |_| {
                                                set_detail_course.set(None);
                                                open_edit(c_edit.clone());
                                            }
                                        >
                                            <IconPencil />
                                            <span>"Ubah"</span>
                                        </button>
                                    </div>
                                </div>
                            </Modal>
                        }
                    })
                }}
            </Show>

            <Show when=move || show_modal.get()>
                <Modal
                    title=if editing_id.get().is_some() {
                        "Edit Mata Kuliah".to_string()
                    } else {
                        "Tambah Mata Kuliah".to_string()
                    }
                    on_close=Callback::new(move |_| set_show_modal.set(false))
                >
                    <form on:submit=submit_form>
                        <div class="modal-body">
                            <Show when=move || form_error.get().is_some()>
                                <div class="error-banner" style="padding: 8px 12px;">
                                    <span>{move || form_error.get().unwrap_or_default()}</span>
                                </div>
                            </Show>

                            <div class="form-grid-2">
                                <div class="field">
                                    <label class="field-label">"Kode Mata Kuliah"</label>
                                    <input
                                        type="text"
                                        class="input"
                                        placeholder="IF301"
                                        required
                                        prop:value=f_code
                                        on:input=move |ev| set_f_code.set(event_target_value(&ev))
                                    />
                                </div>
                                <div class="field">
                                    <label class="field-label">"Semester"</label>
                                    <input
                                        type="number"
                                        min="1"
                                        max="14"
                                        class="input mono"
                                        required
                                        prop:value=f_semester
                                        on:input=move |ev| set_f_semester.set(event_target_value(&ev))
                                    />
                                </div>
                            </div>

                            <div class="field">
                                <label class="field-label">"Nama Mata Kuliah"</label>
                                <input
                                    type="text"
                                    class="input"
                                    placeholder="Algoritma & Struktur Data"
                                    required
                                    prop:value=f_name
                                    on:input=move |ev| set_f_name.set(event_target_value(&ev))
                                />
                            </div>

                            <div class="form-grid-2">
                                <div class="field">
                                    <label class="field-label">"Hari"</label>
                                    <select
                                        class="select"
                                        prop:value=f_day
                                        on:change=move |ev| set_f_day.set(event_target_value(&ev))
                                    >
                                        <option value="1">"Senin"</option>
                                        <option value="2">"Selasa"</option>
                                        <option value="3">"Rabu"</option>
                                        <option value="4">"Kamis"</option>
                                        <option value="5">"Jumat"</option>
                                        <option value="6">"Sabtu"</option>
                                    </select>
                                </div>
                                <div class="field">
                                    <label class="field-label">"Jumlah SKS"</label>
                                    <input
                                        type="number"
                                        min="1"
                                        max="12"
                                        class="input mono"
                                        required
                                        prop:value=f_sks
                                        on:input=move |ev| set_f_sks.set(event_target_value(&ev))
                                    />
                                </div>
                            </div>

                            <div class="form-grid-2">
                                <div class="field">
                                    <label class="field-label">"Jam Mulai (HH:MM)"</label>
                                    <input
                                        type="time"
                                        class="input mono"
                                        required
                                        prop:value=f_start
                                        on:input=move |ev| set_f_start.set(event_target_value(&ev))
                                    />
                                </div>
                                <div class="field">
                                    <label class="field-label">"Jam Selesai (HH:MM)"</label>
                                    <input
                                        type="time"
                                        class="input mono"
                                        required
                                        prop:value=f_end
                                        on:input=move |ev| set_f_end.set(event_target_value(&ev))
                                    />
                                </div>
                            </div>

                            <div class="form-grid-2">
                                <div class="field">
                                    <label class="field-label">"Ruangan"</label>
                                    <input
                                        type="text"
                                        class="input"
                                        placeholder="R. 304 / Lab 2"
                                        prop:value=f_room
                                        on:input=move |ev| set_f_room.set(event_target_value(&ev))
                                    />
                                </div>
                                <div class="field">
                                    <label class="field-label">"Nilai (Opsional)"</label>
                                    <select
                                        class="select"
                                        prop:value=f_grade
                                        on:change=move |ev| set_f_grade.set(event_target_value(&ev))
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
                                </div>
                            </div>

                            <div class="field">
                                <label class="field-label">"Dosen Pengampu"</label>
                                <input
                                    type="text"
                                    class="input"
                                    placeholder="Dr. Hendra Wijaya"
                                    prop:value=f_lecturer
                                    on:input=move |ev| set_f_lecturer.set(event_target_value(&ev))
                                />
                            </div>

                            <div class="field">
                                <label class="field-label">"Warna Penanda"</label>
                                <div class="color-swatches">
                                    {COURSE_COLOR_PRESETS
                                        .iter()
                                        .map(|(hex, label)| {
                                            let hex_str = (*hex).to_string();
                                            let hex_click = hex_str.clone();
                                            let is_sel = move || f_color.get().eq_ignore_ascii_case(&hex_str);
                                            view! {
                                                <button
                                                    type="button"
                                                    class=move || if is_sel() { "color-swatch selected" } else { "color-swatch" }
                                                    style=format!("background-color: {hex};")
                                                    title=*label
                                                    on:click=move |_| set_f_color.set(hex_click.clone())
                                                ></button>
                                            }
                                        })
                                        .collect_view()}
                                    <input
                                        type="text"
                                        class="input mono"
                                        style="width: 100px; height: 28px;"
                                        prop:value=f_color
                                        on:input=move |ev| set_f_color.set(event_target_value(&ev))
                                    />
                                </div>
                            </div>
                        </div>

                        <div class="modal-footer">
                            <button
                                type="button"
                                class="btn"
                                on:click=move |_| set_show_modal.set(false)
                            >
                                "Batal"
                            </button>
                            <button
                                type="submit"
                                class="btn btn-primary"
                                disabled=move || saving.get()
                            >
                                {move || if saving.get() { "Menyimpan..." } else { "Simpan" }}
                            </button>
                        </div>
                    </form>
                </Modal>
            </Show>
        </div>
    }
}
