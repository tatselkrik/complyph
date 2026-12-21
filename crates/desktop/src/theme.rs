use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
};
use std::sync::Arc;

// The navigation rail is navy in both modes.
const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}
pub const NAVY_DEEP: Color32 = rgb(20, 43, 73);
pub const NAV_ACTIVE: Color32 = rgb(255, 212, 122);
pub const NAV_HOVER: Color32 = rgb(41, 71, 107);
pub const NAV_TEXT: Color32 = Color32::WHITE;
pub const NAV_MUTED: Color32 = rgb(185, 202, 220);

pub struct Palette {
    pub ink: Color32,
    pub body: Color32,
    pub canvas: Color32,
    pub surface: Color32,
    pub border: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub info_tint: Color32,
    pub outline: Color32,
    pub green: Color32,
    pub green_tint: Color32,
    pub amber: Color32,
    pub amber_tint: Color32,
    pub red: Color32,
    pub red_tint: Color32,
    pub primary: Color32,
    pub on_primary: Color32,
}
const LIGHT: Palette = Palette {
    ink: rgb(20, 43, 73),
    body: rgb(43, 64, 91),
    canvas: rgb(245, 247, 250),
    surface: Color32::WHITE,
    border: rgb(220, 226, 234),
    muted: rgb(82, 97, 116),
    accent: rgb(40, 85, 134),
    info_tint: rgb(229, 240, 255),
    outline: rgb(123, 139, 158),
    green: rgb(17, 105, 80),
    green_tint: rgb(223, 245, 237),
    amber: rgb(135, 72, 7),
    amber_tint: rgb(255, 241, 217),
    red: rgb(163, 54, 54),
    red_tint: rgb(248, 232, 226),
    primary: rgb(40, 85, 134),
    on_primary: Color32::WHITE,
};
const DARK: Palette = Palette {
    ink: rgb(232, 240, 250),
    body: rgb(209, 222, 238),
    canvas: rgb(14, 24, 39),
    surface: rgb(26, 40, 60),
    border: rgb(65, 85, 108),
    muted: rgb(175, 194, 217),
    accent: rgb(154, 202, 255),
    info_tint: rgb(34, 59, 91),
    outline: rgb(131, 153, 179),
    green: rgb(136, 223, 184),
    green_tint: rgb(25, 65, 59),
    amber: rgb(255, 209, 128),
    amber_tint: rgb(74, 54, 30),
    red: rgb(255, 165, 159),
    red_tint: rgb(82, 40, 47),
    primary: rgb(48, 93, 147),
    on_primary: Color32::WHITE,
};
pub fn palette(ui: &egui::Ui) -> &'static Palette {
    if ui.visuals().dark_mode {
        &DARK
    } else {
        &LIGHT
    }
}

pub fn heading(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("Semibold".into()))
}

pub fn display(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("Display".into()))
}

// Read only the machine font directory. Keep the embedded faces for missing
// weights, unsupported glyphs and platforms without the Windows UI fonts.
#[cfg(windows)]
fn system_fonts() -> &'static [(String, Arc<FontData>)] {
    use std::{
        ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf, ptr::null_mut, sync::OnceLock,
    };
    use windows_sys::Win32::UI::Shell::{CSIDL_FONTS, SHGetFolderPathW};
    static FONTS: OnceLock<Vec<(String, Arc<FontData>)>> = OnceLock::new();
    FONTS.get_or_init(|| {
        let mut path = [0u16; 260];
        // SAFETY: the shell writes at most MAX_PATH UTF-16 units into this buffer.
        if unsafe {
            SHGetFolderPathW(
                null_mut(),
                CSIDL_FONTS as i32,
                null_mut(),
                0,
                path.as_mut_ptr(),
            )
        } != 0
        {
            return Vec::new();
        }
        let len = path.iter().position(|&c| c == 0).unwrap_or(0);
        let dir = PathBuf::from(OsString::from_wide(&path[..len]));
        if !dir.is_absolute() {
            return Vec::new();
        }
        ["segoeui", "seguisb", "segoeuib"]
            .into_iter()
            .filter_map(|name| {
                let file = dir.join(format!("{name}.ttf"));
                let meta = file.symlink_metadata().ok()?;
                if !meta.is_file() || meta.len() > 8 * 1024 * 1024 {
                    return None;
                }
                let bytes = std::fs::read(file).ok()?;
                if bytes.len() as u64 != meta.len() || !bytes.starts_with(&[0, 1, 0, 0]) {
                    return None;
                }
                Some((name.to_owned(), Arc::new(FontData::from_owned(bytes))))
            })
            .collect()
    })
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "Lato".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../../../assets/fonts/Lato-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "Lato bold".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../../../assets/fonts/Lato-Bold.ttf"
        ))),
    );
    let mut proportional = fonts.families[&FontFamily::Proportional].clone();
    proportional.insert(0, "Lato".into());
    #[cfg(windows)]
    fonts.font_data.extend(system_fonts().iter().cloned());
    for (family, name) in [
        (FontFamily::Proportional, "segoeui"),
        (heading(18.).family, "seguisb"),
        (display(28.).family, "segoeuib"),
    ] {
        let mut faces = proportional.clone();
        if family != FontFamily::Proportional {
            faces.insert(0, "Lato bold".into());
        }
        if fonts.font_data.contains_key(name) {
            faces.insert(0, name.into());
        }
        fonts.families.insert(family, faces);
    }
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Light);

    ctx.set_style_of(egui::Theme::Light, style(&LIGHT, egui::Visuals::light()));
    ctx.set_style_of(egui::Theme::Dark, style(&DARK, egui::Visuals::dark()));
}

