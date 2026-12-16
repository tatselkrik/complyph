use crate::{finding_cards, theme::*, widgets};
use complyph_checks::{Applicability, Context};
use complyph_core::{Document, SavedExtraction, SavedReview, Workspace};
use complyph_library::LibraryCatalog;
use eframe::egui::{self, RichText, Ui};

#[derive(Default)]
pub struct CheckView {
    pub visible: bool,
    context: Context,
    result: Option<SavedReview>,
    error: Option<String>,
    editing: bool,
    historical_reading: bool,
    current_reading_sha: Option<String>,
}

pub enum ReviewAction {
    SavedReading {
        review: Box<SavedReview>,
    },
    Passage {
        hash: String,
        evidence: complyph_checks::Evidence,
    },
    Provision {
        review: Box<SavedReview>,
        finding: usize,
    },
}

pub fn approved_source(catalog: &LibraryCatalog) -> Result<(), String> {
    for pin in complyph_checks::source_pins() {
        let source = catalog
            .snapshot_for_review(&pin.key, &pin.sha256, &pin.text_sha256)
            .map_err(|e| e.to_string())?;
        if source.metadata.provenance != complyph_library::Provenance::AgencyDownload
            || !pin.matches(&source.raw, &source.text)
        {
            return Err(format!(
                "The initial rule pack requires its pinned agency reference {}. Restore the matching library before running it.",
                pin.key
            ));
        }
    }
    crate::library_rules::register(catalog)
}

