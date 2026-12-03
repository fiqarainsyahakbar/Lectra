use chrono::{Local, NaiveDateTime};
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::api;
use crate::components::icons::{
    IconChevronLeft, IconChevronRight, IconClock, IconPencil, IconPlus, IconSearch, IconTrash,
};
use crate::components::ui::{EmptyState, LoadingState, Modal};
use crate::models::{Course, Task, TaskInput, TaskPriority, TaskStatus, ToastKind};

fn parse_due(raw: &str) -> Option<NaiveDateTime> {
    let trimmed = raw.trim();
    NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%dT%H:%M")
        .or_else(|_| NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%dT%H:%M:%S"))
        .or_else(|_| NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%d %H:%M"))
        .ok()
}

fn deadline_badge(task: &Task, now: NaiveDateTime) -> Option<(&'static str, &'static str)> {
    if task.status == TaskStatus::Done {
        return None;
    }
    let due_dt = task.due_date.as_deref().and_then(parse_due)?;
    let secs = (due_dt - now).num_seconds();
    if secs < 0 {
        Some(("Terlambat", "badge badge-rose"))
    } else if secs <= 2 * 3600 {
        Some(("Kurang 2 Jam", "badge badge-rose"))
    } else if secs <= 24 * 3600 {
        Some(("Kurang 24 Jam", "badge badge-amber"))
    } else {
        None
    }
}

fn status_label_id(status: TaskStatus) -> &'static str {
    match status {
        TaskStatus::Todo => "Belum Dikerjakan",
        TaskStatus::InProgress => "Sedang Dikerjakan",
        TaskStatus::Done => "Selesai",
    }
}

fn priority_label_id(priority: TaskPriority) -> &'static str {
    match priority {
        TaskPriority::High => "Tinggi",
        TaskPriority::Medium => "Sedang",
        TaskPriority::Low => "Rendah",
    }
}

fn format_due_display(raw: &str) -> String {
    if let Some(dt) = parse_due(raw) {
        dt.format("%d/%m/%Y %H:%M").to_string()
    } else {
        raw.to_string()
    }
}

fn to_datetime_local_value(raw: &str) -> String {
    if let Some(dt) = parse_due(raw) {
        dt.format("%Y-%m-%dT%H:%M").to_string()
    } else {
        raw.to_string()
    }
}