fn style(p: &Palette, visuals: egui::Visuals) -> egui::Style {
    let mut style = egui::Style::default();
    style.text_styles.insert(TextStyle::Heading, display(28.));
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(15.0));
    style.text_styles.insert(TextStyle::Button, heading(14.5));
    style
        .text_styles
        .insert(TextStyle::Small, FontId::proportional(13.0));
    style
        .text_styles
        .insert(TextStyle::Monospace, FontId::monospace(12.0));
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(16.0, 10.0);
    style.spacing.interact_size = egui::vec2(40.0, 38.0);
    style.spacing.indent = 18.0;
    style.animation_time = 0.12;
    style.visuals = visuals;
    style.visuals.override_text_color = None;
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.ink);
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1., p.border);
    style.visuals.text_edit_bg_color = Some(p.surface);
    style.visuals.panel_fill = p.canvas;
    style.visuals.window_fill = p.surface;
    style.visuals.extreme_bg_color = p.surface;
    style.visuals.faint_bg_color = p.canvas;
    style.visuals.window_corner_radius = CornerRadius::same(12);
    style.visuals.window_stroke = Stroke::new(1.0, p.border);
    style.visuals.selection.bg_fill = p.primary;
    style.visuals.selection.stroke = Stroke::new(1.0, p.on_primary);
    style.visuals.hyperlink_color = p.accent;
    style.visuals.weak_text_color = Some(p.muted);
    for visual in [
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
    ] {
        visual.corner_radius = CornerRadius::same(9);
        visual.fg_stroke = Stroke::new(1.3, p.ink);
        visual.bg_stroke = Stroke::new(1.0, p.outline);
    }
    style.visuals.widgets.inactive.bg_fill = p.surface;
    style.visuals.widgets.inactive.weak_bg_fill = p.surface;
    style.visuals.widgets.hovered.bg_fill = p.canvas;
    style.visuals.widgets.hovered.weak_bg_fill = p.canvas;
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.2, p.ink);
    style.visuals.widgets.active.bg_fill = p.border;
    style.visuals.widgets.active.weak_bg_fill = p.border;
    style.visuals.widgets.active.bg_stroke = Stroke::new(2.0, p.ink);
    style
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(color: Color32) -> f64 {
        let linear = |v: u8| {
            let c = f64::from(v) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b())
    }

    #[test]
    fn text_and_focus_colors_keep_contrast_on_their_actual_surfaces() {
        for p in [&LIGHT, &DARK] {
            for surface in [p.surface, p.canvas] {
                let a = luminance(surface);
                let b = luminance(p.outline);
                assert!((a.max(b) + 0.05) / (a.min(b) + 0.05) >= 3.);
            }
            let pairs = [
                (p.on_primary, p.primary),
                (p.body, p.surface),
                (p.ink, p.amber_tint),
                (p.amber, p.surface),
                (p.green, p.surface),
                (p.ink, p.canvas),
                (p.ink, p.surface),
                (p.muted, p.canvas),
                (p.muted, p.surface),
                (p.canvas, p.ink),
                (NAV_MUTED, NAVY_DEEP),
                (NAV_TEXT, NAV_HOVER),
                (NAV_TEXT, NAVY_DEEP),
                (NAVY_DEEP, NAV_ACTIVE),
                (p.accent, p.info_tint),
                (p.accent, p.green_tint),
                (p.accent, p.surface),
                (p.accent, p.canvas),
                (p.red, p.surface),
                (p.amber, p.canvas),
                (p.green, p.canvas),
                (p.red, p.red_tint),
                (p.red, p.canvas),
                (p.green, p.green_tint),
                (p.amber, p.amber_tint),
                (p.ink, p.red_tint),
            ];
            for (foreground, background) in pairs {
                let a = luminance(foreground);
                let b = luminance(background);
                let contrast = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                assert!(
                    contrast >= 4.5,
                    "Text/focus contrast is {contrast:.2}: {foreground:?} on {background:?}"
                );
            }
        }
    }
}
