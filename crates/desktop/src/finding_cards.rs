//! Presentation of the saved numeric review. Filters never alter saved order or identity.
use crate::{theme::*, widgets};
use complyph_checks::{Finding, Outcome, Review};
use eframe::egui::{self, Color32, RichText, Ui};

const STATES: [Outcome; 6] = [
    Outcome::PotentialIssue,
    Outcome::NeedsReview,
    Outcome::NeedsContext,
    Outcome::NeedsEvidence,
    Outcome::StatedTermMeetsMinimum,
    Outcome::OutsideScope,
];

fn status(ui: &Ui, outcome: Outcome) -> (&'static str, Color32, Color32) {
    match outcome {
        Outcome::PotentialIssue => ("Potential issue", palette(ui).red, palette(ui).red_tint),
        Outcome::NeedsReview => ("Needs review", palette(ui).amber, palette(ui).amber_tint),
        Outcome::NeedsContext => ("Needs context", palette(ui).amber, palette(ui).amber_tint),
        Outcome::NeedsEvidence => ("Missing evidence", palette(ui).muted, palette(ui).canvas),
        Outcome::StatedTermMeetsMinimum => {
            ("Meets threshold", palette(ui).green, palette(ui).green_tint)
        }
        Outcome::OutsideScope => ("Outside scope", palette(ui).muted, palette(ui).canvas),
    }
}

fn counts(review: &Review) -> impl Iterator<Item = (Outcome, usize)> + '_ {
    STATES.into_iter().filter_map(|state| {
        let n = review
            .findings
            .iter()
            .filter(|f| f.outcome == state)
            .count();
        (n != 0).then_some((state, n))
    })
}

fn paint_status(p: &egui::Painter, center: egui::Pos2, state: Outcome, color: Color32) {
    let pen = egui::Stroke::new(1.6, color);
    match state {
        Outcome::PotentialIssue => {
            p.add(egui::Shape::closed_line(
                vec![
                    center + egui::vec2(0., -9.),
                    center + egui::vec2(9., 7.),
                    center + egui::vec2(-9., 7.),
                ],
                pen,
            ));
            p.text(
                center + egui::vec2(0., 1.5),
                egui::Align2::CENTER_CENTER,
                "!",
                heading(12.0),
                color,
            );
        }
        Outcome::StatedTermMeetsMinimum => {
            p.circle_stroke(center, 8., pen);
            p.add(egui::Shape::line(
                vec![
                    center + egui::vec2(-4., 0.),
                    center + egui::vec2(-1., 3.),
                    center + egui::vec2(4., -3.),
                ],
                pen,
            ));
        }
        Outcome::NeedsEvidence => widgets::paint_icon(
            p,
            egui::Rect::from_center_size(center, egui::vec2(19., 19.)),
            widgets::Icon::Document,
            color,
        ),
        _ => {
            p.circle_stroke(center, 8., pen);
            let symbol = match state {
                Outcome::OutsideScope => "-",
                Outcome::NeedsReview => "!",
                _ => "?",
            };
            p.text(
                center,
                egui::Align2::CENTER_CENTER,
                symbol,
                heading(13.0),
                color,
            );
        }
    }
}

fn count_label(state: Outcome, n: usize, short: &str) -> &str {
    match state {
        Outcome::PotentialIssue if n > 1 => "Potential issues",
        Outcome::NeedsReview if n > 1 => "Need review",
        Outcome::NeedsContext if n > 1 => "Need context",
        Outcome::StatedTermMeetsMinimum if n > 1 => "Meet threshold",
        _ => short,
    }
}

pub fn outcome_rows(ui: &mut Ui, review: &Review) {
    // Use the same counts as the text legend. Never infer a pass percentage.
    if !review.findings.is_empty() {
        let (bar, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 8.), egui::Sense::hover());
        let mut offset = 0;
        for (state, n) in counts(review) {
            let (_, fg, _) = status(ui, state);
            let x = |i: usize| bar.left() + bar.width() * i as f32 / review.findings.len() as f32;
            let segment = egui::Rect::from_min_max(
                egui::pos2(x(offset), bar.top()),
                egui::pos2(x(offset + n), bar.bottom()),
            );
            ui.painter()
                .rect_filled(segment.shrink2(egui::vec2(1., 0.)), 2, fg);
            offset += n;
        }
    }
    for (state, n) in counts(review) {
        let (name, color, _) = status(ui, state);
        ui.horizontal(|ui| {
            ui.set_height(24.);
            let (rect, _) = ui.allocate_exact_size(egui::vec2(20., 20.), egui::Sense::hover());
            paint_status(ui.painter(), rect.center(), state, color);
            ui.label(count_label(state, n, name));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(n.to_string()).font(heading(17.)).color(color));
            });
        });
    }
}

