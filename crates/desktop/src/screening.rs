//! Tentative, in-memory priorities for the current reading. Only an explicit
//! save rechecks the original and evaluates HR's confirmed facts.
use super::{CheckView, ReviewAction, approved_source, finding_cards, widgets};
use crate::theme::*;
use complyph_checks::{Applicability, Context, Finding, Outcome, Review, Screening, Signal};
use complyph_core::{Document, SavedExtraction, SavedReview, Workspace};
use complyph_library::LibraryCatalog;
use eframe::egui::{self, RichText, Ui};

pub(super) struct Screen {
    raw: Screening,
    current: Result<Review, String>,
    token: Option<(u64, i64)>,
}

fn period_warning(context: &Context, id: &str) -> Option<String> {
    let scope = context.additional_checks.get(id)?;
    if scope.coverage != Applicability::Covered {
        return None;
    }
    complyph_checks::initial_rules()
        .iter()
        .find(|rule| rule.id == id)?
        .period_warning(&scope.review_on)
}

impl Screen {
    fn new(raw: Screening, catalog: &LibraryCatalog) -> Self {
        let mut screen = Self {
            raw,
            current: Err(String::new()),
            token: None,
        };
        screen.refresh(catalog);
        screen
    }

    pub(super) fn refresh(&mut self, catalog: &LibraryCatalog) {
        let token = catalog.change_token().ok();
        if token.is_some() && token == self.token {
            return;
        }
        self.token = token;
        self.current = (|| {
            approved_source(catalog)?;
            let before = catalog.change_token().map_err(|e| e.to_string())?;
            let latest = crate::library_rules::apply(catalog, self.raw.evidence.clone())?;
            if catalog.change_token().ok() != Some(before) {
                return Err("Library changed. Rechecking the sources.".into());
            }
            self.token = Some(before);
            Ok(latest)
        })();
    }

    fn priority(&self, index: usize, f: &Finding, context: &Context) -> Signal {
        let signal = self.raw.signals[index];
        if signal != Signal::NoMatch
            && (f.outcome == Outcome::NeedsReview || period_warning(context, &f.rule_id).is_some())
        {
            Signal::Inspect
        } else {
            signal
        }
    }

    fn ordered(&self, review: &Review, context: &Context) -> Vec<(Signal, usize)> {
        let mut ordered: Vec<_> = review
            .findings
            .iter()
            .enumerate()
            .map(|(index, f)| (self.priority(index, f, context), index))
            .filter(|(signal, _)| *signal != Signal::NoMatch)
            .collect();
        ordered.sort_by_key(|entry| entry.0);
        ordered
    }

    fn first_passage(&self, context: &Context) -> Option<ReviewAction> {
        let review = self.current.as_ref().ok()?;
        let (priority, index) = self.ordered(review, context).into_iter().next()?;
        if priority == Signal::OtherMatch {
            return None;
        }
        Some(ReviewAction::Passage {
            hash: review.document_sha256.clone(),
            evidence: review.findings[index].evidence.first()?.clone(),
        })
    }

