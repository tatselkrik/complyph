use crate::{reader, text_navigation, theme::*, widgets};
use complyph_core::{Document, SavedExtraction};
use complyph_extract::Status;
use eframe::egui::{self, RichText, ScrollArea, Ui};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, Sender},
};

type Reply = (
    u64,
    Result<SavedExtraction, String>,
    Option<complyph_checks::Screening>,
);

// Only adjacent paragraphs in the same Word part can supply prose context.
// Never join header, table, text box or long chunked content to the selection.
fn nearby(ui: &mut Ui, units: &[complyph_extract::TextUnit], current: usize, before: bool) {
    use complyph_extract::Location::WordParagraph;
    let WordParagraph {
        part,
        paragraph,
        table_cell: None,
    } = &units[current].location
    else {
        return;
    };
    let mut context = Vec::new();
    for distance in 1..=4 {
        let index = if before {
            current.checked_sub(distance)
        } else {
            current.checked_add(distance)
        };
        let Some(unit) = index.and_then(|i| units.get(i)) else {
            break;
        };
        let WordParagraph {
            part: adjacent,
            paragraph: number,
            table_cell: None,
        } = &unit.location
        else {
            break;
        };
        let expected = if before {
            paragraph.checked_sub(distance)
        } else {
            paragraph.checked_add(distance)
        };
        if part != adjacent || Some(*number) != expected || unit.text.len() > 160 {
            break;
        }
        context.push(unit);
    }
    if before {
        context.reverse();
    }
    for unit in context {
        paragraph_row(ui, unit, false, |ui| {
            ui.add(
                egui::Label::new(
                    RichText::new(&unit.text)
                        .size(17.0)
                        .line_height(Some(25.0))
                        .color(palette(ui).body),
                )
                .wrap()
                .selectable(true),
            );
        });
    }
}

fn paragraph_row(
    ui: &mut Ui,
    unit: &complyph_extract::TextUnit,
    focused: bool,
    text: impl FnOnce(&mut Ui),
) {
    let complyph_extract::Location::WordParagraph { paragraph, .. } = &unit.location else {
        return;
    };
    ui.horizontal_top(|ui| {
        ui.add_sized(
            [36., 23.],
            egui::Label::new(
                RichText::new(paragraph.to_string())
                    .font(heading(13.))
                    .color(if focused {
                        palette(ui).accent
                    } else {
                        palette(ui).muted
                    }),
            )
            .selectable(false),
        )
        .accessible_name(unit.location.label())
        .on_hover_text(unit.location.label());
        ui.vertical(text);
    });
    ui.add_space(10.);
}

fn step_button(ui: &mut Ui, forward: bool, enabled: bool) -> bool {
    let name = if forward { "Next" } else { "Previous" };
    let response = ui
        .add_enabled(
            enabled,
            egui::Button::new("").min_size(egui::vec2(36., 36.)),
        )
        .accessible_name(name)
        .on_hover_text(format!("{name} location"));
    let center = response.rect.center();
    let dx = if forward { 3. } else { -3. };
    ui.painter().add(egui::Shape::line(
        vec![
            center + egui::vec2(-dx, -5.),
            center + egui::vec2(dx, 0.),
            center + egui::vec2(-dx, 5.),
        ],
        egui::Stroke::new(
            1.6,
            if enabled {
                palette(ui).ink
            } else {
                palette(ui).border
            },
        ),
    ));
    widgets::focus_ring(ui, &response, palette(ui).accent);
    response.clicked()
}

