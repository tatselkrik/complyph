use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
};
use std::sync::Arc;

// The navigation rail is navy in both modes.
const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}
pub const NAVY_DEEP: Color32 = rgb(15, 33, 57);
pub const NAV_ACTIVE: Color32 = rgb(43, 68, 96);
pub const NAV_HOVER: Color32 = rgb(27, 48, 74);
pub const NAV_TEXT: Color32 = rgb(251, 249, 242);
pub const NAV_MUTED: Color32 = rgb(185, 202, 220);
pub const MINT: Color32 = rgb(131, 227, 207);

pub struct Palette {
    pub ink: Color32,
    pub body: Color32,
    pub canvas: Color32,
    pub surface: Color32,
    pub border: Color32,
    pub muted: Color32,
    pub accent: Color32,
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
    canvas: rgb(246, 241, 231),
    surface: rgb(255, 252, 246),
    border: rgb(221, 214, 200),
    muted: rgb(82, 97, 116),
    accent: rgb(5, 105, 94),
    green: rgb(50, 98, 74),
    green_tint: rgb(232, 239, 230),
    amber: rgb(139, 92, 20),
    amber_tint: rgb(248, 237, 214),
    red: rgb(163, 54, 54),
    red_tint: rgb(248, 232, 226),
    primary: rgb(20, 43, 73),
    on_primary: rgb(255, 252, 246),
};
const DARK: Palette = Palette {
    ink: rgb(232, 240, 250),
    body: rgb(209, 222, 238),
    canvas: rgb(14, 24, 39),
    surface: rgb(26, 40, 60),
    border: rgb(65, 85, 108),
    muted: rgb(175, 194, 217),
    accent: rgb(111, 226, 207),
    green: rgb(136, 223, 184),
    green_tint: rgb(25, 65, 59),
    amber: rgb(255, 209, 128),
    amber_tint: rgb(74, 54, 30),
    red: rgb(255, 165, 159),
    red_tint: rgb(82, 40, 47),
    primary: rgb(125, 224, 210),
    on_primary: rgb(11, 33, 51),
};
pub fn palette(ui: &egui::Ui) -> &'static Palette {
    if ui.visuals().dark_mode {
        &DARK
    } else {
        &LIGHT
    }
}

pub fn heading(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("Lato bold".into()))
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
    fonts
        .families
        .insert(FontFamily::Proportional, proportional.clone());
    proportional.insert(0, "Lato bold".into());
    fonts
        .families
        .insert(FontFamily::Name("Lato bold".into()), proportional);
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Light);

    ctx.set_style_of(egui::Theme::Light, style(&LIGHT, egui::Visuals::light()));
    ctx.set_style_of(egui::Theme::Dark, style(&DARK, egui::Visuals::dark()));
}

fn style(p: &Palette, visuals: egui::Visuals) -> egui::Style {
    let mut style = egui::Style::default();
    style.text_styles.insert(TextStyle::Heading, heading(24.0));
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
        visual.corner_radius = CornerRadius::same(8);
        visual.fg_stroke = Stroke::new(1.3, p.ink);
        visual.bg_stroke = Stroke::new(1.0, p.border);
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
                (NAV_TEXT, NAV_ACTIVE),
                (MINT, NAV_ACTIVE),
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