    pub(super) fn show(
        &self,
        ui: &mut Ui,
        context: &mut Context,
        editing: &mut bool,
    ) -> Option<ReviewAction> {
        let review = match &self.current {
            Ok(review) => review,
            Err(error) => {
                ui.colored_label(
                    palette(ui).amber,
                    format!("Automatic checks unavailable. {error}"),
                );
                return None;
            }
        };
        let ordered = self.ordered(review, context);
        let flags = ordered
            .iter()
            .filter(|(s, _)| *s == Signal::PossibleIssue)
            .count();
        let uncertain = ordered
            .iter()
            .filter(|(s, _)| *s == Signal::Inspect)
            .count();
        let other = ordered.len() - flags - uncertain;
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            widgets::section(ui, widgets::Icon::Review, "Automatic flags");
            widgets::pill(
                ui,
                "Review not saved",
                palette(ui).accent,
                palette(ui).info_tint,
                false,
            );
        });
        if !self.raw.readable {
            ui.colored_label(palette(ui).amber,if review.ocr.is_some(){
                "Check OCR text against each page before saving. These passages need human review."
            }else{"Incomplete or uncertain reading. Check the original. Numeric flags are unavailable."});
        } else if flags + uncertain == 0 {
            ui.label("No numeric issues flagged by the supported checks. Other wording or missing terms may still need review.");
        } else {
            let mut summary = Vec::new();
            if flags > 0 {
                summary.push(if flags == 1 {
                    "1 possible issue".into()
                } else {
                    format!("{flags} possible issues")
                });
            }
            if uncertain > 0 {
                summary.push(format!("Needs review ({uncertain})"));
            }
            ui.label(summary.join("  ·  "));
        }
        widgets::muted(
            ui,
            "Check the passage and legal basis, then open HR review. Flags are preliminary.",
        );
        if review
            .findings
            .iter()
            .any(|f| f.outcome == Outcome::NeedsReview)
        {
            ui.colored_label(
                palette(ui).amber,
                "Some checks are on hold. Review source changes in Legal library.",
            );
        }
        finding_cards::hr_prompts(ui, review);
        ui.add_space(6.);
        let mut show_card = |ui: &mut Ui, signal: Signal, index: usize| {
            let f = &review.findings[index];
            ui.push_id((&review.document_sha256,&f.rule_id),|ui|{
                widgets::card(ui).show(ui,|ui|{
                    ui.set_min_width(ui.available_width());
                    let (label,fg,bg)=match signal {
                        _ if context.applicability(&f.rule_id) == Applicability::OutsideScope => ("Not applicable",palette(ui).muted,palette(ui).canvas),
                        Signal::PossibleIssue=>("Possible issue",palette(ui).red,palette(ui).red_tint),
                        Signal::Inspect=>("Needs review",palette(ui).amber,palette(ui).amber_tint),
                        _=>("Other match",palette(ui).muted,palette(ui).canvas),
                    };
                    ui.horizontal_wrapped(|ui|{
                        widgets::pill(ui,label,fg,bg,true);
                        ui.label(RichText::new(&f.title).font(heading(17.)));
                    });
                    if f.outcome==Outcome::NeedsReview {
                        ui.label(&f.explanation);
                    } else if let Some(warning)=period_warning(context,&f.rule_id) {
                        ui.label(warning);
                    } else if signal==Signal::PossibleIssue && context.applicability(&f.rule_id)!=Applicability::OutsideScope {
                        if let Some((value,limit,reference))=finding_cards::reference_figures(f){
                            ui.label(RichText::new(format!("Document {value}  ·  {limit} {reference}")).strong().color(fg));
                        }
                    } else if signal==Signal::Inspect && self.raw.readable {
                        widgets::muted(ui,"Check the full wording for conditions, missing context or conflicting figures.");
                    }
                    if f.rule_id.starts_with("PH-PHIC-") && signal!=Signal::Inspect {
                        widgets::muted(ui,"PhilHealth figures cover 2025–2026. Check 2027 manually.");
                    }
                    let first=&f.evidence[0];
                    egui::Frame::new().inner_margin(12).corner_radius(8).fill(palette(ui).info_tint).show(ui,|ui|{
                        ui.set_min_width(ui.available_width());
                        ui.label(RichText::new(format!("“{}”",first.text)).color(palette(ui).ink));
                    });
                    widgets::muted(ui,&format!("{}  ·  {}",first.location.label(),f.article));
                    ui.horizontal_wrapped(|ui|{
                        if widgets::secondary(ui,"View passage").clicked(){
                            action=Some(ReviewAction::Passage{hash:review.document_sha256.clone(),evidence:first.clone()});
                        }
                        if widgets::secondary(ui,"Legal basis").clicked(){action=Some(ReviewAction::ScreenProvision(index));}
                    });
                    if f.evidence.len()>1 {
                        ui.collapsing(format!("More passages ({})",f.evidence.len()-1),|ui|{
                            for e in &f.evidence[1..]{
                                ui.label(&e.text);
                                if ui.link(e.location.label()).clicked(){
                                    action=Some(ReviewAction::Passage{hash:review.document_sha256.clone(),evidence:e.clone()});
                                }
                            }
                        });
                    }
                    if f.outcome!=Outcome::NeedsReview {
                        decision(ui,context,f,signal);
                    }
                });
            });
            ui.add_space(8.);
        };
        for &(signal, index) in &ordered[..flags + uncertain] {
            show_card(ui, signal, index);
        }
        if other > 0 {
            ui.collapsing(format!("Other matched terms ({other})"), |ui| {
                for &(signal, index) in &ordered[flags + uncertain..] {
                    show_card(ui, signal, index);
                }
            });
        }
        let unmatched = review.findings.len() - ordered.len();
        if unmatched > 0 {
            ui.collapsing(format!("No matching text ({unmatched})"), |ui| {
                widgets::muted(
                    ui,
                    "No supported passage was identified. A rule may still apply.",
                );
                for f in &review.findings {
                    if f.evidence.is_empty() {
                        ui.label(&f.title);
                    }
                }
            });
        }
        if ui.button("Advanced checks").clicked() {
            *editing = true;
            ui.scroll_to_cursor(Some(egui::Align::TOP));
        }
        action
    }
}