fn reader_header(
    ui: &mut Ui,
    units: &[complyph_extract::TextUnit],
    search: &mut String,
    focus: &mut bool,
    unit: &mut usize,
    chunk: &mut usize,
) -> Option<(usize, usize)> {
    let title = |ui: &mut Ui| {
        widgets::section(ui, widgets::Icon::Document, "Document text");
    };
    let inline = ui.available_width() >= 470.;
    if !inline || units.is_empty() {
        ui.horizontal(title);
    }
    if units.is_empty() {
        return None;
    }
    ui.horizontal(|ui| {
        if inline {
            title(ui);
        }
        ui.spacing_mut().item_spacing.x = 7.;
        widgets::icon(ui, widgets::Icon::Search, 17.0, palette(ui).muted);
        let response = ui
            .add(
                egui::TextEdit::singleline(search)
                    .hint_text("Search in document…")
                    .desired_width((ui.available_width() - 110.).clamp(80., 370.)),
            )
            .accessible_name("Find text");
        if std::mem::take(focus) {
            response.request_focus();
            response.scroll_to_me(Some(egui::Align::Center));
        }
        if response.changed() {
            *chunk = 0;
        }
        let query = search.to_lowercase();
        let matches: Vec<_> = units
            .iter()
            .enumerate()
            .filter(|(_, u)| query.is_empty() || u.text.to_lowercase().contains(&query))
            .map(|(i, _)| i)
            .collect();
        let mut current = matches.iter().position(|i| i == unit).unwrap_or(0);
        if step_button(ui, false, current > 0) {
            current -= 1;
        }
        if step_button(ui, true, current + 1 < matches.len()) {
            current += 1;
        }
        let index = *matches.get(current)?;
        if index != *unit {
            *unit = index;
            *chunk = 0;
        }
        Some((current + 1, matches.len()))
    })
    .inner
}

enum State {
    Idle,
    Reading,
    Finished(Box<SavedExtraction>),
    Failed(String),
}

pub struct ReaderView {
    ocr_settings: complyph_extract::OcrSettings,
    format: Option<complyph_extract::Format>,
    request_ocr: bool,
    ocr_running: bool,
    retained: bool,
    state: State,
    generation: u64,
    pub screening: Option<complyph_checks::Screening>,
    cancel: Option<reader::Cancel>,
    sender: Sender<Reply>,
    receiver: Receiver<Reply>,
    unit: usize,
    chunk: usize,
    search: String,
    focus_search: bool,
    passage: Option<text_navigation::Passage>,
    scroll_to_passage: bool,
    jump_error: Option<String>,
}

impl Default for ReaderView {
    fn default() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            ocr_settings: Default::default(),
            format: None,
            request_ocr: false,
            ocr_running: false,
            retained: false,
            state: State::Idle,
            generation: 0,
            screening: None,
            cancel: None,
            sender,
            receiver,
            unit: 0,
            chunk: 0,
            search: String::new(),
            focus_search: false,
            passage: None,
            scroll_to_passage: false,
            jump_error: None,
        }
    }
}

impl ReaderView {
    pub fn is_reading(&self) -> bool {
        matches!(self.state, State::Reading)
    }
    pub fn failure(&self) -> Option<&str> {
        match &self.state {
            State::Failed(error) => Some(error),
            _ => None,
        }
    }
    pub fn focus_find(&mut self) {
        self.focus_search = true;
    }
    pub fn is_retained(&self) -> bool {
        self.retained
    }
    pub fn open_retained(&mut self, saved: SavedExtraction) {
        self.clear();
        self.format = Some(saved.report.format);
        self.ocr_settings = saved
            .report
            .ocr
            .as_ref()
            .and_then(|o| o.processing.as_ref())
            .map(|p| p.settings.clone())
            .unwrap_or_default();
        self.retained = true;
        self.unit = 0;
        self.chunk = 0;
        self.search.clear();
        self.state = State::Finished(Box::new(saved));
    }
    pub fn take_ocr_request(&mut self) -> bool {
        std::mem::take(&mut self.request_ocr)
    }
    pub fn start_ocr(&mut self, document: Document, ctx: &egui::Context) {
        self.start_mode(document, Some(self.ocr_settings.clone()), None, ctx);
    }
    pub fn current(&self) -> Option<&SavedExtraction> {
        match &self.state {
            State::Finished(saved) => Some(saved),
            _ => None,
        }
    }

    pub fn clear(&mut self) {
        self.focus_search = false;
        self.search = String::new();
        self.ocr_settings = Default::default();
        self.format = None;
        self.retained = false;
        self.request_ocr = false;
        if let Some(cancel) = self.cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
        self.generation += 1;
        self.screening = None;
        self.state = State::Idle;
        self.passage = None;
        self.scroll_to_passage = false;
        self.jump_error = None;
    }