pub fn hr_prompts(ui: &mut Ui, review: &Review) {
    if review.hr_prompts.is_empty() {
        return;
    }
    ui.collapsing(format!("Questions for HR ({})", review.hr_prompts.len()), |ui| {
        widgets::muted(ui, "These are topics to verify, not findings. Check the original passage, exceptions and current sources for the document date. Record follow-up in document notes.");
        for prompt in &review.hr_prompts {
            ui.separator();
            ui.strong(&prompt.title);
            ui.label(&prompt.question);
            widgets::muted(ui, &format!("{} · “{}”", prompt.location.label(), prompt.passage));
            widgets::muted(ui, &prompt.authority);
        }
    });
}

pub fn summary(ui: &mut Ui, review: &Review) {
    widgets::card(ui)
        .inner_margin(egui::Margin::symmetric(18, 10))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 15.0;
                ui.label(
                    RichText::new(format!("{} checks", review.findings.len())).font(heading(20.0)),
                );
                ui.separator();
                for (state, n) in counts(review) {
                    let (short, color, tint) = status(ui, state);
                    let label = count_label(state, n, short);
                    // Reserve the entire pill in the wrapping layout. A nested frame
                    // starts at the cursor even when the remaining space is too small.
                    let text = format!("{n}  {label}");
                    let galley = ui
                        .painter()
                        .layout_no_wrap(text, heading(14.), palette(ui).ink);
                    let (rect, response) = ui.allocate_exact_size(
                        galley.size() + egui::vec2(44., 10.),
                        egui::Sense::hover(),
                    );
                    ui.painter().rect_filled(rect, 14, tint);
                    paint_status(
                        ui.painter(),
                        rect.left_center() + egui::vec2(19., 0.),
                        state,
                        color,
                    );
                    let mut cell = ui.new_child(egui::UiBuilder::new().max_rect(
                        egui::Rect::from_min_size(rect.min + egui::vec2(34., 5.), galley.size()),
                    ));
                    cell.add(egui::Label::new(galley).extend());
                    response.on_hover_text(state.label());
                }
            });
        });
}

#[derive(Clone, Copy)]
pub struct Selection {
    pub filter: Option<Outcome>,
    pub expanded: Option<usize>,
}

impl Selection {
    fn matching(self, review: &Review) -> Vec<usize> {
        let mut matches: Vec<_> = review
            .findings
            .iter()
            .enumerate()
            .filter(|(_, f)| self.filter.is_none_or(|s| f.outcome == s))
            .map(|(i, _)| i)
            .collect();
        matches.sort_by_key(|&i| STATES.iter().position(|&s| s == review.findings[i].outcome));
        matches
    }

    pub fn load(ui: &Ui, id: egui::Id, review: &Review) -> Self {
        ui.data(|d| d.get_temp::<Self>(id)).unwrap_or_else(|| {
            let mut state = Self {
                filter: None,
                expanded: None,
            };
            state.expanded = state.matching(review).first().copied();
            state
        })
    }