fn decision(ui: &mut Ui, context: &mut Context, finding: &Finding, signal: Signal) {
    let id = &finding.rule_id;
    let status = match context.applicability(id) {
        Applicability::Unknown => "HR review",
        Applicability::Covered => "HR review · Applies",
        Applicability::OutsideScope => "HR review · Not applicable",
    };
    egui::CollapsingHeader::new(status)
        .id_salt("hr")
        .show(ui, |ui| {
            if let Some((_, _, help)) = super::LABOUR.iter().find(|(rule, _, _)| rule == id) {
                widgets::muted(ui, help);
                let value = super::labour_scope(context, id);
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(
                        value,
                        Applicability::Covered,
                        if signal == Signal::PossibleIssue {
                            "Confirm issue"
                        } else {
                            "Applies"
                        },
                    );
                    ui.selectable_value(value, Applicability::OutsideScope, "Not applicable");
                    ui.selectable_value(value, Applicability::Unknown, "Needs review");
                });
            } else if id == "PH-LAB-095-01" {
                super::sil_scope(ui, &mut context.service_incentive_leave);
            } else if let Some(rule) = complyph_checks::initial_rules()
                .iter()
                .find(|r| r.id == *id)
            {
                super::additional_scope(
                    ui,
                    rule,
                    context.additional_checks.entry(id.clone()).or_default(),
                );
            }
        });
}

impl CheckView {
    pub fn has_saved_review(&self) -> bool {
        self.result.is_some()
    }

    pub fn accept_screen(
        &mut self,
        raw: Screening,
        catalog: &LibraryCatalog,
    ) -> Option<ReviewAction> {
        if self.result.is_some() || self.historical_reading {
            return None;
        }
        self.screen = Some(Screen::new(raw, catalog));
        self.screen.as_ref()?.first_passage(&self.context)
    }

    pub fn open_basis(
        &self,
        view: &mut crate::provision_view::ProvisionView,
        catalog: &LibraryCatalog,
        index: usize,
    ) {
        if let Some(Ok(review)) = self.screen.as_ref().map(|s| &s.current) {
            view.open_evidence(catalog, review, index);
        }
    }

    pub fn toggle_save(&mut self) {
        self.confirming = !self.confirming || self.editing;
        self.scroll_to_save = self.confirming;
    }

    fn save(
        &self,
        workspace: &Workspace,
        catalog: &LibraryCatalog,
        document: &Document,
        saved: &SavedExtraction,
    ) -> Result<SavedReview, String> {
        if self.historical_reading
            || !self.context.operative_terms_confirmed
            || saved.report.status != complyph_extract::Status::Ready
            || (saved.report.ocr.is_some() && !self.context.ocr_text_confirmed)
        {
            return Err("Verify the current reading against the original first.".into());
        }
        approved_source(catalog)?;
        let review = crate::library_rules::apply(
            catalog,
            complyph_checks::review(&saved.report, &saved.sha256, self.context.clone()),
        )?;
        workspace
            .keep_review(document, saved, review)
            .map_err(|e| e.to_string())
    }

