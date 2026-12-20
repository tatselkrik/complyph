use crate::theme::*;
use eframe::egui::{
    self, Align2, Color32, FontId, Frame, Margin, Painter, Rect, Response, RichText, Sense, Shape,
    Stroke, StrokeKind, Ui, pos2, vec2,
};

#[derive(Clone, Copy)]
pub enum Icon {
    Review,
    Document,
    Library,
    Reports,
    Settings,
    Guide,
    Lock,
    Arrow,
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

pub fn logo(painter: &Painter, rect: Rect, color: Color32) {
    let center = rect.center() - vec2(rect.width() * 0.07, rect.height() * 0.07);
    let radius = rect.width() * 0.30;
    painter.circle_stroke(center, radius, Stroke::new(2.4, color));
    painter.line_segment(
        [
            center + vec2(radius * 0.72, radius * 0.72),
            rect.right_bottom() - vec2(3.0, 3.0),
        ],
        Stroke::new(3.0, color),
    );
    for offset in [-3.5, 2.5] {
        painter.line_segment(
            [center + vec2(-5.0, offset), center + vec2(5.0, offset)],
            Stroke::new(1.7, color),
        );
    }
}

pub fn card(ui: &Ui) -> Frame {
    Frame::new()
        .fill(palette(ui).surface)
        .stroke(Stroke::new(1.0, palette(ui).border))
        .corner_radius(12)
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
            .font(heading(32.0))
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
        .min_size(vec2(0., 43.))
        .corner_radius(8);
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
        .corner_radius(8)
        .min_size(vec2(166.0, 43.0)),
    );
    button_feedback(ui, response)
}

pub fn secondary(ui: &mut Ui, label: &str) -> Response {
    let response = ui.add(
        egui::Button::new(RichText::new(label).font(heading(14.0)))
            .corner_radius(8)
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
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
    let response = ui.interact(
        rect,
        egui::Id::unique(("workspace-page", text)),
        Sense::click(),
    );
    let hovered = response.hovered();
    if selected || hovered {
        ui.painter()
            .rect_filled(rect, 8, if selected { NAV_ACTIVE } else { NAV_HOVER });
    }
    if selected {
        ui.painter().rect_filled(
            Rect::from_min_size(pos2(rect.left(), rect.top() + 3.0), vec2(4.0, 42.0)),
            2,
            MINT,
        );
    }
    let color = if selected || hovered {
        NAV_TEXT
    } else {
        NAV_MUTED
    };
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
            vec2(23.0, 23.0),
        ),
        kind,
        if selected { MINT } else { color },
    );
    if !compact {
        ui.painter().text(
            pos2(rect.left() + 48.0, rect.center().y),
            Align2::LEFT_CENTER,
            text,
            if selected {
                heading(15.5)
            } else {
                FontId::proportional(15.5)
            },
            color,
        );
    }
    if let Some(count) = count.filter(|c| *c > 0 && !compact) {
        let badge =
            Rect::from_center_size(pos2(rect.right() - 23.0, rect.center().y), vec2(27.0, 24.0));
        ui.painter().rect_filled(badge, 6, NAV_ACTIVE);
        ui.painter().text(
            badge.center(),
            Align2::CENTER_CENTER,
            count.to_string(),
            heading(12.0),
            NAV_TEXT,
        );
    }
    if response.has_focus() {
        ui.painter()
            .rect_stroke(rect, 8, Stroke::new(1.5, NAV_TEXT), StrokeKind::Inside);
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