    pub fn header(&mut self, ui: &mut Ui, review: &Review) -> Vec<usize> {
        let previous = self.filter;
        ui.horizontal(|ui| {
            widgets::section(ui, widgets::Icon::Review, "Findings");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                egui::ComboBox::from_id_salt("finding-outcomes")
                    .width(160.0)
                    .selected_text(self.filter.map_or("All checks", |s| status(ui, s).0))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.filter, None, "All checks");
                        for (outcome, n) in counts(review) {
                            ui.selectable_value(
                                &mut self.filter,
                                Some(outcome),
                                format!("{} ({n})", status(ui, outcome).0),
                            );
                        }
                    })
                    .response
                    .accessible_name("Filter findings");
            });
        });
        let matches = self.matching(review);
        if self.filter != previous {
            self.expanded = matches.first().copied();
        }
        matches
    }

    pub fn toggle(&mut self, ui: &mut Ui, index: usize, finding: &Finding) -> bool {
        let open = self.expanded == Some(index);
        let (name, color, tint) = status(ui, finding.outcome);
        let label = if open { "Collapse" } else { "Expand" };
        let header = ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = 24.0;
            egui::Frame::new()
                .fill(tint)
                .corner_radius(12)
                .inner_margin(egui::Margin::symmetric(10, 3))
                .show(ui, |ui| {
                    let mut job = egui::text::LayoutJob::default();
                    job.append(
                        name,
                        24.,
                        egui::TextFormat {
                            font_id: heading(13.),
                            color,
                            ..Default::default()
                        },
                    );
                    let badge = ui.add(egui::Label::new(job).extend().selectable(false));
                    paint_status(
                        ui.painter(),
                        badge.rect.left_center() + egui::vec2(9., 0.),
                        finding.outcome,
                        color,
                    );
                });
            if !open {
                let width = (ui.available_width() - 38.0).max(60.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(width, 26.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.add(
                            egui::Label::new(RichText::new(&finding.title).font(heading(16.0)))
                                .wrap()
                                .selectable(false),
                        );
                    },
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let c = ui.available_rect_before_wrap().right_center() - egui::vec2(11.0, 0.0);
                let dy = if open { 3.0 } else { -3.0 };
                ui.painter().add(egui::Shape::line(
                    vec![
                        c + egui::vec2(-6., dy),
                        c - egui::vec2(0., dy),
                        c + egui::vec2(6., dy),
                    ],
                    egui::Stroke::new(1.7, palette(ui).ink),
                ));
            });
        });
        let response = ui
            .interact(
                header.response.rect,
                ui.scope_id().with("toggle"),
                egui::Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Button,
                true,
                format!("{label} {}", finding.title),
            )
        });
        widgets::focus_ring(ui, &response, palette(ui).accent);
        if response.clicked() {
            self.expanded = if open { None } else { Some(index) };
        }
        if self.expanded == Some(index) {
            ui.label(RichText::new(&finding.title).font(heading(20.0)));
            true
        } else {
            false
        }
    }
}

#[derive(Clone, Copy)]
enum Unit {
    Percent,
    Hours,
    Minutes,
    Days,
    Months,
    Pesos,
    Payments,
    Contributions,
}

impl Unit {
    fn format(self, value: u32) -> String {
        let whole = (value / 100).to_string();
        let mut number = String::new();
        for (i, ch) in whole.chars().enumerate() {
            if i != 0 && (whole.len() - i).is_multiple_of(3) {
                number.push(',');
            }
            number.push(ch);
        }
        if !value.is_multiple_of(100) {
            number.push_str(&format!(".{:02}", value % 100));
        }
        let plural = if value == 100 { "" } else { "s" };
        match self {
            Self::Percent => format!("{number}%"),
            Self::Hours => format!("{number} hr{plural}"),
            Self::Minutes => format!("{number} min"),
            Self::Days => format!("{number} day{plural}"),
            Self::Months => format!("{number} month{plural}"),
            Self::Payments => format!("{number} payment{plural}"),
            Self::Contributions => format!("{number} contribution{plural}"),
            Self::Pesos => format!("PHP {number}"),
        }
    }
}

fn comparison(review: &Review, finding: &Finding) -> Option<(String, &'static str, String)> {
    static PACK: std::sync::LazyLock<String> =
        std::sync::LazyLock::new(complyph_checks::rule_pack_sha256);
    if !matches!(
        finding.outcome,
        Outcome::PotentialIssue | Outcome::StatedTermMeetsMinimum
    ) || review.engine != complyph_checks::ENGINE
        || review.rule_pack_sha256.as_deref() != Some(PACK.as_str())
    {
        return None;
    }
    reference_figures(finding)
}

