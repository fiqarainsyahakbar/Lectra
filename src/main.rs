mod api;
mod components;
mod models;
mod pages;
mod theme;

use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::components::ui::{ErrorBanner, Sidebar, ToastHost};
use crate::models::{
    default_grade_scales, AppSettings, Course, GradeScaleEntry, Page, Task, TaskStatus, ToastItem,
    ToastKind,
};
use crate::pages::gpa::GpaPage;
use crate::pages::kanban::KanbanPage;
use crate::pages::schedule::SchedulePage;
use crate::pages::settings::SettingsPage;

#[component]
fn App() -> impl IntoView {
    let (active_page, set_active_page) = signal(Page::Schedule);
    let (courses, set_courses) = signal::<Vec<Course>>(Vec::new());
    let (tasks, set_tasks) = signal::<Vec<Task>>(Vec::new());
    let (settings, set_settings) = signal(AppSettings::default());
    let (grade_scales, set_grade_scales) = signal::<Vec<GradeScaleEntry>>(default_grade_scales());

    let (loading, set_loading) = signal(true);
    let (error_msg, set_error_msg) = signal::<Option<String>>(None);
    let (toasts, set_toasts) = signal::<Vec<ToastItem>>(Vec::new());
    let (next_toast_id, set_next_toast_id) = signal(1_u64);
    let (now_tick, set_now_tick) = signal(0_u64);

    let push_toast = Callback::new(move |(kind, message): (ToastKind, String)| {
        let id = next_toast_id.get_untracked();
        set_next_toast_id.set(id + 1);
        set_toasts.update(|list| {
            list.push(ToastItem { id, kind, message });
        });
        set_timeout(
            move || {
                set_toasts.update(|list| list.retain(|item| item.id != id));
            },
            Duration::from_secs(4),
        );
    });

    let dismiss_toast = Callback::new(move |id: u64| {
        set_toasts.update(|list| list.retain(|item| item.id != id));
    });

    let load_all = Callback::new(move |_: ()| {
        set_loading.set(true);
        set_error_msg.set(None);

        spawn_local(async move {
            let (courses_res, tasks_res, settings_res, scales_res) = futures_join_4(
                api::get_courses(),
                api::get_tasks(),
                api::get_settings(),
                api::get_grade_scales(),
            )
            .await;

            match courses_res {
                Ok(list) => set_courses.set(list),
                Err(err) => set_error_msg.set(Some(err.message)),
            }

            match tasks_res {
                Ok(list) => set_tasks.set(list),
                Err(err) => {
                    if error_msg.get_untracked().is_none() {
                        set_error_msg.set(Some(err.message));
                    }
                }
            }

            if let Ok(cfg) = settings_res {
                set_settings.set(cfg);
            }

            if let Ok(scales) = scales_res {
                set_grade_scales.set(scales);
            }

            set_loading.set(false);
        });
    });

    // Apply theme & optical glass variables whenever settings change
    Effect::new(move |_| {
        theme::apply_theme_to_dom(&settings.get());
    });

    // Initial load & live 30s ticker for class countdown and deadline badges
    Effect::new(move |_| {
        load_all.run(());
    });

    set_interval(
        move || {
            set_now_tick.update(|n| *n += 1);
        },
        Duration::from_secs(30),
    );

    let course_count = Signal::derive(move || courses.get().len());
    let has_courses = Signal::derive(move || !courses.get().is_empty());
    let pending_task_count = Signal::derive(move || {
        tasks
            .get()
            .iter()
            .filter(|t| t.status != TaskStatus::Done)
            .count()
    });
    let notifications_enabled = Signal::derive(move || settings.get().notifications_enabled);

    view! {
        <div class="scene-bg" aria-hidden="true">
            <div class="scene-grid"></div>
        </div>
        <div class="app-shell">
            <Sidebar
                active_page=active_page
                set_active_page=set_active_page
                course_count=course_count
                pending_task_count=pending_task_count
                notifications_enabled=notifications_enabled
            />

            <main class="main-area">
                <div class="page-container" style="margin-bottom: 16px;">
                    <ErrorBanner
                        message=Signal::derive(move || error_msg.get())
                        on_retry=load_all
                        on_dismiss=Callback::new(move |_| set_error_msg.set(None))
                    />
                </div>

                {move || match active_page.get() {
                    Page::Schedule => view! {
                        <SchedulePage
                            courses=courses
                            grade_scales=grade_scales
                            loading=loading
                            now_tick=now_tick
                            on_refresh=load_all
                            on_toast=push_toast
                        />
                    }.into_any(),
                    Page::Kanban => view! {
                        <KanbanPage
                            tasks=tasks
                            courses=courses
                            loading=loading
                            now_tick=now_tick
                            on_refresh=load_all
                            on_toast=push_toast
                        />
                    }.into_any(),
                    Page::Gpa => view! {
                        <GpaPage
                            courses=courses
                            grade_scales=grade_scales
                            loading=loading
                            on_refresh=load_all
                            on_toast=push_toast
                        />
                    }.into_any(),
                    Page::Settings => view! {
                        <SettingsPage
                            settings=settings
                            set_settings=set_settings
                            grade_scales=grade_scales
                            set_grade_scales=set_grade_scales
                            has_courses=has_courses
                            on_refresh=load_all
                            on_toast=push_toast
                        />
                    }.into_any(),
                }}
            </main>

            <ToastHost toasts=toasts on_dismiss=dismiss_toast />
        </div>
    }
}

async fn futures_join_4<A, B, C, D>(
    fa: impl std::future::Future<Output = A>,
    fb: impl std::future::Future<Output = B>,
    fc: impl std::future::Future<Output = C>,
    fd: impl std::future::Future<Output = D>,
) -> (A, B, C, D) {
    let a = fa.await;
    let b = fb.await;
    let c = fc.await;
    let d = fd.await;
    (a, b, c, d)
}

fn main() {
    mount_to_body(App);
}