    pub(super) fn save_panel(
        &mut self,
        ui: &mut Ui,
        workspace: &Workspace,
        catalog: &LibraryCatalog,
        document: &Document,
        saved: Option<&SavedExtraction>,
    ) {
        if self.historical_reading {
            return;
        }
        if std::mem::take(&mut self.scroll_to_save) {
            ui.scroll_to_cursor(Some(egui::Align::TOP));
        }
        widgets::card(ui).show(ui,|ui|{
            ui.label(RichText::new("Save a local review").font(heading(18.)));
            if let Some(screen) = &self.screen {
                let mut covered=0;
                let mut excluded=0;
                let active = screen.raw.evidence.findings.iter().map(|f| &f.rule_id)
                    .chain(self.context.additional_checks.keys().filter(|id| {
                        complyph_checks::initial_rules().iter().any(|r| r.on_match && r.id == **id)
                            && !screen.raw.evidence.findings.iter().any(|f| f.rule_id == **id)
                    }));
                let mut total = 0;
                for id in active {
                    total += 1;
                    match self.context.applicability(id) {
                        Applicability::Covered=>covered+=1,
                        Applicability::OutsideScope=>excluded+=1,
                        Applicability::Unknown=>{}
                    }
                }
                ui.label(format!("{covered} apply  ·  {excluded} outside scope  ·  {} undecided",total-covered-excluded));
                if covered==0 && excluded==0 {
                    ui.colored_label(palette(ui).amber,"No decisions yet. Use HR review on a card or open Advanced checks before saving if you want numeric results.");
                }
            }
            ui.label("This saves the file name and path, extracted text and results on this PC for history and comparison.");
            widgets::muted(ui,"Only confirmed checks can produce numeric results. Undecided checks stay unresolved.");
            ui.checkbox(&mut self.context.operative_terms_confirmed,"I verified the extracted text against the original and checked that the terms apply to this document, not examples or quotations.");
            if saved.is_some_and(|s|s.report.ocr.is_some()) {
                ui.checkbox(&mut self.context.ocr_text_confirmed,"I checked every OCR page, including numbers and low-confidence words, against the original.");
            }
            if let Some(saved)=saved {
                let ready=self.context.operative_terms_confirmed && saved.report.status==complyph_extract::Status::Ready && (saved.report.ocr.is_none() || self.context.ocr_text_confirmed);
                if widgets::primary(ui,"Confirm and save",ready).clicked() {
                    match self.save(workspace,catalog,document,saved) {
                        Ok(review)=>{self.set_review(review);ui.scroll_to_cursor(Some(egui::Align::TOP));},
                        Err(error)=>self.error=Some(error),
                    }
                }
            }
            if let Some(error)=&self.error {ui.colored_label(palette(ui).red,error);}
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_reorders_matches_when_hr_changes_the_period() {
        let report = complyph_extract::extract(
            complyph_extract::Format::Docx,
            include_bytes!("../../../examples/Synthetic seven-domain issues.docx"),
        );
        let raw = complyph_checks::screen(&report, "fictional");
        let screen = Screen {
            current: Ok(raw.evidence.clone()),
            raw,
            token: None,
        };
        let review = screen.current.as_ref().unwrap();
        let mut context = Context::default();
        for (id, expected) in [
            ("PH-PHIC-RATE-01", Signal::Inspect),
            ("PH-SSS-TOTAL-01", Signal::PossibleIssue),
        ] {
            let index = review
                .findings
                .iter()
                .position(|f| f.rule_id == id)
                .unwrap();
            let priority = |c: &Context| {
                screen
                    .ordered(review, c)
                    .into_iter()
                    .find(|(_, i)| *i == index)
                    .unwrap()
                    .0
            };
            assert_eq!(priority(&context), Signal::PossibleIssue);
            let scope = context.additional_checks.entry(id.to_owned()).or_default();
            scope.coverage = Applicability::Covered;
            scope.review_on = "2027-01-01".into();
            assert_eq!(priority(&context), expected);
            context.additional_checks.get_mut(id).unwrap().review_on = "2026-12-31".into();
            assert_eq!(priority(&context), Signal::PossibleIssue);
        }
    }
}