#[component]
pub fn KanbanPage(
    tasks: ReadSignal<Vec<Task>>,
    courses: ReadSignal<Vec<Course>>,
    loading: ReadSignal<bool>,
    now_tick: ReadSignal<u64>,
    on_refresh: Callback<()>,
    on_toast: Callback<(ToastKind, String)>,
) -> impl IntoView {
    let (search_query, set_search_query) = signal(String::new());
    let (filter_course, set_filter_course) = signal::<Option<i64>>(None);
    let (filter_priority, set_filter_priority) = signal::<Option<TaskPriority>>(None);

    let (dragging_task_id, set_dragging_task_id) = signal::<Option<i64>>(None);
    let (drag_over_col, set_drag_over_col) = signal::<Option<TaskStatus>>(None);
    let (pending_move, set_pending_move) = signal::<Option<(Task, TaskStatus)>>(None);
    let (moving_confirm, set_moving_confirm) = signal(false);

    let (show_modal, set_show_modal) = signal(false);
    let (editing_id, set_editing_id) = signal::<Option<i64>>(None);
    let (saving, set_saving) = signal(false);
    let (form_error, set_form_error) = signal::<Option<String>>(None);

    let (f_title, set_f_title) = signal(String::new());
    let (f_desc, set_f_desc) = signal(String::new());
    let (f_course_id, set_f_course_id) = signal(String::new());
    let (f_priority, set_f_priority) = signal("Medium".to_string());
    let (f_status, set_f_status) = signal("todo".to_string());
    let (f_due, set_f_due) = signal(String::new());

    let open_create = move |initial_status: TaskStatus| {
        set_editing_id.set(None);
        set_f_title.set(String::new());
        set_f_desc.set(String::new());
        set_f_course_id.set(
            filter_course
                .get_untracked()
                .map(|c| c.to_string())
                .unwrap_or_default(),
        );
        set_f_priority.set("Medium".to_string());
        set_f_status.set(initial_status.as_str().to_string());
        set_f_due.set(String::new());
        set_form_error.set(None);
        set_show_modal.set(true);
    };

    let open_edit = move |task: Task| {
        set_editing_id.set(Some(task.id));
        set_f_title.set(task.title);
        set_f_desc.set(task.description);
        set_f_course_id.set(task.course_id.map(|c| c.to_string()).unwrap_or_default());
        set_f_priority.set(task.priority.as_str().to_string());
        set_f_status.set(task.status.as_str().to_string());
        set_f_due.set(
            task.due_date
                .as_deref()
                .map(to_datetime_local_value)
                .unwrap_or_default(),
        );
        set_form_error.set(None);
        set_show_modal.set(true);
    };

    let submit_form = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if saving.get_untracked() {
            return;
        }

        let cid_raw = f_course_id.get_untracked();
        let course_id = if cid_raw.trim().is_empty() {
            None
        } else {
            cid_raw.trim().parse::<i64>().ok()
        };

        let status = TaskStatus::from_db(&f_status.get_untracked()).unwrap_or(TaskStatus::Todo);
        let priority =
            TaskPriority::from_db(&f_priority.get_untracked()).unwrap_or(TaskPriority::Medium);
        let due_raw = f_due.get_untracked().trim().to_string();

        let input = TaskInput {
            course_id,
            title: f_title.get_untracked(),
            description: f_desc.get_untracked(),
            status,
            priority,
            due_date: if due_raw.is_empty() {
                None
            } else {
                Some(due_raw)
            },
        };

        let edit_target = editing_id.get_untracked();
        set_saving.set(true);
        set_form_error.set(None);

        spawn_local(async move {
            let res = match edit_target {
                Some(id) => api::update_task(id, input).await,
                None => api::create_task(input).await,
            };
            set_saving.set(false);
            match res {
                Ok(_) => {
                    set_show_modal.set(false);
                    on_refresh.run(());
                    let msg = if edit_target.is_some() {
                        "Tugas diperbarui"
                    } else {
                        "Tugas ditambahkan"
                    };
                    on_toast.run((ToastKind::Success, msg.into()));
                }
                Err(err) => {
                    set_form_error.set(Some(err.message));
                }
            }
        });
    };

    let handle_move = move |id: i64, new_status: TaskStatus| {
        spawn_local(async move {
            match api::update_task_status(id, new_status).await {
                Ok(_) => {
                    on_refresh.run(());
                }
                Err(err) => {
                    on_toast.run((ToastKind::Error, err.message));
                }
            }
        });
    };

    let handle_delete = move |id: i64, title: String| {
        spawn_local(async move {
            match api::delete_task(id).await {
                Ok(()) => {
                    on_refresh.run(());
                    on_toast.run((ToastKind::Success, format!("Menghapus tugas: {title}")));
                }
                Err(err) => {
                    on_toast.run((ToastKind::Error, err.message));
                }
            }
        });
    };

    let confirm_pending_move = move |_| {
        if moving_confirm.get_untracked() {
            return;
        }
        let Some((task, target_status)) = pending_move.get_untracked() else {
            return;
        };
        set_moving_confirm.set(true);
        spawn_local(async move {
            match api::update_task_status(task.id, target_status).await {
                Ok(_) => {
                    set_pending_move.set(None);
                    on_refresh.run(());
                    on_toast.run((
                        ToastKind::Success,
                        format!(
                            "\"{}\" dipindahkan ke {}",
                            task.title,
                            status_label_id(target_status)
                        ),
                    ));
                }
                Err(err) => {
                    on_toast.run((ToastKind::Error, err.message));
                }
            }
            set_moving_confirm.set(false);
        });
    };

    let filtered_tasks = Signal::derive(move || {
        let q = search_query.get().trim().to_lowercase();
        let fc = filter_course.get();
        let fp = filter_priority.get();

        tasks
            .get()
            .into_iter()
            .filter(|t| {
                if let Some(cid) = fc {
                    if t.course_id != Some(cid) {
                        return false;
                    }
                }
                if let Some(prio) = fp {
                    if t.priority != prio {
                        return false;
                    }
                }
                if !q.is_empty() {
                    let in_title = t.title.to_lowercase().contains(&q);
                    let in_desc = t.description.to_lowercase().contains(&q);
                    if !in_title && !in_desc {
                        return false;
                    }
                }
                true
            })
            .collect::<Vec<_>>()
    });

    view! {
        <div class="page-container">
            <div class="page-header">
                <div>
                    <h1 class="page-title">"Daftar Tugas Kuliah"</h1>
                    <p class="page-subtitle">
                        {move || {
                            let all = tasks.get();
                            let todo_c = all.iter().filter(|t| t.status == TaskStatus::Todo).count();
                            let prog_c = all.iter().filter(|t| t.status == TaskStatus::InProgress).count();
                            let done_c = all.iter().filter(|t| t.status == TaskStatus::Done).count();
                            format!("{todo_c} Belum Dikerjakan · {prog_c} Sedang Dikerjakan · {done_c} Selesai")
                        }}
                    </p>
                </div>

                <div class="header-actions">
                    <button
                        type="button"
                        class="btn btn-primary"
                        on:click=move |_| open_create(TaskStatus::Todo)
                    >
                        <IconPlus />
                        <span>"Tambah Tugas"</span>
                    </button>
                </div>
            </div>

            // Filter Bar
            <div class="filter-bar glass">
                <div class="input-icon-wrap">
                    <IconSearch />
                    <input
                        type="text"
                        class="input"
                        placeholder="Cari nama atau catatan tugas"
                        prop:value=search_query
                        on:input=move |ev| set_search_query.set(event_target_value(&ev))
                    />
                </div>

                <select
                    class="select"
                    style="width: auto; min-width: 190px;"
                    on:change=move |ev| {
                        let val = event_target_value(&ev);
                        if val.is_empty() {
                            set_filter_course.set(None);
                        } else if let Ok(id) = val.parse::<i64>() {
                            set_filter_course.set(Some(id));
                        }
                    }
                >
                    <option value="">"Semua Mata Kuliah"</option>
                    <For
                        each=move || courses.get()
                        key=|c| c.id
                        children=move |c| {
                            view! {
                                <option value=c.id.to_string()>
                                    {format!("{} — {}", c.code, c.name)}
                                </option>
                            }
                        }
                    />
                </select>

                <select
                    class="select"
                    style="width: auto; min-width: 150px;"
                    on:change=move |ev| {
                        let val = event_target_value(&ev);
                        set_filter_priority.set(TaskPriority::from_db(&val));
                    }
                >
                    <option value="">"Semua Prioritas"</option>
                    <option value="High">"Prioritas Tinggi"</option>
                    <option value="Medium">"Prioritas Sedang"</option>
                    <option value="Low">"Prioritas Rendah"</option>
                </select>
            </div>

            {move || {
                if loading.get() && tasks.get().is_empty() {
                    return view! { <LoadingState label="Memuat daftar tugas..." /> }.into_any();
                }

                if tasks.get().is_empty() {
                    return view! {
                        <EmptyState
                            title="Belum ada tugas"
                            description="Catat tugas kuliah atau tugas kelompok lengkap dengan batas waktunya agar pengingat bisa berjalan otomatis."
                        >
                            <button
                                type="button"
                                class="btn btn-primary"
                                on:click=move |_| open_create(TaskStatus::Todo)
                            >
                                <IconPlus />
                                <span>"Buat Tugas Pertama"</span>
                            </button>
                        </EmptyState>
                    }.into_any();
                }

                let _tick = now_tick.get();
                let now = Local::now().naive_local();
                let course_list = courses.get();
                let list = filtered_tasks.get();

                let columns = [TaskStatus::Todo, TaskStatus::InProgress, TaskStatus::Done];

                view! {
                    <div class="kanban-grid">
                        {columns
                            .into_iter()
                            .map(|col_status| {
                                let col_tasks: Vec<Task> = list
                                    .iter()
                                    .filter(|t| t.status == col_status)
                                    .cloned()
                                    .collect();
                                let count = col_tasks.len();

                                view! {
                                    <div
                                        class=move || {
                                            if drag_over_col.get() == Some(col_status) {
                                                "kanban-column glass drag-over"
                                            } else {
                                                "kanban-column glass"
                                            }
                                        }
                                        on:dragover=move |ev: leptos::ev::DragEvent| {
                                            ev.prevent_default();
                                            set_drag_over_col.set(Some(col_status));
                                        }
                                        on:dragleave=move |_| {
                                            if drag_over_col.get_untracked() == Some(col_status) {
                                                set_drag_over_col.set(None);
                                            }
                                        }
                                        on:drop=move |ev: leptos::ev::DragEvent| {
                                            ev.prevent_default();
                                            set_drag_over_col.set(None);
                                            if let Some(tid) = dragging_task_id.get_untracked() {
                                                set_dragging_task_id.set(None);
                                                if let Some(task) = tasks
                                                    .get_untracked()
                                                    .into_iter()
                                                    .find(|t| t.id == tid)
                                                {
                                                    if task.status != col_status {
                                                        set_pending_move.set(Some((task, col_status)));
                                                    }
                                                }
                                            }
                                        }
                                    >
                                        <div class="kanban-col-header">
                                            <span class="kanban-col-title">{status_label_id(col_status)}</span>
                                            <div style="display: flex; align-items: center; gap: 8px;">
                                                <span class="day-count mono">{count}</span>
                                                <button
                                                    type="button"
                                                    class="btn-icon"
                                                    title="Tambah ke kolom ini"
                                                    on:click=move |_| open_create(col_status)
                                                >
                                                    <IconPlus />
                                                </button>
                                            </div>
                                        </div>

                                        {if col_tasks.is_empty() {
                                            view! {
                                                <div style="padding: 28px 12px; text-align: center; font-size: 12px; color: var(--text-muted);">
                                                    "Tidak ada tugas"
                                                </div>
                                            }.into_any()
                                        } else {
                                            col_tasks
                                                .into_iter()
                                                .map(|task| {
                                                    let linked_course = task
                                                        .course_id
                                                        .and_then(|cid| course_list.iter().find(|c| c.id == cid).cloned());

                                                    let prio_badge_cls = match task.priority {
                                                        TaskPriority::High => "badge badge-rose",
                                                        TaskPriority::Medium => "badge badge-amber",
                                                        TaskPriority::Low => "badge badge-neutral",
                                                    };

                                                    let urgency = deadline_badge(&task, now);
                                                    let due_text = task.due_date.as_deref().map(format_due_display);

                                                    let prev_status = match task.status {
                                                        TaskStatus::Todo => None,
                                                        TaskStatus::InProgress => Some(TaskStatus::Todo),
                                                        TaskStatus::Done => Some(TaskStatus::InProgress),
                                                    };
                                                    let next_status = match task.status {
                                                        TaskStatus::Todo => Some(TaskStatus::InProgress),
                                                        TaskStatus::InProgress => Some(TaskStatus::Done),
                                                        TaskStatus::Done => None,
                                                    };

                                                    let t_id = task.id;
                                                    let t_title = task.title.clone();
                                                    let t_edit = task.clone();

                                                    view! {
                                                        <div
                                                            draggable="true"
                                                            class=move || {
                                                                if dragging_task_id.get() == Some(t_id) {
                                                                    "task-card dragging"
                                                                } else {
                                                                    "task-card"
                                                                }
                                                            }
                                                            on:dragstart=move |ev: leptos::ev::DragEvent| {
                                                                if let Some(dt) = ev.data_transfer() {
                                                                    let _ = dt.set_data("text/plain", &t_id.to_string());
                                                                }
                                                                set_dragging_task_id.set(Some(t_id));
                                                            }
                                                            on:dragend=move |_| {
                                                                set_dragging_task_id.set(None);
                                                                set_drag_over_col.set(None);
                                                            }
                                                        >
                                                            <div class="task-badges">
                                                                <span class=prio_badge_cls>{priority_label_id(task.priority)}</span>
                                                                {linked_course.map(|c| {
                                                                    let dot_style = format!("width: 6px; height: 6px; border-radius: 9999px; background-color: {};", c.color);
                                                                    view! {
                                                                        <span class="badge badge-neutral mono">
                                                                            <span style=dot_style></span>
                                                                            <span>{c.code}</span>
                                                                        </span>
                                                                    }
                                                                })}
                                                                {urgency.map(|(label, cls)| view! {
                                                                    <span class=cls>{label}</span>
                                                                })}
                                                            </div>

                                                            <div class="task-title">{task.title.clone()}</div>

                                                            {(!task.description.is_empty()).then(|| view! {
                                                                <div class="task-desc">{task.description.clone()}</div>
                                                            })}

                                                            {due_text.map(|dt| view! {
                                                                <div class="course-meta-row mono" style="font-size: 11px;">
                                                                    <IconClock />
                                                                    <span>{dt}</span>
                                                                </div>
                                                            })}

                                                            <div class="task-footer">
                                                                <div style="display: flex; align-items: center; gap: 4px;">
                                                                    {prev_status.map(|ps| view! {
                                                                        <button
                                                                            type="button"
                                                                            class="btn btn-sm"
                                                                            title=format!("Pindah ke {}", status_label_id(ps))
                                                                            on:click=move |_| handle_move(t_id, ps)
                                                                        >
                                                                            <IconChevronLeft />
                                                                        </button>
                                                                    })}
                                                                    {next_status.map(|ns| view! {
                                                                        <button
                                                                            type="button"
                                                                            class="btn btn-sm"
                                                                            title=format!("Pindah ke {}", status_label_id(ns))
                                                                            on:click=move |_| handle_move(t_id, ns)
                                                                        >
                                                                            <IconChevronRight />
                                                                        </button>
                                                                    })}
                                                                </div>

                                                                <div style="display: flex; align-items: center; gap: 2px;">
                                                                    <button
                                                                        type="button"
                                                                        class="btn-icon"
                                                                        title="Edit tugas"
                                                                        on:click=move |_| open_edit(t_edit.clone())
                                                                    >
                                                                        <IconPencil />
                                                                    </button>
                                                                    <button
                                                                        type="button"
                                                                        class="btn-icon danger"
                                                                        title="Hapus tugas"
                                                                        on:click=move |_| handle_delete(t_id, t_title.clone())
                                                                    >
                                                                        <IconTrash />
                                                                    </button>
                                                                </div>
                                                            </div>
                                                        </div>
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

            <Show when=move || pending_move.get().is_some()>
                {move || {
                    pending_move.get().map(|(task, target)| {
                        let from_label = status_label_id(task.status);
                        let to_label = status_label_id(target);
                        view! {
                            <Modal
                                title="Konfirmasi Pindah Status".to_string()
                                on_close=Callback::new(move |_| set_pending_move.set(None))
                            >
                                <div class="modal-body">
                                    <p style="margin: 0; color: var(--text-primary); font-weight: 500;">
                                        {task.title.clone()}
                                    </p>
                                    <p style="margin: 0; color: var(--text-secondary);">
                                        {format!("Pindahkan tugas ini dari \"{from_label}\" ke \"{to_label}\"?")}
                                    </p>
                                </div>
                                <div class="modal-footer">
                                    <button
                                        type="button"
                                        class="btn"
                                        disabled=move || moving_confirm.get()
                                        on:click=move |_| set_pending_move.set(None)
                                    >
                                        "Batal"
                                    </button>
                                    <button
                                        type="button"
                                        class="btn btn-primary"
                                        disabled=move || moving_confirm.get()
                                        on:click=confirm_pending_move
                                    >
                                        {move || if moving_confirm.get() { "Memindahkan..." } else { "Ya, Pindahkan" }}
                                    </button>
                                </div>
                            </Modal>
                        }
                    })
                }}
            </Show>

            <Show when=move || show_modal.get()>
                <Modal
                    title=if editing_id.get().is_some() {
                        "Edit Tugas".to_string()
                    } else {
                        "Tambah Tugas Baru".to_string()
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

                            <div class="field">
                                <label class="field-label">"Judul Tugas"</label>
                                <input
                                    type="text"
                                    class="input"
                                    placeholder="Implementasi B-Tree"
                                    required
                                    prop:value=f_title
                                    on:input=move |ev| set_f_title.set(event_target_value(&ev))
                                />
                            </div>

                            <div class="field">
                                <label class="field-label">"Catatan Tambahan (Opsional)"</label>
                                <textarea
                                    class="textarea"
                                    placeholder="Catatan pengerjaan, tautan referensi, atau materi yang perlu dipelajari"
                                    prop:value=f_desc
                                    on:input=move |ev| set_f_desc.set(event_target_value(&ev))
                                ></textarea>
                            </div>

                            <div class="form-grid-2">
                                <div class="field">
                                    <label class="field-label">"Mata Kuliah"</label>
                                    <select
                                        class="select"
                                        prop:value=f_course_id
                                        on:change=move |ev| set_f_course_id.set(event_target_value(&ev))
                                    >
                                        <option value="">"Umum (Tidak terkait mata kuliah)"</option>
                                        <For
                                            each=move || courses.get()
                                            key=|c| c.id
                                            children=move |c| {
                                                view! {
                                                    <option value=c.id.to_string()>
                                                        {format!("{} — {}", c.code, c.name)}
                                                    </option>
                                                }
                                            }
                                        />
                                    </select>
                                </div>

                                <div class="field">
                                    <label class="field-label">"Prioritas"</label>
                                    <select
                                        class="select"
                                        prop:value=f_priority
                                        on:change=move |ev| set_f_priority.set(event_target_value(&ev))
                                    >
                                        <option value="High">"Tinggi"</option>
                                        <option value="Medium">"Sedang"</option>
                                        <option value="Low">"Rendah"</option>
                                    </select>
                                </div>
                            </div>

                            <div class="form-grid-2">
                                <div class="field">
                                    <label class="field-label">"Status"</label>
                                    <select
                                        class="select"
                                        prop:value=f_status
                                        on:change=move |ev| set_f_status.set(event_target_value(&ev))
                                    >
                                        <option value="todo">"Belum Dikerjakan"</option>
                                        <option value="in_progress">"Sedang Dikerjakan"</option>
                                        <option value="done">"Selesai"</option>
                                    </select>
                                </div>

                                <div class="field">
                                    <label class="field-label">"Batas Waktu (Opsional)"</label>
                                    <input
                                        type="datetime-local"
                                        class="input mono"
                                        prop:value=f_due
                                        on:input=move |ev| set_f_due.set(event_target_value(&ev))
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