/// The caller must first check the screening signal or saved verdict.
pub(crate) fn reference_figures(finding: &Finding) -> Option<(String, &'static str, String)> {
    use Unit::*;
    let value = finding.evidence.first()?.hundredths?;
    if finding.evidence.iter().any(|e| e.hundredths != Some(value)) {
        return None;
    }
    // The original six thresholds belong to engine v1. The remaining comparisons
    // come from the pinned pack. Never infer a unit or direction from prose.
    let id = finding.rule_id.as_str();
    let (limit, unit, caption) = match id {
        "PH-LAB-083-01" => (800, Hours, "Reference maximum"),
        "PH-LAB-087-01" => (2500, Percent, "Reference minimum"),
        "PH-LAB-086-01" => (1000, Percent, "Reference minimum"),
        "PH-LAB-085-01" => (6000, Minutes, "Reference minimum"),
        "PH-LAB-091-01" => (2400, Hours, "Reference minimum"),
        "PH-LAB-095-01" => (500, Days, "Reference minimum"),
        _ => {
            let rule = complyph_checks::initial_rules()
                .iter()
                .find(|r| r.id == id)?;
            let (unit, caption) = match id {
                "PH-LAB-296-01" => (Months, "Reference maximum"),
                "PH-OSH-016-01" => (Hours, "Reference minimum"),
                "PH-OSH-008-01" => (Pesos, "Reference maximum"),
                "PH-NPC-038-01" => (Hours, "Reference maximum"),
                "PH-BIR-024-01" | "PH-PHIC-FLOOR-01" | "PH-PHIC-CEILING-01" => {
                    (Pesos, "Reference amount")
                }
                "PH-SSS-TOTAL-01" | "PH-SSS-EMPLOYEE-01" | "PH-SSS-EMPLOYER-01"
                | "PH-HDMF-EE-LOW-01" | "PH-HDMF-EE-HIGH-01" | "PH-HDMF-ER-01"
                | "PH-PHIC-RATE-01" => (Percent, "Reference rate"),
                "PH-LAB-PAY-FREQ" => (Payments, "Reference minimum"),
                "PH-LAB-PAY-GAP" | "PH-MAT-ADV" => (Days, "Reference maximum"),
                "PH-MAT-SSS" => (Contributions, "Reference count"),
                "PH-MAT-NOTICE" | "PH-MAT-ALLOC" => (Days, "Reference days"),
                "PH-MAT-BIRTH" | "PH-MAT-LOSS" | "PH-MAT-EXT" | "PH-MAT-SOLO" | "PH-MAT-POST" => {
                    (Days, "Reference minimum")
                }
                "PH-LAB-RED-ROUND" => (Months, "Reference maximum"),
                "PH-LAB-RED-FLOOR"
                | "PH-LAB-RED-YEAR"
                | "PH-LAB-RET-YEAR"
                | "PH-LAB-NOTICE-DOLE"
                | "PH-LAB-NOTICE-WORKER" => (Months, "Reference minimum"),
                "PH-BIR-BENEFITS" | "PH-SSS-MSC-MIN" | "PH-SSS-MSC-MAX" => {
                    (Pesos, "Reference amount")
                }
                "PH-LAB-REST-PREM"
                | "PH-LAB-SPECIAL-PREM"
                | "PH-LAB-SPECIAL-REST"
                | "PH-LAB-HOL-IDLE"
                | "PH-LAB-HOL-WORK" => (Percent, "Reference minimum"),
                _ if id.starts_with("PH-BIR-MARG-") => (Percent, "Marginal rate"),
                _ => return None,
            };
            (rule.threshold, unit, caption)
        }
    };
    Some((unit.format(value), caption, unit.format(limit)))
}