impl CheckView {
    pub fn historical_reading(&mut self, historical: bool) {
        self.historical_reading = historical;
    }
    pub fn start_with_scope(&mut self, mut context: Context) {
        context.operative_terms_confirmed = false;
        context.ocr_text_confirmed = false;
        *self = Self {
            visible: true,
            editing: true,
            context,
            ..Self::default()
        };
    }
    pub fn clear(&mut self) {
        *self = Self::default();
    }
    pub fn set_review(&mut self, review: SavedReview) {
        self.current_reading_sha = None;
        self.visible = true;
        self.editing = false;
        self.context = review.review.context.clone();
        self.context.operative_terms_confirmed = false;
        self.context.ocr_text_confirmed = false;
        self.result = Some(review);
        self.error = None;
    }
    pub fn summary(&self, ui: &mut Ui) {
        if let Some(saved) = &self.result {
            finding_cards::summary(ui, &saved.review);
        }
    }
    pub fn edit_scope(&mut self) {
        self.visible = true;
        self.editing = true;
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        workspace: &Workspace,
        catalog: &LibraryCatalog,
        document: &Document,
        saved: Option<&SavedExtraction>,
        tools: &mut crate::review_tools::ReviewTools,
    ) -> Option<ReviewAction> {
        if complyph_checks::source_pins().iter().any(|p| {
            catalog
                .reference_has_pending_downloads(&p.key)
                .unwrap_or(false)
        }) {
            ui.colored_label(palette(ui).amber,"A source change awaits an adoption or dismissal decision. Affected checks are held for new reviews. Open Legal library → Maintain library to review it.");
        }
        if !self.visible {
            widgets::card(ui).show(ui,|ui| {
                ui.label(RichText::new("Findings").font(heading(20.0)));
                widgets::muted(ui,"Read the document on the left, then confirm the checking scope. Findings and their supporting provisions will appear here.");
                if widgets::secondary(ui,"Set review scope").clicked(){self.edit_scope();}
            });
            return None;
        }
        if self.editing && self.result.is_some() && ui.button("Hide scope form").clicked() {
            self.editing = false;
        }
        if self.editing || self.result.is_none() {
            if self.historical_reading {
                widgets::muted(
                    ui,
                    "This is a retained historical reading. Choose Review current file to prepare a fresh review; prior notes and statuses stay with their original review.",
                );
            }
            widgets::card(ui).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new(format!("{} focused checks · seven domains",complyph_checks::RULE_COUNT)).font(heading(21.0)));
            widgets::muted(ui,"Confirm applicability for the period you are reviewing. The app cannot establish coverage from the document or a job title.");
            scope(ui,"Normal daily working hours", &mut self.context.normal_hours,
                "Covered adult employment under Articles 82–85; standard eight-hour arrangement; stated hours are net working time, not a shift including unpaid meals. Excludes compressed/flexible schedules and special-sector or health-personnel arrangements.");
            scope(ui,"Ordinary-day overtime", &mut self.context.ordinary_overtime,
                "Covered employment under Articles 82 and 87. Ordinary working days beyond eight hours only; the figure is an additional premium on the regular hourly wage. Holiday, rest-day and special arrangements require separate review.");
            scope(ui,"Night shift differential", &mut self.context.night_differential,
                "Covered employment under Article 86 and Book III, Rule II; premium is additional to regular hourly wage for each hour 22:00–06:00. Check exclusions, including government, managerial/staff, field/unsupervised, domestic/personal service, qualifying paid-by-results work and retail/service establishments with not more than five workers.");
            scope(ui,"Regular meal period", &mut self.context.meal_period,
                "Covered employment under Articles 82 and 85 and Book III, Rule I, Section 7; ordinary regular-meal time-off measured in minutes. Confirm that the standard 60-minute requirement applies. Shorter compensable meals, on-call/interrupted meals, emergencies and other special arrangements need separate review; mark outside scope or leave unestablished when unsure.");
            scope(ui,"Consecutive weekly rest period", &mut self.context.weekly_rest,
                "Covered employment under Articles 82 and 91 and Book III, Rule III; uninterrupted weekly rest after every six consecutive normal work days. Confirm that Article 92/implementing-rule rest-day work exceptions and special-sector arrangements do not govern the term being checked. This does not assess actual schedules, religious preference, rest-day work or premium pay.");
            sil_scope(ui,&mut self.context.service_incentive_leave);
            additional_scopes(ui,&mut self.context.additional_checks);
            widgets::muted(ui,"For labour checks, establish Article 82 exclusions (including managerial, field, dependent family, domestic/personal service and qualifying paid-by-results workers), applicable amendments, contracts and CBAs. Leave scope unestablished when unsure.");
            ui.add_space(10.0);
            ui.checkbox(&mut self.context.operative_terms_confirmed,"I compared the extracted text with the original; these are operative policy terms, not examples or quotations.");
            if saved.is_some_and(|s|s.report.ocr.is_some()) {
                ui.colored_label(palette(ui).amber,"This text was recognized by OCR. High confidence does not establish that numbers, tables or clauses are correct.");
                ui.checkbox(&mut self.context.ocr_text_confirmed,"I checked every OCR page, including numbers and low-confidence words, against the original.");
            }
            widgets::muted(ui,"Supported statements use explicit daily hours, additional ordinary-day/night premiums, regular-meal minutes, consecutive weekly-rest hours after six consecutive normal work days, annual paid service incentive leave, or the explicit formats shown in each additional check. Other wording stays unresolved.");
            if widgets::primary(ui,"Run and save local review",!self.historical_reading && self.context.operative_terms_confirmed && saved.is_some_and(|s|s.report.status==complyph_extract::Status::Ready && (s.report.ocr.is_none() || self.context.ocr_text_confirmed))).clicked() {
                self.result=None;
                let result=(|| {
                    let saved=saved.ok_or("Wait for this document to finish reading.")?;
                    approved_source(catalog)?;
                    let current=complyph_core::document_snapshot(&document.path).map_err(|e|e.to_string())?;
                    if current.sha256!=saved.sha256 { return Err("The original changed. Read it again before checking.".into()); }
                    let review=crate::library_rules::apply(catalog,complyph_checks::review(&saved.report,&saved.sha256,self.context.clone()))?;
                    workspace.save_review_for_reading(document.id,saved,review).map_err(|e|e.to_string())
                })();
                match result { Ok(review)=>{self.set_review(review);ui.scroll_to_cursor(Some(egui::Align::TOP));},Err(error)=>self.error=Some(error) }
            }
            if let Some(error)=&self.error {ui.colored_label(palette(ui).red,error);}
        });
        }
        if let Some(result) = &self.result {
            if self.current_reading_sha.is_none() {
                self.current_reading_sha = saved
                    .and_then(|s| complyph_core::document_history::reading_sha256(&s.report).ok());
            }
            return show_review(
                ui,
                result,
                saved,
                self.current_reading_sha.as_deref(),
                workspace,
                tools,
                Some(&mut self.editing),
            );
        }
        None
    }
}
fn additional_scopes(
    ui: &mut Ui,
    scopes: &mut std::collections::BTreeMap<String, complyph_checks::RuleScope>,
) {
    ui.add_space(16.0);
    ui.separator();
    ui.add_space(8.0);
    ui.label(
        RichText::new("Initial checks across seven domains")
            .strong()
            .size(16.0),
    );
    widgets::muted(
        ui,
        "Open the relevant domain and check. Confirm coverage and exceptions, record the period being assessed and its factual basis. Unestablished checks stay unresolved; document text does not establish eligibility.",
    );
    for domain in [
        "Labour",
        "DOLE OSHS",
        "Privacy / NPC",
        "BIR / Tax",
        "SSS",
        "PhilHealth",
        "Pag-IBIG",
    ] {
        egui::CollapsingHeader::new(domain).id_salt(("initial-scope-domain",domain)).show(ui,|ui| {
            for rule in complyph_checks::initial_rules().iter().filter(|r|r.domain==domain) {
                egui::CollapsingHeader::new(&rule.title).id_salt(("initial-scope",&rule.id)).show(ui,|ui| {
                    widgets::muted(ui,&rule.help);
                    widgets::muted(ui,&format!("Supported reference-profile dates: {} through {}. These are coverage bounds, not the law's expiry.",rule.valid_from,rule.valid_to));
                    let scope=scopes.entry(rule.id.clone()).or_default();
                    super_scope(ui,&mut scope.coverage);
                    ui.checkbox(&mut scope.exceptions_reviewed,"I reviewed coverage, applicable amendments and exceptions for this check.");
                    let label=ui.label("Date within the period being reviewed (YYYY-MM-DD)");
                    ui.add(egui::TextEdit::singleline(&mut scope.review_on).char_limit(10).desired_width(170.0)).labelled_by(label.id);
                    crate::layout::multiline(ui,"Factual and applicability basis",&mut scope.basis,3,1000);
                    widgets::muted(ui,"Record coverage, period and the records/base/exception evidence used. This assertion is saved locally and included in requested reports; the app does not verify the underlying facts.");
                });
            }
        });
    }
}
fn super_scope(ui: &mut Ui, value: &mut Applicability) {
    egui::ComboBox::from_id_salt(ui.scope_id().with("coverage"))
        .selected_text(value.label())
        .width(ui.available_width().clamp(180.0, 390.0))
        .show_ui(ui, |ui| {
            for v in [
                Applicability::Unknown,
                Applicability::Covered,
                Applicability::OutsideScope,
            ] {
                ui.selectable_value(value, v, v.label());
            }
        });
}
fn sil_scope(ui: &mut Ui, scope: &mut complyph_checks::SilScope) {
    ui.add_space(16.0);
    ui.separator();
    ui.add_space(8.0);
    ui.label(
        RichText::new("Service incentive leave · Article 95")
            .strong()
            .size(16.0),
    );
    widgets::muted(
        ui,
        "This comparison needs three established facts and a recorded basis. Leave uncertain facts unestablished. Outside this standard rule does not mean the person has no leave rights.",
    );
    sil_question(
        ui,
        "SIL employee coverage",
        &mut scope.employee_coverage,
        [
            "Not established",
            "Confirmed within the standard Article 95 regime",
            "Outside this standard regime / special arrangement",
        ],
        "Review applicable law and employee coverage, including government, managerial/staff, field/unsupervised and personal-service categories. Special regimes, including household work, need separate review. Do not infer exclusion from a job title, task/piece/commission pay or probationary status alone.",
    );
    sil_question(
        ui,
        "SIL qualifying service",
        &mut scope.qualifying_service,
        [
            "Not established",
            "At least one qualifying year confirmed",
            "Qualifying service not met for this review",
        ],
        "Establish service for the people/period under review. Rule V counts at least 12 months, continuous or broken, including authorized absences and paid regular holidays; an agreed/established shorter working year can qualify. This does not require 365 actual work days or necessarily continuous service.",
    );
    sil_question(
        ui,
        "SIL exception and benefit review",
        &mut scope.exceptions,
        [
            "Not reviewed / uncertain",
            "Reviewed; no applicable exception established",
            "Exception or alternative benefit established",
        ],
        "Review existing SIL, vacation leave with pay of at least five days, establishments regularly employing fewer than ten employees, any valid Secretary-granted exemption, and other applicable exclusions. Ten employees is not fewer than ten. Do not infer an equivalent vacation benefit from a generic pooled-leave figure. More favourable contracts/CBAs and employer practice still need separate review.",
    );
    let label = ui.label("SIL eligibility basis (required for a numeric comparison)");
    ui.add(
        egui::TextEdit::multiline(&mut scope.basis)
            .desired_rows(3)
            .desired_width(f32::INFINITY)
            .char_limit(1000),
    )
    .labelled_by(label.id);
    widgets::muted(
        ui,
        "Record the review period, coverage/service records and exception/headcount/alternative-benefit basis. Saved locally with the review; this is a reviewer assertion, not independently verified eligibility.",
    );
}
fn sil_question(
    ui: &mut Ui,
    title: &str,
    value: &mut Applicability,
    labels: [&str; 3],
    explanation: &str,
) {
    ui.add_space(8.0);
    ui.label(RichText::new(title).strong());
    let choices = [
        Applicability::Unknown,
        Applicability::Covered,
        Applicability::OutsideScope,
    ];
    let selected = choices.iter().position(|v| v == value).unwrap_or(0);
    egui::ComboBox::from_id_salt(title)
        .selected_text(labels[selected])
        .width(ui.available_width().clamp(180.0, 390.0))
        .show_ui(ui, |ui| {
            for (choice, label) in choices.into_iter().zip(labels) {
                ui.selectable_value(value, choice, label);
            }
        });
    widgets::muted(ui, explanation);
}
fn scope(ui: &mut Ui, title: &str, value: &mut Applicability, explanation: &str) {
    ui.add_space(10.0);
    ui.label(RichText::new(title).strong());
    egui::ComboBox::from_id_salt(title)
        .selected_text(value.label())
        .width(ui.available_width().clamp(180.0, 330.0))
        .show_ui(ui, |ui| {
            for option in [
                Applicability::Unknown,
                Applicability::Covered,
                Applicability::OutsideScope,
            ] {
                ui.selectable_value(value, option, option.label());
            }
        });
    widgets::muted(ui, explanation);
}
fn matching_reading(
    review: &SavedReview,
    current: &SavedExtraction,
    current_sha: Option<&str>,
    recorded_sha: Option<&str>,
) -> bool {
    current.sha256 == review.review.document_sha256
        && match recorded_sha {
            Some(recorded) => current_sha == Some(recorded),
            None => current.report.ocr == review.review.ocr,
        }
}