    pub fn start(&mut self, document: Document, ctx: &egui::Context) {
        self.start_mode(document, None, None, ctx);
    }
    pub fn start_offer(
        &mut self,
        document: Document,
        source: complyph_paths::FileGuard,
        ctx: &egui::Context,
    ) {
        self.start_mode(document, None, Some(source), ctx);
    }
    pub fn reread(&mut self, document: Document, ctx: &egui::Context) {
        let options = self
            .current()
            .and_then(|s| s.report.ocr.as_ref())
            .map(|_| self.ocr_settings.clone());
        self.start_mode(document, options, None, ctx);
    }
    fn start_mode(
        &mut self,
        document: Document,
        options: Option<complyph_extract::OcrSettings>,
        source: Option<complyph_paths::FileGuard>,
        ctx: &egui::Context,
    ) {
        self.clear();
        self.format = Some(document.kind.format());
        if let Some(options) = &options {
            self.ocr_settings = options.clone();
        }
        self.request_ocr = false;
        self.ocr_running = options.is_some();
        self.unit = 0;
        self.chunk = 0;
        self.search.clear();
        self.state = State::Reading;
        let cancel = Arc::new(AtomicBool::new(false));
        self.cancel = Some(cancel.clone());
        let generation = self.generation;
        let sender = self.sender.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = reader::read_once(&document, options, &cancel);
            drop(source);
            let screening = result
                .as_ref()
                .ok()
                .filter(|s| s.report.status == Status::Ready && !cancel.load(Ordering::Relaxed))
                .map(|s| complyph_checks::screen(&s.report, &s.sha256));
            let _ = sender.send((generation, result, screening));
            ctx.request_repaint();
        });
    }

    pub fn poll(&mut self) {
        while let Ok((generation, result, screening)) = self.receiver.try_recv() {
            if generation == self.generation {
                self.cancel = None;
                self.screening = screening;
                self.state = match result {
                    Ok(saved) => {
                        self.ocr_settings = saved
                            .report
                            .ocr
                            .as_ref()
                            .and_then(|o| o.processing.as_ref())
                            .map(|p| p.settings.clone())
                            .unwrap_or_default();
                        State::Finished(Box::new(saved))
                    }
                    Err(error) => State::Failed(error),
                };
            }
        }
    }

    pub fn jump_to(&mut self, hash: &str, evidence: &complyph_checks::Evidence) {
        let result = self
            .current()
            .ok_or_else(|| "Wait for this document to finish reading.".to_owned())
            .and_then(|saved| text_navigation::locate(saved, hash, evidence));
        match result {
            Ok(passage) => {
                self.unit = passage.unit;
                self.search.clear();
                if let Some(saved) = self.current() {
                    self.chunk = text_navigation::chunk_at(
                        &text_navigation::chunk_boundaries(&saved.report.units[self.unit].text),
                        passage.ranges[0].start,
                    );
                }
                self.passage = Some(passage);
                self.scroll_to_passage = true;
                self.jump_error = None;
            }
            Err(error) => {
                self.passage = None;
                self.jump_error = Some(error);
            }
        }
    }
    /// Returns true when the user requests a fresh read.
    pub fn show(&mut self, ui: &mut Ui, pane_height: f32) -> bool {
        let mut reread = false;
        widgets::card(ui).inner_margin(16).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.set_min_height((pane_height-36.0).max(0.0));
            let units = match &self.state {
                State::Finished(saved) if saved.report.text_bytes()>0 => saved.report.units.as_slice(),
                _ => &[],
            };
            let mut position=reader_header(ui,units,&mut self.search,&mut self.focus_search,&mut self.unit,&mut self.chunk);
            ui.separator();
            if let Some(error)=&self.jump_error {ui.colored_label(palette(ui).amber,error);}
            match &self.state {
                State::Idle => { widgets::muted(ui, "Choose a document to read its text locally."); }
                State::Reading => {
                    ui.horizontal(|ui| { ui.spinner(); ui.label(if self.ocr_running { "Recognizing pages locally…" } else { "Reading locally…" }); });
                    if self.ocr_running { widgets::muted(ui,"Up to 20 PDF pages per run; processing stops at 120 seconds. No OCR service or document upload is used."); }
                    widgets::muted(ui, "The original is unchanged. No document content is sent online.");
                    if widgets::secondary(ui, "Cancel reading").clicked() {
                        self.clear();
                        self.state = State::Failed("Reading cancelled. The original is unchanged.".into());
                    }
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
                }
                State::Failed(error) => {
                    ui.colored_label(palette(ui).red, error);
                    reread = widgets::secondary(ui, "Read again").clicked();
                    if !self.retained && self.format==Some(complyph_extract::Format::Pdf) {
                        ocr_controls(ui,&mut self.ocr_settings);
                        if ui.button("Try local OCR").clicked(){self.request_ocr=true;}
                    }
                }
                State::Finished(saved) => {
                    let report = &saved.report;
                    if self.retained {
                        ui.label(RichText::new("Saved version · The current file has not been rechecked.").size(14.0).color(palette(ui).amber));
                    }
                    if let Some(passage)=&mut self.passage {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().interact_size.y=26.;
                            ui.label(RichText::new("Finding passage").font(heading(14.)).color(palette(ui).amber));
                            if passage.ranges.len()>1 {
                                ui.label(format!("{} identical matches · {} selected",passage.ranges.len(),passage.active+1));
                                if ui.button("Next match").clicked(){passage.active=(passage.active+1)%passage.ranges.len();self.scroll_to_passage=true;}
                            }
                            let jump=if self.unit==passage.unit && self.search.is_empty() {"Center passage"}else{"Show selected passage"};
                            if ui.link(RichText::new(jump).color(palette(ui).accent).underline()).clicked(){self.scroll_to_passage=true;}
                        });
                        if self.scroll_to_passage {
                            self.unit=passage.unit;self.search.clear();position=Some((self.unit+1,units.len()));
                            self.chunk=text_navigation::chunk_at(&text_navigation::chunk_boundaries(&report.units[self.unit].text),passage.ranges[passage.active].start);
                        }
                    }
                    if report.status != Status::Ready {
                        widgets::pill(ui,report.status.label(),palette(ui).amber,palette(ui).amber_tint,false);
                        ui.label(&report.summary);
                    }
                    let blocking=report.warnings.iter().filter(|w|!routine_warning(w)).collect::<Vec<_>>();
                    if !blocking.is_empty(){
                        widgets::pill(ui,"Manual review needed",palette(ui).amber,palette(ui).amber_tint,false);
                        ui.colored_label(palette(ui).amber,format!("{} reading warning(s) prevent numeric conclusions.",blocking.len()));
                        egui::CollapsingHeader::new("Inspect reading warnings").show(ui,|ui|{for warning in blocking {ui.colored_label(palette(ui).amber,warning);}});
                    }
                    if !self.retained && report.format == complyph_extract::Format::Pdf && matches!(report.status, Status::Ready | Status::NeedsOcr | Status::Unreadable) {
                        ocr_controls(ui,&mut self.ocr_settings);
                        if ui.button(if report.ocr.is_some() { "Run local OCR again" } else { "Run local OCR" }).clicked() { self.request_ocr = true; }
                        widgets::muted(ui,"Recognize every PDF page offline. OCR can misread confident-looking numbers; compare the result with the original.");
                    }
                    if !units.is_empty() {
                        if let Some((current,total))=position {
                            let unit=&units[self.unit];
                            if let Some(info)=&report.reading {for detail in info.details.iter().filter(|d|d.location==unit.location){widgets::muted(ui,&detail.message);}}
                            // UTF-8-safe display chunks keep one unusually long paragraph/page responsive.
                            let boundaries = text_navigation::chunk_boundaries(&unit.text);
                            let count = boundaries.len().saturating_sub(1).max(1);
                            self.chunk = self.chunk.min(count - 1);
                            if count > 1 {
                                ui.horizontal_wrapped(|ui| {
                                    if ui.add_enabled(self.chunk > 0, egui::Button::new("Earlier text")).clicked() { self.chunk -= 1; }
                                    if ui.add_enabled(self.chunk + 1 < count, egui::Button::new("More text")).clicked() { self.chunk += 1; }
                                    ui.label(format!("Display section {} / {count} · same original location", self.chunk + 1));
                                });
                            }
                            let start=boundaries[self.chunk];let end=boundaries[self.chunk+1];
                            let uncertain=report.ocr.as_ref().and_then(|o|o.pages.get(self.unit));
                            if let Some(quality) = uncertain {
                                ui.colored_label(palette(ui).amber,format!("OCR page {} · {} words · {} low-confidence words",quality.page,quality.words,quality.uncertain.len()));
                                widgets::muted(ui,"OCR highlights mark low recognition confidence; a selected finding highlights its evidence instead. Check all numbers even when unflagged.");
                                if let Some(processing)=&quality.processing {widgets::muted(ui,&processing.label());}
                            }
                            let ranges=self.passage.as_ref().filter(|p|p.unit==self.unit).map(|p|text_navigation::clip_ranges(&p.ranges,start..end)).unwrap_or_else(|| {
                                let flags:Vec<_>=uncertain.map(|p|p.uncertain.iter().map(|w|w.start..w.end).collect()).unwrap_or_default();
                                text_navigation::clip_ranges(&flags,start..end)
                            });
                            let scroll=self.passage.as_ref().filter(|p|p.unit==self.unit && self.scroll_to_passage).map(|p|p.ranges[p.active].start.saturating_sub(start));
                            self.scroll_to_passage=false;
                            let text = if unit.text.is_empty() { "No selectable text on this page. It may be blank or require OCR." }
                                else { &unit.text[boundaries[self.chunk]..boundaries[self.chunk + 1]] };
                            // Reserve the card margins, text inset and two footer rows.
                            let reserved=34.+12.+2.*ui.spacing().interact_size.y+6.*ui.spacing().item_spacing.y;
                            let height=(pane_height-(ui.next_widget_position().y-ui.min_rect().top())-reserved).max(190.);
                            let text_frame=egui::Frame::new().inner_margin(6).show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ScrollArea::vertical().id_salt(("private-reader", self.generation, self.unit, self.chunk))
                                    .max_height(height).auto_shrink([false,false]).show(ui, |ui| {
                                    let paragraphs = matches!(unit.location, complyph_extract::Location::WordParagraph{table_cell:None,..}) && count==1 && self.search.is_empty();
                                    let render_text=|ui:&mut Ui| {
                                        let selected=ui.scope(|ui|text_navigation::highlighted_label(ui,text,&ranges,scroll));
                                        if self.passage.as_ref().is_some_and(|p|p.unit==self.unit) && !ranges.is_empty() {
                                            let r=selected.response.rect;
                                            ui.painter().line_segment([r.left_top()-egui::vec2(5.0,0.0),r.left_bottom()-egui::vec2(5.0,0.0)],egui::Stroke::new(3.0,palette(ui).amber));
                                        }
                                    };
                                    if paragraphs {
                                        nearby(ui,units,self.unit,true);
                                        paragraph_row(ui,unit,true,render_text);
                                        nearby(ui,units,self.unit,false);
                                    } else {
                                        render_text(ui);
                                    }
                                });
                            });
                            if scroll.is_some() && !ui.clip_rect().contains_rect(text_frame.response.rect) {
                                // The inner text viewport may itself be below
                                // the outer pane's clip after controls wrap.
                                ui.scroll_to_rect(text_frame.response.rect,Some(egui::Align::Center));
                            }
                            ui.separator();
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(unit.location.label()).font(heading(14.)).color(palette(ui).ink));
                                let kind=match (self.search.is_empty(),total) {
                                    (true,1)=>"location",(true,_)=>"locations",
                                    (false,1)=>"matching location",(false,_)=>"matching locations",
                                };
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                                    ui.label(RichText::new(format!("{current} of {total} {kind}")).size(14.).color(palette(ui).muted));
                                });
                            });
                        } else {
                            ui.label("No matching locations.");
                        }
                    }
                    ui.horizontal_wrapped(|ui| {
                        if !self.retained { reread = widgets::secondary(ui,"Read again").clicked(); }
                        ui.menu_button("Reading details", |ui| {
                            ui.set_max_width(390.);
                            ScrollArea::vertical().max_height(240.).show(ui,|ui|{
                            ui.label(&report.summary);
                            widgets::muted(ui,&format!("{} text bytes", report.text_bytes()));
                            for warning in &report.warnings {widgets::muted(ui,warning);}
                            });
                        });
                        ui.label(RichText::new(format!("{} · {}", report.status.label(), super::app::format_date(saved.read_at))).size(13.0).color(palette(ui).muted));
                    });
                }
            }
        });
        reread
    }
}

