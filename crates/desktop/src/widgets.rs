use crate::theme::*;
use eframe::egui::{
    self, Align2, Color32, FontId, Frame, Margin, Painter, Rect, Response, RichText, Sense, Shape,
    Stroke, StrokeKind, Ui, pos2, vec2,
};

#[derive(Clone, Copy)]
pub enum Icon {
    Upload,
    Review,
    Document,
    Library,
    Reports,
    Settings,
    Guide,
    Lock,
    Arrow,
    Collapse,
    Search,
    Spark,
    Check,
}

pub fn paint_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let at = |x: f32, y: f32| {
        pos2(
            rect.left() + x * rect.width() / 24.0,
            rect.top() + y * rect.height() / 24.0,
        )
    };
    let stroke = Stroke::new((rect.width() / 15.0).max(1.3), color);
    let line = |a: (f32, f32), b: (f32, f32)| {
        painter.line_segment([at(a.0, a.1), at(b.0, b.1)], stroke);
    };
    match icon {
        Icon::Collapse => {
            line((5., 15.), (12., 8.));
            line((12., 8.), (19., 15.));
        }
        Icon::Upload => {
            line((12., 16.), (12., 3.));
            line((6., 9.), (12., 3.));
            line((18., 9.), (12., 3.));
            line((3., 15.), (3., 21.));
            line((3., 21.), (21., 21.));
            line((21., 15.), (21., 21.));
        }
        Icon::Guide => {
            painter.circle_stroke(rect.center(), rect.width() * 0.415, stroke);
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "?",
                heading(rect.width() * 0.66),
                color,
            );
        }
        Icon::Review => {
            for (a, b) in [
                ((3.0, 8.0), (3.0, 4.0)),
                ((3.0, 4.0), (8.0, 4.0)),
                ((16.0, 4.0), (21.0, 4.0)),
                ((21.0, 4.0), (21.0, 8.0)),
                ((3.0, 16.0), (3.0, 20.0)),
                ((3.0, 20.0), (8.0, 20.0)),
                ((16.0, 20.0), (21.0, 20.0)),
                ((21.0, 16.0), (21.0, 20.0)),
                ((8.0, 10.0), (16.0, 10.0)),
                ((8.0, 14.0), (14.0, 14.0)),
            ] {
                line(a, b);
            }
        }
        Icon::Document => {
            painter.add(Shape::closed_line(
                vec![
                    at(6.0, 3.0),
                    at(14.0, 3.0),
                    at(19.0, 8.0),
                    at(19.0, 21.0),
                    at(6.0, 21.0),
                ],
                stroke,
            ));
            line((14.0, 3.0), (14.0, 8.0));
            line((14.0, 8.0), (19.0, 8.0));
            line((9.0, 12.0), (16.0, 12.0));
            line((9.0, 16.0), (15.0, 16.0));
        }
        Icon::Reports => {
            for (x, y) in [(3., 14.), (10., 9.), (17., 3.)] {
                painter.rect_stroke(
                    Rect::from_min_max(at(x, y), at(x + 4., 21.)),
                    1,
                    stroke,
                    StrokeKind::Middle,
                );
            }
        }
        Icon::Library => {
            painter.add(Shape::closed_line(
                vec![
                    at(3.0, 5.0),
                    at(8.0, 4.0),
                    at(12.0, 6.0),
                    at(16.0, 4.0),
                    at(21.0, 5.0),
                    at(21.0, 20.0),
                    at(16.0, 19.0),
                    at(12.0, 21.0),
                    at(8.0, 19.0),
                    at(3.0, 20.0),
                ],
                stroke,
            ));
            line((12.0, 6.0), (12.0, 21.0));
        }
        Icon::Settings => {
            painter.circle_stroke(at(12.0, 12.0), rect.width() * 0.26, stroke);
            painter.circle_stroke(at(12.0, 12.0), rect.width() * 0.10, stroke);
            for a in [
                0.0_f32,
                std::f32::consts::FRAC_PI_4,
                std::f32::consts::FRAC_PI_2,
                3.0 * std::f32::consts::FRAC_PI_4,
                std::f32::consts::PI,
                5.0 * std::f32::consts::FRAC_PI_4,
                3.0 * std::f32::consts::FRAC_PI_2,
                7.0 * std::f32::consts::FRAC_PI_4,
            ] {
                line(
                    (12.0 + 6.5 * a.cos(), 12.0 + 6.5 * a.sin()),
                    (12.0 + 9.0 * a.cos(), 12.0 + 9.0 * a.sin()),
                );
            }
        }
        Icon::Lock => {
            painter.rect_stroke(
                Rect::from_min_max(at(5.0, 10.0), at(19.0, 21.0)),
                3,
                stroke,
                StrokeKind::Inside,
            );
            painter.add(Shape::line(
                vec![
                    at(8.0, 10.0),
                    at(8.0, 6.0),
                    at(10.0, 3.0),
                    at(14.0, 3.0),
                    at(16.0, 6.0),
                    at(16.0, 10.0),
                ],
                stroke,
            ));
            line((12.0, 14.0), (12.0, 17.0));
        }
        Icon::Arrow => {
            line((5.0, 12.0), (19.0, 12.0));
            line((14.0, 7.0), (19.0, 12.0));
            line((14.0, 17.0), (19.0, 12.0));
        }
        Icon::Spark => {
            painter.add(Shape::closed_line(
                vec![
                    at(12., 1.),
                    at(15., 9.),
                    at(23., 12.),
                    at(15., 15.),
                    at(12., 23.),
                    at(9., 15.),
                    at(1., 12.),
                    at(9., 9.),
                ],
                stroke,
            ));
        }
        Icon::Check => {
            painter.circle_stroke(rect.center(), rect.width() * 0.46, stroke);
            painter.add(Shape::line(
                vec![at(6., 12.), at(10., 16.), at(18., 8.)],
                stroke,
            ));
        }
        Icon::Search => {
            painter.circle_stroke(at(10.0, 10.0), rect.width() * 0.25, stroke);
            line((14.5, 14.5), (21.0, 21.0));
        }
    }
}