pub fn figures(ui: &mut Ui, review: &Review, finding: &Finding) {
    let Some((value, caption, limit)) = comparison(review, finding) else {
        return;
    };
    let (_, color, _) = status(ui, finding.outcome);
    egui::Frame::new()
        .fill(palette(ui).canvas)
        .corner_radius(8)
        .inner_margin(12)
        .show(ui, |ui| {
            let size = if ui.available_width() < 420.0 {
                20.0
            } else {
                29.0
            };
            let start = ui.cursor().top();
            let ink = palette(ui).ink;
            ui.columns(2, |columns| {
                for (column, (heading_text, amount, ink)) in columns
                    .iter_mut()
                    .zip([("Document", value, color), (caption, limit, ink)])
                {
                    column.vertical_centered(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.label(
                            RichText::new(heading_text)
                                .size(14.0)
                                .color(palette(ui).muted),
                        );
                        ui.label(RichText::new(amount).font(heading(size)).color(ink));
                    });
                }
            });
            let x = ui.max_rect().center().x;
            ui.painter().line_segment(
                [egui::pos2(x, start), egui::pos2(x, ui.min_rect().bottom())],
                egui::Stroke::new(1.0, palette(ui).border),
            );
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Review {
        let report = complyph_extract::extract(
            complyph_extract::Format::Docx,
            include_bytes!("../../../examples/Synthetic labour issues.docx"),
        );
        complyph_checks::review(
            &report,
            "synthetic",
            complyph_checks::Context {
                normal_hours: complyph_checks::Applicability::Covered,
                operative_terms_confirmed: true,
                ..Default::default()
            },
        )
    }

    #[test]
    fn all_six_outcomes_are_counted_and_filtering_keeps_original_indices() {
        let mut review = sample();
        for (i, finding) in review.findings.iter_mut().enumerate() {
            finding.outcome = STATES[(i + 2) % STATES.len()];
        }
        assert_eq!(counts(&review).count(), 6);
        assert_eq!(counts(&review).map(|(_, n)| n).sum::<usize>(), 20);
        let mut selection = Selection {
            filter: None,
            expanded: None,
        };
        assert_eq!(selection.matching(&review)[0], 4);
        selection.filter = Some(Outcome::PotentialIssue);
        assert_eq!(selection.matching(&review), [4, 10, 16]);
        assert_eq!(review.findings[0].outcome, Outcome::NeedsContext);
        for width in [536., 704., 900., 1148.] {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 400.),
                )),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let right = ui.max_rect().right();
                summary(ui, &review);
                assert!(
                    ui.min_rect().right() <= right + 1.,
                    "Summary overflow at {width} {:?}",
                    ui.min_rect()
                );
            });
            output.textures_delta.clear();
        }
    }

    #[test]
    fn comparison_requires_a_compatible_saved_profile_and_unambiguous_numeric_result() {
        let mut review = sample();
        let mut f = review.findings[0].clone();
        assert_eq!(
            comparison(&review, &f),
            Some(("9 hrs".into(), "Reference maximum", "8 hrs".into()))
        );
        for outcome in [
            Outcome::NeedsEvidence,
            Outcome::NeedsReview,
            Outcome::NeedsContext,
            Outcome::OutsideScope,
        ] {
            f.outcome = outcome;
            assert!(comparison(&review, &f).is_none());
        }
        f.outcome = Outcome::PotentialIssue;
        let mut other = f.evidence[0].clone();
        other.hundredths = Some(800);
        f.evidence.push(other);
        assert!(comparison(&review, &f).is_none());
        f.evidence.pop();
        review.rule_pack_sha256 = None;
        assert!(comparison(&review, &f).is_none());
        review.rule_pack_sha256 = Some("prior profile".into());
        assert!(comparison(&review, &f).is_none());
        review.rule_pack_sha256 = Some(complyph_checks::rule_pack_sha256());
        review.engine = "legacy".into();
        assert!(comparison(&review, &f).is_none());
    }

    #[test]
    fn benchmark_boundaries_support_all_display_units_without_rounding() {
        let corpus: serde_json::Value = serde_json::from_str(include_str!(
            "../../checks/tests/fixtures/accuracy/corpus.json"
        ))
        .unwrap();
        let review = sample();
        let mut evidence = review.findings[0].evidence[0].clone();
        for mut f in review.findings.clone() {
            let row = corpus["rules"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["id"] == f.rule_id)
                .unwrap();
            evidence.hundredths = Some(row["meets_hundredths"].as_u64().unwrap() as u32);
            f.evidence = vec![evidence.clone()];
            f.outcome = Outcome::StatedTermMeetsMinimum;
            let (value, _, limit) = comparison(&review, &f).unwrap();
            assert_eq!(value, limit, "{}", f.rule_id);
            f.evidence[0].hundredths = Some(row["issue_hundredths"].as_u64().unwrap() as u32);
            f.outcome = Outcome::PotentialIssue;
            let (value, _, limit) = comparison(&review, &f).unwrap();
            assert_ne!(value, limit, "{}", f.rule_id);
        }
        assert_eq!(Unit::Pesos.format(24999999), "PHP 249,999.99");
        assert_eq!(Unit::Percent.format(999), "9.99%");
        assert_eq!(Unit::Months.format(100), "1 month");
    }
}