impl Drop for ReaderView {
    fn drop(&mut self) {
        if let Some(cancel) = &self.cancel {
            cancel.store(true, Ordering::Relaxed);
        }
    }
}

fn routine_warning(warning: &str) -> bool {
    [
        complyph_extract::PDF_LAYOUT_WARNING,
        complyph_extract::DOCX_LAYOUT_WARNING,
        complyph_extract::LEGACY_DOCX_LAYOUT_WARNING,
        complyph_extract::OCR_WARNING,
    ]
    .contains(&warning)
}
fn ocr_controls(ui: &mut Ui, settings: &mut complyph_extract::OcrSettings) {
    egui::CollapsingHeader::new("OCR options").show(ui,|ui|{
        ui.label("Rotate page images clockwise");
        egui::ComboBox::from_id_salt("ocr-rotation").selected_text(settings.rotation.label()).show_ui(ui,|ui|{for rotation in complyph_extract::OcrRotation::ALL {ui.selectable_value(&mut settings.rotation,rotation,rotation.label());}});
        ui.label("Reading layout");
        egui::ComboBox::from_id_salt("ocr-layout").selected_text(settings.layout.label()).show_ui(ui,|ui|{for layout in complyph_extract::OcrLayout::ALL {ui.selectable_value(&mut settings.layout,layout,layout.label());}});
        ui.checkbox(&mut settings.enhance_scan,"Enhance faint scans and straighten slight skew");
        widgets::muted(ui,"Options apply to every page. The PDF's own page rotation is respected first. Enhancement adjusts pixels; it does not correct words or numbers. Scattered-text mode does not establish reading order and requires manual review.");
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use complyph_extract::{Format, Location, Report, TextUnit};

    #[test]
    fn late_cancelled_reply_cannot_replace_the_selected_retained_reading() {
        let report = complyph_extract::extract(
            Format::Docx,
            include_bytes!("../../../examples/Synthetic labour issues.docx"),
        );
        let saved = SavedExtraction {
            sha256: "fictional-selected-version".into(),
            read_at: 0,
            report,
        };
        let mut view = ReaderView::default();
        let old_generation = view.generation;
        let cancelled = Arc::new(AtomicBool::new(false));
        view.cancel = Some(cancelled.clone());
        view.state = State::Reading;
        view.open_retained(saved.clone());
        assert!(cancelled.load(Ordering::Relaxed));
        let mut stale = saved.clone();
        stale.sha256 = "fictional-earlier-version".into();
        view.sender.send((old_generation, Ok(stale), None)).unwrap();
        view.sender
            .send((old_generation, Err("Earlier read failed.".into()), None))
            .unwrap();
        view.poll();
        assert!(view.is_retained());
        assert_eq!(view.current().unwrap().sha256, saved.sha256);
        assert_eq!(view.current().unwrap().report, saved.report);
        view.clear();
        view.sender.send((old_generation, Ok(saved), None)).unwrap();
        view.poll();
        assert!(view.current().is_none());
    }

    #[test]
    fn passage_jump_scrolls_the_outer_pane_to_the_text_viewport() {
        let location = Location::PdfPage { page: 1 };
        let evidence = complyph_checks::Evidence {
            location: location.clone(),
            text: "Regular meal period is 60 minutes of time-off".into(),
            hundredths: Some(6000),
        };
        let saved = SavedExtraction {
            sha256: "synthetic".into(),
            read_at: 0,
            report: Report {
                reading: None,
                engine: complyph_extract::ENGINE.into(),
                ocr: None,
                format: Format::Pdf,
                status: Status::Ready,
                summary: "PDF text read locally. Page numbers refer to the original PDF.".into(),
                units: vec![TextUnit {
                    location,
                    text: format!(
                        "{}{}.",
                        "Fictional introductory paragraph.\n".repeat(30),
                        evidence.text
                    ),
                }],
                warnings: vec![complyph_extract::PDF_LAYOUT_WARNING.into()],
            },
        };
        let mut view = ReaderView::default();
        view.state = State::Finished(Box::new(saved));
        let ctx = egui::Context::default();
        let mut offset = 0.0;
        let mut frame = |view: &mut ReaderView, time: f64| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(440.0, 520.0),
                    )),
                    time: Some(time),
                    ..Default::default()
                },
                |ui| {
                    // Leave only the space below compact navigation and the summary.
                    // At 500 points the new, shorter controls already fit with the passage.
                    let shown = ScrollArea::vertical()
                        .id_salt("outer-reader-test")
                        .max_height(240.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            view.show(ui, 240.0);
                        });
                    offset = shown.state.clamped_offset().y;
                },
            );
            output.textures_delta.clear();
            offset
        };
        let before = frame(&mut view, 0.0);
        view.jump_to("synthetic", &evidence);
        let mut after = 0.0;
        for i in 1..=12 {
            after = frame(&mut view, i as f64 * 0.1);
        }
        assert!(view.passage.is_some());
        assert!(
            after > before + 20.0,
            "The passage viewport remained below the visible pane: before={before}, after={after}"
        );
    }
}
