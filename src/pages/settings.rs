use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::api;
use crate::components::icons::IconBell;
use crate::components::ui::Modal;
use crate::models::{AppSettings, GradeScaleEntry, ToastKind};
use crate::theme::{apply_theme_to_dom, THEME_ACCENT_PRESETS};

#[component]
pub fn SettingsPage(
    settings: ReadSignal<AppSettings>,
    set_settings: WriteSignal<AppSettings>,
    grade_scales: ReadSignal<Vec<GradeScaleEntry>>,
    set_grade_scales: WriteSignal<Vec<GradeScaleEntry>>,
    has_courses: Signal<bool>,
    on_refresh: Callback<()>,
    on_toast: Callback<(ToastKind, String)>,
) -> impl IntoView {
    let (draft, set_draft) = signal(settings.get_untracked());
    let (scale_draft, set_scale_draft) = signal(grade_scales.get_untracked());
    let (saving, set_saving) = signal(false);
    let (saving_scales, set_saving_scales) = signal(false);
    let (testing, set_testing) = signal(false);
    let (confirm_shutdown, set_confirm_shutdown) = signal(false);

    Effect::new(move |_| {
        set_draft.set(settings.get());
    });

    Effect::new(move |_| {
        set_scale_draft.set(grade_scales.get());
    });

    // Live-preview theme and glass customization while editing
    Effect::new(move |_| {
        apply_theme_to_dom(&draft.get());
    });

    on_cleanup(move || {
        apply_theme_to_dom(&settings.get_untracked());
    });

    let save_settings = move |_| {
        if saving.get_untracked() {
            return;
        }
        let payload = draft.get_untracked();
        if !(1..=120).contains(&payload.class_reminder_minutes) {
            on_toast.run((
                ToastKind::Error,
                "Menit pengingat kelas harus antara 1 sampai 120".into(),
            ));
            return;
        }

        set_saving.set(true);
        spawn_local(async move {
            match api::update_settings(payload).await {
                Ok(updated) => {
                    set_settings.set(updated);
                    on_toast.run((ToastKind::Success, "Pengaturan disimpan".into()));
                }
                Err(err) => {
                    on_toast.run((ToastKind::Error, err.message));
                }
            }
            set_saving.set(false);
        });
    };

    let reset_appearance = move |_| {
        let def = AppSettings::default();
        set_draft.update(|d| {
            d.theme_mode = def.theme_mode;
            d.accent_color = def.accent_color;
            d.glass_blur = def.glass_blur;
            d.glass_opacity = def.glass_opacity;
            d.bg_style = def.bg_style;
        });
        on_toast.run((
            ToastKind::Success,
            "Tampilan dikembalikan ke bawaan. Klik Simpan Pengaturan untuk menyimpan.".into(),
        ));
    };

    let save_grade_scales = move |_| {
        if saving_scales.get_untracked() {
            return;
        }
        let entries = scale_draft.get_untracked();
        set_saving_scales.set(true);
        spawn_local(async move {
            match api::update_grade_scales(entries).await {
                Ok(updated) => {
                    set_grade_scales.set(updated);
                    on_toast.run((ToastKind::Success, "Aturan bobot nilai disimpan".into()));
                }
                Err(err) => {
                    on_toast.run((ToastKind::Error, err.message));
                }
            }
            set_saving_scales.set(false);
        });
    };

    let reset_grade_scales = move |_| {
        if saving_scales.get_untracked() {
            return;
        }
        set_saving_scales.set(true);
        spawn_local(async move {
            match api::reset_grade_scales().await {
                Ok(updated) => {
                    set_grade_scales.set(updated);
                    on_toast.run((
                        ToastKind::Success,
                        "Bobot nilai dikembalikan ke standar".into(),
                    ));
                }
                Err(err) => {
                    on_toast.run((ToastKind::Error, err.message));
                }
            }
            set_saving_scales.set(false);
        });
    };

    let execute_shutdown = move |_| {
        spawn_local(async move {
            if let Err(err) = api::shutdown_app().await {
                on_toast.run((ToastKind::Error, err.message));
            }
        });
    };

    let trigger_test_notif = move |_| {
        if testing.get_untracked() {
            return;
        }
        set_testing.set(true);
        spawn_local(async move {
            match api::send_test_notification().await {
                Ok(()) => {
                    on_toast.run((
                        ToastKind::Success,
                        "Notifikasi uji coba dikirim ke layar".into(),
                    ));
                }
                Err(err) => {
                    on_toast.run((ToastKind::Error, err.message));
                }
            }
            set_testing.set(false);
        });
    };

    let handle_seed = move |_| {
        spawn_local(async move {
            match api::seed_demo_data().await {
                Ok(()) => {
                    on_refresh.run(());
                    on_toast.run((ToastKind::Success, "Data contoh berhasil dimuat".into()));
                }
                Err(err) => {
                    on_toast.run((ToastKind::Error, err.message));
                }
            }
        });
    };

    view! {
        <div class="page-container">
            <div class="page-header">
                <div>
                    <h1 class="page-title">"Pengaturan Tampilan & Pengingat"</h1>
                    <p class="page-subtitle">
                        "Ubah tema gelap atau terang, atur tampilan kaca, dan sesuaikan pengingat jadwal."
                    </p>
                </div>

                <div class="header-actions">
                    <button
                        type="button"
                        class="btn"
                        disabled=move || testing.get()
                        on:click=trigger_test_notif
                    >
                        <IconBell />
                        <span>{move || if testing.get() { "Mengirim..." } else { "Tes Notifikasi" }}</span>
                    </button>
                    <button
                        type="button"
                        class="btn btn-primary"
                        disabled=move || saving.get()
                        on:click=save_settings
                    >
                        {move || if saving.get() { "Menyimpan..." } else { "Simpan Pengaturan" }}
                    </button>
                </div>
            </div>

            // Tampilan & Kustomisasi
            <div class="surface glass">
                <div class="setting-row">
                    <div>
                        <div class="setting-title">"Tema Aplikasi"</div>
                        <div class="setting-desc">
                            "Pilih tampilan Gelap untuk belajar malam atau Terang untuk ruangan cerah."
                        </div>
                    </div>
                    <div class="segmented">
                        <button
                            type="button"
                            class=move || {
                                if draft.get().theme_mode != "light" {
                                    "segmented-btn active"
                                } else {
                                    "segmented-btn"
                                }
                            }
                            on:click=move |_| set_draft.update(|d| d.theme_mode = "dark".into())
                        >
                            "Gelap"
                        </button>
                        <button
                            type="button"
                            class=move || {
                                if draft.get().theme_mode == "light" {
                                    "segmented-btn active"
                                } else {
                                    "segmented-btn"
                                }
                            }
                            on:click=move |_| set_draft.update(|d| d.theme_mode = "light".into())
                        >
                            "Terang"
                        </button>
                    </div>
                </div>

                <div class="setting-row">
                    <div>
                        <div class="setting-title">"Warna Utama"</div>
                        <div class="setting-desc">
                            "Pilih warna sorotan tombol, menu aktif, dan penanda penting."
                        </div>
                    </div>
                    <div class="color-swatches">
                        {THEME_ACCENT_PRESETS
                            .iter()
                            .map(|(hex, label)| {
                                let hex_str = (*hex).to_string();
                                let hex_click = hex_str.clone();
                                let is_sel = move || draft.get().accent_color.eq_ignore_ascii_case(&hex_str);
                                view! {
                                    <button
                                        type="button"
                                        class=move || if is_sel() { "color-swatch selected" } else { "color-swatch" }
                                        style=format!("background-color: {hex};")
                                        title=*label
                                        on:click=move |_| {
                                            set_draft.update(|d| d.accent_color = hex_click.clone());
                                        }
                                    ></button>
                                }
                            })
                            .collect_view()}
                        <input
                            type="color"
                            style="width: 30px; height: 28px; border: 1px solid var(--border-strong); border-radius: 6px; background: transparent; cursor: pointer; padding: 0;"
                            prop:value=move || draft.get().accent_color
                            on:input=move |ev| {
                                let val = event_target_value(&ev).to_uppercase();
                                set_draft.update(|d| d.accent_color = val);
                            }
                        />
                    </div>
                </div>

                <div class="setting-row">
                    <div>
                        <div class="setting-title">"Efek Buram Kaca"</div>
                        <div class="setting-desc">
                            "Atur seberapa lembut latar belakang di balik panel kaca."
                        </div>
                    </div>
                    <div style="display: flex; align-items: center; gap: 12px;">
                        <input
                            type="range"
                            min="4"
                            max="32"
                            class="range-input"
                            prop:value=move || draft.get().glass_blur.to_string()
                            on:input=move |ev| {
                                if let Ok(v) = event_target_value(&ev).parse::<i64>() {
                                    set_draft.update(|d| d.glass_blur = v);
                                }
                            }
                        />
                        <span class="mono" style="width: 44px; text-align: right; font-size: 12px; color: var(--text-secondary);">
                            {move || format!("{}px", draft.get().glass_blur)}
                        </span>
                    </div>
                </div>

                <div class="setting-row">
                    <div>
                        <div class="setting-title">"Ketebalan Kaca"</div>
                        <div class="setting-desc">
                            "Atur tingkat kepekatan permukaan kartu agar tetap mudah dibaca."
                        </div>
                    </div>
                    <div style="display: flex; align-items: center; gap: 12px;">
                        <input
                            type="range"
                            min="4"
                            max="35"
                            class="range-input"
                            prop:value=move || draft.get().glass_opacity.to_string()
                            on:input=move |ev| {
                                if let Ok(v) = event_target_value(&ev).parse::<i64>() {
                                    set_draft.update(|d| d.glass_opacity = v);
                                }
                            }
                        />
                        <span class="mono" style="width: 44px; text-align: right; font-size: 12px; color: var(--text-secondary);">
                            {move || format!("{}%", draft.get().glass_opacity)}
                        </span>
                    </div>
                </div>

                <div class="setting-row">
                    <div>
                        <div class="setting-title">"Gaya Latar Belakang"</div>
                        <div class="setting-desc">
                            "Pilih pola latar di belakang kartu kaca sesuai selera Anda."
                        </div>
                    </div>
                    <div style="display: flex; align-items: center; gap: 8px; flex-wrap: wrap;">
                        <div class="segmented">
                            <button
                                type="button"
                                class=move || if draft.get().bg_style == "grid" { "segmented-btn active" } else { "segmented-btn" }
                                on:click=move |_| set_draft.update(|d| d.bg_style = "grid".into())
                            >
                                "Garis Kotak"
                            </button>
                            <button
                                type="button"
                                class=move || if draft.get().bg_style == "aurora" { "segmented-btn active" } else { "segmented-btn" }
                                on:click=move |_| set_draft.update(|d| d.bg_style = "aurora".into())
                            >
                                "Cahaya Lembut"
                            </button>
                            <button
                                type="button"
                                class=move || if draft.get().bg_style == "plain" { "segmented-btn active" } else { "segmented-btn" }
                                on:click=move |_| set_draft.update(|d| d.bg_style = "plain".into())
                            >
                                "Polos"
                            </button>
                        </div>
                        <button type="button" class="btn btn-sm" on:click=reset_appearance>
                            "Reset"
                        </button>
                    </div>
                </div>
            </div>

            // Pengingat & Baki Sistem
            <div class="surface glass">
                <div class="setting-row">
                    <div>
                        <div class="setting-title">"Nyalakan Pengingat di Layar"</div>
                        <div class="setting-desc">
                            "Tampilkan notifikasi Windows saat jam kuliah atau batas waktu tugas sudah dekat."
                        </div>
                    </div>
                    <button
                        type="button"
                        class=move || if draft.get().notifications_enabled { "toggle on" } else { "toggle" }
                        on:click=move |_| {
                            set_draft.update(|d| d.notifications_enabled = !d.notifications_enabled);
                        }
                    >
                        <span class="toggle-knob"></span>
                    </button>
                </div>

                <div class="setting-row">
                    <div>
                        <div class="setting-title">"Ingatkan Sebelum Kelas Mulai"</div>
                        <div class="setting-desc">
                            "Berapa menit sebelum jam kuliah dimulai pengingat akan muncul."
                        </div>
                    </div>
                    <div style="display: flex; align-items: center; gap: 8px;">
                        <input
                            type="number"
                            min="1"
                            max="120"
                            class="input mono"
                            style="width: 90px; text-align: right;"
                            prop:value=move || draft.get().class_reminder_minutes.to_string()
                            on:input=move |ev| {
                                if let Ok(v) = event_target_value(&ev).trim().parse::<i64>() {
                                    set_draft.update(|d| d.class_reminder_minutes = v);
                                }
                            }
                        />
                        <span style="font-size: 12px; color: var(--text-secondary);">"menit"</span>
                    </div>
                </div>

                <div class="setting-row">
                    <div>
                        <div class="setting-title">"Ingatkan Tugas 1 Hari Sebelumnya"</div>
                        <div class="setting-desc">
                            "Kirim pengingat 24 jam sebelum batas waktu tugas yang belum selesai."
                        </div>
                    </div>
                    <button
                        type="button"
                        class=move || if draft.get().task_reminder_24h { "toggle on" } else { "toggle" }
                        on:click=move |_| {
                            set_draft.update(|d| d.task_reminder_24h = !d.task_reminder_24h);
                        }
                    >
                        <span class="toggle-knob"></span>
                    </button>
                </div>

                <div class="setting-row">
                    <div>
                        <div class="setting-title">"Ingatkan Tugas 2 Jam Sebelumnya"</div>
                        <div class="setting-desc">
                            "Kirim peringatan tambahan saat batas waktu tugas tinggal kurang dari 2 jam."
                        </div>
                    </div>
                    <button
                        type="button"
                        class=move || if draft.get().task_reminder_2h { "toggle on" } else { "toggle" }
                        on:click=move |_| {
                            set_draft.update(|d| d.task_reminder_2h = !d.task_reminder_2h);
                        }
                    >
                        <span class="toggle-knob"></span>
                    </button>
                </div>

                <div class="setting-row">
                    <div>
                        <div class="setting-title">"Tetap Jalan di Baki Sistem (Tray) Saat Ditutup"</div>
                        <div class="setting-desc">
                            "Menutup jendela selalu menyembunyikan Lectra ke pojok kanan bawah taskbar agar pengingat tetap aktif."
                        </div>
                    </div>
                    <span class="badge badge-emerald">"Selalu Aktif"</span>
                </div>

                <div class="setting-row">
                    <div>
                        <div class="setting-title">"Jalankan Otomatis Saat Perangkat Dinyalakan"</div>
                        <div class="setting-desc">
                            "Membuka Lectra secara diam-diam di latar belakang saat Windows menyala tanpa memunculkan jendela."
                        </div>
                    </div>
                    <button
                        type="button"
                        class=move || if draft.get().start_on_boot { "toggle on" } else { "toggle" }
                        on:click=move |_| {
                            set_draft.update(|d| d.start_on_boot = !d.start_on_boot);
                        }
                    >
                        <span class="toggle-knob"></span>
                    </button>
                </div>
            </div>

            // Aturan Bobot Nilai
            <div class="surface glass">
                <div class="setting-row">
                    <div>
                        <div class="setting-title">"Aturan Bobot Nilai"</div>
                        <div class="setting-desc">
                            "Sesuaikan angka bobot untuk tiap huruf nilai sesuai aturan kampus Anda (skala 0.00 sampai 4.00)."
                        </div>
                    </div>
                    <div style="display: flex; gap: 8px; flex-wrap: wrap;">
                        <button
                            type="button"
                            class="btn btn-sm"
                            disabled=move || saving_scales.get()
                            on:click=reset_grade_scales
                        >
                            "Kembalikan Standar"
                        </button>
                        <button
                            type="button"
                            class="btn btn-sm btn-accent"
                            disabled=move || saving_scales.get()
                            on:click=save_grade_scales
                        >
                            {move || if saving_scales.get() { "Menyimpan..." } else { "Simpan Bobot" }}
                        </button>
                    </div>
                </div>

                <div style="padding: 16px 20px; display: grid; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: 10px;">
                    {move || {
                        scale_draft
                            .get()
                            .into_iter()
                            .enumerate()
                            .map(|(idx, entry)| {
                                view! {
                                    <div style="display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 8px 10px; border: 1px solid var(--border-subtle); border-radius: 8px; background-color: var(--bg-inner);">
                                        <span class="mono" style="font-weight: 600; font-size: 13px;">{entry.letter}</span>
                                        <input
                                            type="number"
                                            step="0.05"
                                            min="0"
                                            max="4"
                                            class="input mono"
                                            style="width: 78px; height: 30px; text-align: right; padding: 4px 8px;"
                                            prop:value=format!("{:.2}", entry.points)
                                            on:change=move |ev| {
                                                if let Ok(val) = event_target_value(&ev).trim().parse::<f64>() {
                                                    set_scale_draft.update(|list| {
                                                        if let Some(item) = list.get_mut(idx) {
                                                            item.points = val.clamp(0.0, 4.0);
                                                        }
                                                    });
                                                }
                                            }
                                        />
                                    </div>
                                }
                            })
                            .collect_view()
                    }}
                </div>
            </div>

            <div class="surface glass" style="padding: 18px 20px; display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 16px;">
                <div>
                    <div class="setting-title">"Contoh Jadwal & Tugas"</div>
                    <div class="setting-desc">
                        "Isi 5 contoh mata kuliah dan 3 contoh tugas jika daftar Anda masih kosong."
                    </div>
                </div>
                <button
                    type="button"
                    class="btn"
                    disabled=move || has_courses.get()
                    on:click=handle_seed
                >
                    {move || if has_courses.get() { "Sudah Terisi" } else { "Muat Data Contoh" }}
                </button>
            </div>

            <div class="surface glass" style="padding: 18px 20px; display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 16px;">
                <div>
                    <div class="setting-title">"Matikan Aplikasi Sepenuhnya"</div>
                    <div class="setting-desc">
                        "Hentikan Lectra termasuk pengingat jadwal yang berjalan di latar belakang."
                    </div>
                </div>
                <button
                    type="button"
                    class="btn btn-danger"
                    on:click=move |_| set_confirm_shutdown.set(true)
                >
                    "Matikan Aplikasi"
                </button>
            </div>

            <Show when=move || confirm_shutdown.get()>
                <Modal
                    title="Matikan Lectra?".to_string()
                    on_close=Callback::new(move |_| set_confirm_shutdown.set(false))
                >
                    <div class="modal-body">
                        <p style="margin: 0; color: var(--text-secondary);">
                            "Aplikasi akan berhenti sepenuhnya dan pengingat jadwal kuliah serta tugas tidak akan muncul sampai Anda membukanya lagi."
                        </p>
                    </div>
                    <div class="modal-footer">
                        <button
                            type="button"
                            class="btn"
                            on:click=move |_| set_confirm_shutdown.set(false)
                        >
                            "Batal"
                        </button>
                        <button
                            type="button"
                            class="btn btn-danger"
                            on:click=execute_shutdown
                        >
                            "Ya, Matikan"
                        </button>
                    </div>
                </Modal>
            </Show>
        </div>
    }
}
