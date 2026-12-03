use lectra_shared::AppSettings;
use wasm_bindgen::JsCast;

pub const THEME_ACCENT_PRESETS: &[(&str, &str)] = &[
    ("#38BDF8", "Biru Langit"),
    ("#10B981", "Zamrud"),
    ("#F59E0B", "Amber"),
    ("#FB7185", "Mawar"),
    ("#6366F1", "Indigo"),
    ("#14B8A6", "Teal"),
];

fn parse_hex_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let clean = hex.trim().strip_prefix('#')?;
    if clean.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&clean[0..2], 16).ok()?;
    let g = u8::from_str_radix(&clean[2..4], 16).ok()?;
    let b = u8::from_str_radix(&clean[4..6], 16).ok()?;
    Some((r, g, b))
}

pub fn apply_theme_to_dom(settings: &AppSettings) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(document) = window.document() else {
        return;
    };

    let is_light = settings.theme_mode.eq_ignore_ascii_case("light");

    if let Some(body) = document.body() {
        let classes = body.class_list();
        if is_light {
            let _ = classes.add_1("theme-light");
        } else {
            let _ = classes.remove_1("theme-light");
        }

        let _ = classes.remove_3("bg-grid", "bg-aurora", "bg-plain");
        match settings.bg_style.as_str() {
            "aurora" => {
                let _ = classes.add_1("bg-aurora");
            }
            "plain" => {
                let _ = classes.add_1("bg-plain");
            }
            _ => {
                let _ = classes.add_1("bg-grid");
            }
        }
    }

    if let Some(root_el) = document.document_element() {
        if let Ok(html_el) = root_el.dyn_into::<web_sys::HtmlElement>() {
            let style = html_el.style();

            let (r, g, b) = parse_hex_rgb(&settings.accent_color).unwrap_or((56, 189, 248));
            let accent_hex = format!("#{r:02X}{g:02X}{b:02X}");
            let accent_soft = if is_light {
                format!("rgba({r}, {g}, {b}, 0.14)")
            } else {
                format!("rgba({r}, {g}, {b}, 0.16)")
            };

            let blur = settings.glass_blur.clamp(0, 36);
            let opacity = settings.glass_opacity.clamp(2, 40) as f64 / 100.0;

            let (tint_top, tint_bottom) = if is_light {
                let top = (0.45 + opacity * 0.9).min(0.92);
                let bottom = (0.18 + opacity * 0.55).min(0.75);
                (
                    format!("rgba(255, 255, 255, {top:.3})"),
                    format!("rgba(255, 255, 255, {bottom:.3})"),
                )
            } else {
                let top = opacity.min(0.45);
                let bottom = (opacity * 0.32).min(0.22);
                (
                    format!("rgba(255, 255, 255, {top:.3})"),
                    format!("rgba(255, 255, 255, {bottom:.3})"),
                )
            };

            let _ = style.set_property("--accent", &accent_hex);
            let _ = style.set_property("--accent-soft", &accent_soft);
            let _ = style.set_property("--glass-blur", &format!("{blur}px"));
            let _ = style.set_property("--glass-tint-top", &tint_top);
            let _ = style.set_property("--glass-tint-bottom", &tint_bottom);
        }
    }
}