pub fn icon(ui: &mut Ui, kind: Icon, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    paint_icon(ui.painter(), rect, kind, color);
}

pub fn brand(p: &Painter, rect: Rect, compact: bool) {
    let center = pos2(rect.left() + 34., rect.top() + 35.);
    p.circle_stroke(center, 11., Stroke::new(2.3, NAV_TEXT));
    p.line_segment(
        [center + vec2(8., 8.), center + vec2(17., 17.)],
        Stroke::new(2.8, NAV_ACTIVE),
    );
    for (y, x) in [(-3., 5.), (3., 2.)] {
        p.line_segment(
            [center + vec2(-5., y), center + vec2(x, y)],
            Stroke::new(2., NAV_ACTIVE),
        );
    }
    if !compact {
        let left = p.text(
            center + vec2(28., 3.),
            Align2::LEFT_CENTER,
            "Comply",
            display(25.),
            NAV_TEXT,
        );
        p.text(
            left.right_center(),
            Align2::LEFT_CENTER,
            "PH",
            display(25.),
            NAV_ACTIVE,
        );
    }
}

// A decorative civic building, entirely inside the unused sidebar footer.
pub fn civic_footer(p: &Painter, rect: Rect) {
    let p = p.with_clip_rect(rect);
    let scale = rect.width() / 216.;
    let pt = |x: f32, y: f32| rect.min + vec2(x, y) * scale;
    let block = |x, y, w, h, c| {
        p.rect_filled(Rect::from_min_size(pt(x, y), vec2(w, h) * scale), 0, c);
    };
    let triangle = |a, b, c, fill| {
        p.add(Shape::convex_polygon(vec![a, b, c], fill, Stroke::NONE));
    };
    let blue = Color32::from_rgb(41, 71, 107);
    let stone = Color32::from_rgb(145, 175, 207);
    let roof = Color32::from_rgb(70, 105, 143);
    p.circle_filled(pt(171., 31.), 17. * scale, NAV_ACTIVE);
    for (x, y) in [(57., 24.), (73., 17.), (89., 22.)] {
        p.add(Shape::line(
            vec![pt(x - 4., y - 2.), pt(x, y), pt(x + 4., y - 2.)],
            Stroke::new(1.3, NAV_ACTIVE),
        ));
    }
    triangle(pt(-22., 69.), pt(51., 40.), pt(115., 69.), blue);
    triangle(pt(88., 72.), pt(226., 42.), pt(226., 72.), blue);
    block(0., 65., 216., 24., blue);
    block(34., 53., 157., 29., roof);
    block(34., 50., 157., 3., stone);
    for x in [39., 46., 53., 168., 175., 182.] {
        for y in [59., 67.] {
            block(x, y, 3.5, 2., NAV_ACTIVE);
        }
    }
    block(65., 47., 95., 33., blue);
    triangle(pt(60., 48.), pt(112., 27.), pt(165., 48.), stone);
    triangle(pt(72., 46.), pt(112., 30.), pt(153., 46.), roof);
    p.circle_filled(pt(112., 40.), 3., NAV_ACTIVE);
    for x in [70., 83., 96., 110., 124., 137., 150.] {
        block(x, 50., 5., 23., stone);
    }
    for (x, y, w) in [(65., 49., 95.), (65., 73., 95.), (61., 76., 103.)] {
        block(x, y, w, 1.5, stone);
    }
    block(0., 79., 216., 10., Color32::from_rgb(26, 54, 87));
}

pub fn section(ui: &mut Ui, kind: Icon, label: &str) {
    icon(ui, kind, 20., palette(ui).accent);
    ui.label(RichText::new(label).font(heading(18.)));
}

pub fn card(ui: &Ui) -> Frame {
    Frame::new()
        .fill(palette(ui).surface)
        .stroke(Stroke::new(1.0, palette(ui).border))
        .corner_radius(14)
        .inner_margin(Margin::same(22))
}

pub fn eyebrow(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .font(heading(12.))
            .color(palette(ui).muted),
    );
}

pub fn title(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .font(display(28.0))
            .color(palette(ui).ink),
    );
}

pub fn muted(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(palette(ui).muted));
}