fn evidence_details(
    ui: &mut Ui,
    saved: &SavedReview,
    finding: &complyph_checks::Finding,
    can_jump: bool,
) -> Option<ReviewAction> {
    let mut action = None;
    if let Some(review) = &finding.library_review {
        egui::CollapsingHeader::new("Library rule assessment")
            .id_salt(("rule-library-assessment", saved.id, &finding.rule_id))
            .show(ui, |ui| {
                ui.label(&review.reason);
                widgets::muted(
                    ui,
                    &format!("Active reference SHA-256: {}", review.active_source_sha256),
                );
                widgets::muted(ui, &format!("Assessment token: {}", review.decision_token));
                if let Some(actor) = &review.reviewed_by {
                    ui.label(format!(
                        "Reviewed by {actor} · {}",
                        review.reviewed_on.as_deref().unwrap_or("not recorded")
                    ));
                }
                if let Some(basis) = &review.basis {
                    ui.label(basis);
                }
                if let Some(test) = &review.test_reference {
                    ui.label(format!("Evaluation: {test}"));
                }
            });
    }
    let scope = saved.review.context.applicability(&finding.rule_id);
    widgets::muted(ui, &format!("Confirmed scope: {}", scope.label()));
    if finding.rule_id == "PH-LAB-095-01" {
        for (label, value) in saved.review.context.service_incentive_leave.details() {
            widgets::muted(ui, &format!("{label}: {value}"));
        }
        let basis = saved.review.context.service_incentive_leave.basis.trim();
        if !basis.is_empty() {
            ui.add(
                egui::Label::new(format!("Reviewer-provided eligibility basis: {basis}"))
                    .wrap()
                    .selectable(true),
            );
        }
    }
    if let Some(scope) = saved.review.context.additional_checks.get(&finding.rule_id) {
        widgets::muted(
            ui,
            &format!(
                "Review-period date: {}",
                if scope.review_on.is_empty() {
                    "Not recorded"
                } else {
                    &scope.review_on
                }
            ),
        );
        widgets::muted(
            ui,
            &format!(
                "Exceptions reviewed: {}",
                if scope.exceptions_reviewed {
                    "Yes (reviewer assertion)"
                } else {
                    "Not established"
                }
            ),
        );
        if !scope.basis.trim().is_empty() {
            ui.add(
                egui::Label::new(format!("Reviewer-provided basis: {}", scope.basis))
                    .wrap()
                    .selectable(true),
            );
        }
    }
    if let Some(source) = &finding.source {
        widgets::muted(ui, &format!("Saved source: {}", source.key));
        egui::CollapsingHeader::new("Source and profile details")
            .id_salt(("finding-source", saved.id, &finding.rule_id))
            .show(ui, |ui| {
                ui.add(
                    egui::Label::new(format!("Source SHA-256: {}", source.sha256))
                        .wrap()
                        .selectable(true),
                );
                ui.add(
                    egui::Label::new(format!("Reading SHA-256: {}", source.text_sha256))
                        .wrap()
                        .selectable(true),
                );
                ui.add(egui::Label::new(&source.url).wrap().selectable(true));
            });
    }
    for evidence in &finding.evidence {
        if ui
            .add_enabled(
                can_jump,
                egui::Button::new(format!("Show passage · {}", evidence.location.label()))
                    .small()
                    .wrap(),
            )
            .clicked()
        {
            action = Some(ReviewAction::Passage {
                hash: saved.review.document_sha256.clone(),
                evidence: evidence.clone(),
            });
        }
        ui.add(egui::Label::new(&evidence.text).wrap().selectable(true));
    }
    action
}

