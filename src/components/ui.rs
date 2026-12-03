use leptos::prelude::*;

use crate::components::icons::{
    IconCalculator, IconCalendar, IconClose, IconKanban, IconSettings,
};
use crate::models::{Page, ToastItem, ToastKind};

#[component]
pub fn Sidebar(
    active_page: ReadSignal<Page>,
    set_active_page: WriteSignal<Page>,
    course_count: Signal<usize>,
    pending_task_count: Signal<usize>,
    notifications_enabled: Signal<bool>,
) -> impl IntoView {
    let nav_items = [
        (Page::Schedule, "Jadwal Kuliah"),
        (Page::Kanban, "Daftar Tugas"),
        (Page::Gpa, "Hitung IPK"),
        (Page::Settings, "Pengaturan"),
    ];

    view! {
        <aside class="sidebar glass">
            <div>
                <div class="brand">
                    <div class="brand-mark">
                        <span>"L"</span>
                        <span class="brand-dot"></span>
                    </div>
                    <div>
                        <div class="brand-title">"Lectra"</div>
                        <div class="brand-sub">"Jadwal & Tugas Kuliah"</div>
                    </div>
                </div>

                <div class="nav-section-label">"Menu"</div>
                <nav class="nav-list">
                    {nav_items
                        .into_iter()
                        .map(|(page, label)| {
                            let is_active = move || active_page.get() == page;
                            view! {
                                <button
                                    type="button"
                                    class=move || if is_active() { "nav-item active" } else { "nav-item" }
                                    on:click=move |_| set_active_page.set(page)
                                >
                                    {match page {
                                        Page::Schedule => view! { <IconCalendar /> }.into_any(),
                                        Page::Kanban => view! { <IconKanban /> }.into_any(),
                                        Page::Gpa => view! { <IconCalculator /> }.into_any(),
                                        Page::Settings => view! { <IconSettings /> }.into_any(),
                                    }}
                                    <span>{label}</span>
                                </button>
                            }
                        })
                        .collect_view()}
                </nav>
            </div>

            <div class="sidebar-footer">
                <div class="status-mini-card">
                    <div class="status-mini-row">
                        <span
                            class="live-dot"
                            style=move || {
                                if notifications_enabled.get() {
                                    "background-color: var(--emerald);"
                                } else {
                                    "background-color: var(--text-muted);"
                                }
                            }
                        ></span>
                        <span>
                            {move || {
                                if notifications_enabled.get() {
                                    "Pengingat aktif"
                                } else {
                                    "Pengingat mati"
                                }
                            }}
                        </span>
                    </div>
                    <div style="margin-top: 8px; display: flex; justify-content: space-between; font-size: 12px; color: var(--text-muted);">
                        <span>"Mata Kuliah"</span>
                        <span class="mono" style="color: var(--text-primary);">{move || course_count.get()}</span>
                    </div>
                    <div style="margin-top: 4px; display: flex; justify-content: space-between; font-size: 12px; color: var(--text-muted);">
                        <span>"Tugas Belum Selesai"</span>
                        <span class="mono" style="color: var(--text-primary);">{move || pending_task_count.get()}</span>
                    </div>
                </div>
            </div>
        </aside>
    }
}

#[component]
pub fn ErrorBanner(
    message: Signal<Option<String>>,
    on_retry: Callback<()>,
    on_dismiss: Callback<()>,
) -> impl IntoView {
    view! {
        <Show when=move || message.get().is_some()>
            <div class="error-banner" role="alert">
                <span>{move || message.get().unwrap_or_default()}</span>
                <div style="display: flex; gap: 8px; flex-shrink: 0;">
                    <button type="button" class="btn btn-sm" on:click=move |_| on_retry.run(())>
                        "Coba Lagi"
                    </button>
                    <button type="button" class="btn-icon" on:click=move |_| on_dismiss.run(())>
                        <IconClose />
                    </button>
                </div>
            </div>
        </Show>
    }
}

#[component]
pub fn LoadingState(label: &'static str) -> impl IntoView {
    view! {
        <div class="surface glass" style="padding: 36px 24px; text-align: center; color: var(--text-secondary);">
            {label}
        </div>
    }
}

#[component]
pub fn EmptyState(
    title: &'static str,
    description: &'static str,
    children: Children,
) -> impl IntoView {
    view! {
        <div class="empty-state glass">
            <div class="empty-title">{title}</div>
            <div class="empty-desc">{description}</div>
            <div style="margin-top: 8px; display: flex; gap: 8px; flex-wrap: wrap; justify-content: center;">
                {children()}
            </div>
        </div>
    }
}

#[component]
pub fn Modal(
    title: String,
    on_close: Callback<()>,
    children: Children,
) -> impl IntoView {
    view! {
        <div
            class="modal-backdrop"
            on:click=move |_| on_close.run(())
        >
            <div
                class="modal-panel glass"
                on:click=move |ev| ev.stop_propagation()
            >
                <div class="modal-header">
                    <h2 class="modal-title">{title}</h2>
                    <button type="button" class="btn-icon" on:click=move |_| on_close.run(())>
                        <IconClose />
                    </button>
                </div>
                {children()}
            </div>
        </div>
    }
}

#[component]
pub fn ToastHost(
    toasts: ReadSignal<Vec<ToastItem>>,
    on_dismiss: Callback<u64>,
) -> impl IntoView {
    view! {
        <div class="toast-stack" aria-live="polite">
            <For
                each=move || toasts.get()
                key=|t| t.id
                children=move |toast| {
                    let cls = match toast.kind {
                        ToastKind::Success => "toast glass success",
                        ToastKind::Error => "toast glass error",
                    };
                    let id = toast.id;
                    view! {
                        <div class=cls>
                            <span style="flex: 1;">{toast.message}</span>
                            <button
                                type="button"
                                class="btn-icon"
                                on:click=move |_| on_dismiss.run(id)
                            >
                                <IconClose />
                            </button>
                        </div>
                    }
                }
            />
        </div>
    }
}