fn button_feedback(ui: &Ui, response: Response) -> Response {
    if response.hovered() {
        ui.painter().rect_stroke(
            response.rect,
            8,
            Stroke::new(1.5, palette(ui).accent),
            StrokeKind::Inside,
        );
    }
    focus_ring(ui, &response, palette(ui).ink);
    response
}

pub fn review_button(ui: &mut Ui, label: &str, icon: Icon, enabled: bool) -> Response {
    let primary = !matches!(icon, Icon::Spark);
    let color = if primary {
        palette(ui).on_primary
    } else {
        palette(ui).ink
    };
    let mut job = egui::text::LayoutJob::default();
    job.append(
        label,
        25.,
        egui::TextFormat {
            font_id: heading(15.),
            color,
            ..Default::default()
        },
    );
    let mut button = egui::Button::new(job)
        .min_size(vec2(0., 42.))
        .corner_radius(10);
    if primary {
        button = button
            .fill(if enabled {
                palette(ui).primary
            } else {
                palette(ui).muted
            })
            .stroke(Stroke::NONE);
    }
    let response = ui.add_enabled(enabled, button).accessible_name(label);
    let center = response.rect.left_center() + vec2(ui.spacing().button_padding.x + 9., 0.);
    paint_icon(
        ui.painter(),
        Rect::from_center_size(center, vec2(18., 18.)),
        icon,
        if enabled { color } else { palette(ui).border },
    );
    button_feedback(ui, response)
}

pub fn primary(ui: &mut Ui, label: &str, enabled: bool) -> Response {
    let response = ui.add_enabled(
        enabled,
        egui::Button::new(
            RichText::new(label)
                .font(heading(15.0))
                .color(palette(ui).on_primary),
        )
        .fill(if enabled {
            palette(ui).primary
        } else {
            palette(ui).muted
        })
        .stroke(Stroke::NONE)
        .corner_radius(10)
        .min_size(vec2(166.0, 42.0)),
    );
    button_feedback(ui, response)
}

pub fn secondary(ui: &mut Ui, label: &str) -> Response {
    let response = ui.add(
        egui::Button::new(RichText::new(label).font(heading(14.0)))
            .corner_radius(10)
            .min_size(vec2(100.0, 38.0)),
    );
    button_feedback(ui, response)
}

pub fn focus_ring(ui: &Ui, response: &Response, color: Color32) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.expand(2.0),
            9,
            Stroke::new(2.0, color),
            StrokeKind::Outside,
        );
    }
    if response.gained_focus() {
        response.scroll_to_me(Some(egui::Align::Center));
    }
}

pub fn pill(ui: &mut Ui, text: &str, foreground: Color32, background: Color32, dot: bool) {
    Frame::new()
        .fill(background)
        .corner_radius(18)
        .inner_margin(Margin::symmetric(10, 5))
        .show(ui, |ui| {
            ui.spacing_mut().interact_size.y = 20.;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if dot {
                    let (rect, _) = ui.allocate_exact_size(vec2(6.0, 6.0), Sense::hover());
                    ui.painter().circle_filled(rect.center(), 3.0, foreground);
                }
                ui.label(RichText::new(text).font(heading(13.)).color(foreground));
            });
        });
}

pub fn navigation(
    ui: &mut Ui,
    text: &str,
    kind: Icon,
    selected: bool,
    count: Option<usize>,
    compact: bool,
) -> Response {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
    let response = ui.interact(
        rect,
        egui::Id::unique(("workspace-page", text)),
        Sense::click(),
    );
    let hovered = response.hovered();
    if selected || hovered {
        ui.painter()
            .rect_filled(rect, 10, if selected { NAV_ACTIVE } else { NAV_HOVER });
    }
    let color = if selected { NAVY_DEEP } else { NAV_TEXT };
    paint_icon(
        ui.painter(),
        Rect::from_center_size(
            pos2(
                if compact {
                    rect.center().x
                } else {
                    rect.left() + 25.0
                },
                rect.center().y,
            ),
            vec2(20., 20.),
        ),
        kind,
        color,
    );
    if !compact {
        ui.painter().text(
            pos2(rect.left() + 44.0, rect.center().y),
            Align2::LEFT_CENTER,
            text,
            if selected {
                heading(15.)
            } else {
                FontId::proportional(15.)
            },
            color,
        );
    }
    if let Some(count) = count.filter(|c| *c > 0 && !compact) {
        let badge =
            Rect::from_center_size(pos2(rect.right() - 23.0, rect.center().y), vec2(27.0, 24.0));
        ui.painter()
            .rect_filled(badge, 8, if selected { NAVY_DEEP } else { NAV_HOVER });
        ui.painter().text(
            badge.center(),
            Align2::CENTER_CENTER,
            if count > 99 {
                "99+".into()
            } else {
                count.to_string()
            },
            heading(12.0),
            NAV_TEXT,
        );
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.shrink(2.),
            8,
            Stroke::new(2., color),
            StrokeKind::Inside,
        );
    }
    if response.gained_focus() {
        response.scroll_to_me(Some(egui::Align::Center));
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, text)
    });
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(text)
}