pub fn show_review(
    ui: &mut Ui,
    saved: &SavedReview,
    current: Option<&SavedExtraction>,
    current_reading_sha: Option<&str>,
    workspace: &Workspace,
    tools: &mut crate::review_tools::ReviewTools,
    editing: Option<&mut bool>,
) -> Option<ReviewAction> {
    let mut action = None;
    let workflow = workspace.review_workflow(saved.id);
    let recorded = workflow
        .as_ref()
        .ok()
        .and_then(|w| w.document_version.as_ref())
        .and_then(|v| v.reading_sha256.as_deref());
    let can_jump = workflow.is_ok()
        && current.is_some_and(|c| matching_reading(saved, c, current_reading_sha, recorded));
    widgets::card(ui).inner_margin(16).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        let id = ui.make_persistent_id(("finding-cards",saved.id));
        let mut selection = finding_cards::Selection::load(ui, id, &saved.review);
        let visible = selection.header(ui, &saved.review);
        ui.horizontal_wrapped(|ui| {
            if let Some(editing) = editing && !*editing && ui.button("Review or change scope").clicked() {
                *editing = true;
            }
            if let Ok(state) = &workflow {
                ui.menu_button("Report actions", |ui| tools.header(ui,workspace,state));
            }
        });
        tools.export_status(ui);
        if let Err(error) = &workflow {ui.colored_label(palette(ui).red,error.to_string());}
        ui.label(RichText::new(format!("Saved review #{} · Numeric checks only. No overall compliance verdict.", saved.id)).size(12.5).color(palette(ui).muted));
        if current.is_some() && !can_jump {
            ui.colored_label(palette(ui).amber,"The displayed file or reading method differs from this saved review. Its findings remain historical; passage navigation is disabled. Open its exact saved reading or prepare a fresh review.");
            if recorded.is_some() && ui.button("Open exact saved reading").clicked(){action=Some(ReviewAction::SavedReading{review:Box::new(saved.clone())});}
        }else if !can_jump {widgets::muted(ui,"Open the connected review and wait for text reading to navigate document passages.");}
        if recorded.is_none() && workflow.is_ok(){widgets::muted(ui,"This earlier review did not record an exact reading. Any passage shown requires matching file bytes and saved text; its original reading method is not established.");}
        // Wait for the previous card to collapse before measuring the new one.
        let reveal_id=id.with("reveal");
        let reveal=ui.data_mut(|d|d.remove_temp::<usize>(reveal_id));
        let previous=selection.expanded;
        for index in visible {
            let finding=&saved.review.findings[index];
            ui.push_id((saved.id, &finding.rule_id), |ui| {
                let border=if selection.expanded==Some(index){palette(ui).accent}else{palette(ui).border};
                let card=widgets::card(ui).stroke(egui::Stroke::new(1.,border)).inner_margin(13).corner_radius(9).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    if !selection.toggle(ui, index, finding) {return;}
                    finding_cards::figures(ui,&saved.review,finding);
                    ui.label(&finding.explanation);
                    ui.horizontal_wrapped(|ui| {
                        widgets::icon(ui,widgets::Icon::Library,18.0,palette(ui).accent);
                        if ui.add(egui::Button::new(RichText::new(&finding.article).color(palette(ui).accent).underline()).frame(false).wrap())
                            .on_hover_text("Open supporting provision offline").clicked() {
                            action=Some(ReviewAction::Provision{review:Box::new(saved.clone()),finding:index});
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        if let Some(first)=finding.evidence.first()
                            && ui.add_enabled(can_jump,egui::Button::new("View passage")).clicked() {
                            action=Some(ReviewAction::Passage{hash:saved.review.document_sha256.clone(),evidence:first.clone()});
                        }
                        if let Ok(state)=&workflow {tools.finding_button(ui,state,&finding.rule_id);}
                    });
                    if let Ok(state)=&workflow {tools.finding(ui,workspace,state,&finding.rule_id);}
                    egui::CollapsingHeader::new("Evidence and scope").id_salt(("details",saved.id,&finding.rule_id)).show(ui,|ui| {
                        if let Some(selected)=evidence_details(ui,saved,finding,can_jump) {
                            action=Some(selected);
                        }
                    });
                });
                if reveal==Some(index) && selection.expanded==reveal && !ui.clip_rect().contains_rect(card.response.rect) {
                    card.response.scroll_to_me(Some(egui::Align::TOP));
                }
            });
        }
        if previous!=selection.expanded && let Some(index)=selection.expanded {
            ui.data_mut(|data|data.insert_temp(reveal_id,index));
            ui.ctx().request_repaint();
        }
        ui.data_mut(|data|data.insert_temp(id,selection));
        if let Ok(state) = &workflow { tools.document(ui, workspace, state); }
        ui.add_space(12.0);
        egui::CollapsingHeader::new("Scope and limitations").id_salt(("limits",saved.id)).show(ui,|ui|{ui.label(&saved.review.limitation);});
        egui::CollapsingHeader::new("Snapshot and rule identifiers").id_salt(("hashes",saved.id)).show(ui,|ui| {
            if let Some(hash)=&saved.review.rule_pack_sha256 {ui.add(egui::Label::new(format!("Initial rule pack SHA-256: {hash}")).wrap().selectable(true));}
            for text in [format!("Rules: {}",saved.review.engine),format!("Document SHA-256: {}",saved.review.document_sha256),format!("Primary source SHA-256: {}",saved.review.source_sha256),format!("Reading-text SHA-256: {}",saved.review.source_text_sha256)] {ui.add(egui::Label::new(text).wrap().selectable(true));}
        });
    });
    action
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn passage_navigation_requires_the_exact_saved_reading_even_for_identical_file_bytes() {
        let report = complyph_extract::Report::failure(
            complyph_extract::Format::Pdf,
            complyph_extract::Status::Unreadable,
            "Fictional reading fixture",
        );
        let mut current = SavedExtraction {
            sha256: "same-file".into(),
            read_at: 0,
            report,
        };
        let review = SavedReview {
            id: 1,
            document_id: 1,
            created_at: 0,
            review: complyph_checks::review(&current.report, &current.sha256, Context::default()),
        };
        let original = complyph_core::document_history::reading_sha256(&current.report).unwrap();
        assert!(matching_reading(
            &review,
            &current,
            Some(&original),
            Some(&original)
        ));
        assert!(!matching_reading(&review, &current, None, Some(&original)));
        current.report.reading = Some(complyph_extract::ReadingInfo {
            profile: "different-reading-method".into(),
            details: vec![],
        });
        let changed = complyph_core::document_history::reading_sha256(&current.report).unwrap();
        assert!(!matching_reading(
            &review,
            &current,
            Some(&changed),
            Some(&original)
        ));
        current.sha256 = "different-file".into();
        assert!(!matching_reading(
            &review,
            &current,
            Some(&original),
            Some(&original)
        ));
        assert!(!matching_reading(&review, &current, Some(&changed), None));
    }
}
