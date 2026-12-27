use crate::library_view::LibraryView;
use crate::theme::*;
use crate::widgets::{self, Icon};
use complyph_core::{Document, Preferences, Workspace, WorkspaceError, WorkspacePaths};
use complyph_library::{LibraryCatalog, LibrarySummary};
use eframe::egui::{
    self, Align, Align2, FontId, Frame, Layout, Margin, Rect, RichText, ScrollArea, Sense, Stroke,
    Ui, UiBuilder, pos2, vec2,
};
use egui_file_dialog::{FileDialog, Filter};
use jiff::{Timestamp, tz::TimeZone};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};

#[path = "desktop_quality.rs"]
pub(crate) mod quality;
#[path = "storage_view.rs"]
mod storage_view;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ReviewPane {
    #[default]
    Document,
    Findings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Review,
    Documents,
    Library,
    Reports,
    Settings,
}

impl Page {
    const ALL: [Self; 5] = [
        Self::Review,
        Self::Documents,
        Self::Library,
        Self::Reports,
        Self::Settings,
    ];
    fn key(self) -> &'static str {
        match self {
            Self::Review => "review",
            Self::Documents => "documents",
            Self::Library => "library",
            Self::Reports => "reports",
            Self::Settings => "settings",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Review => "Review",
            Self::Documents => "Documents",
            Self::Library => "Legal library",
            Self::Reports => "Reports",
            Self::Settings => "Settings",
        }
    }
    fn icon(self) -> Icon {
        match self {
            Self::Review => Icon::Review,
            Self::Documents => Icon::Document,
            Self::Library => Icon::Library,
            Self::Reports => Icon::Reports,
            Self::Settings => Icon::Settings,
        }
    }
    fn parse(key: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|p| p.key() == key)
            .unwrap_or(Self::Review)
    }
}

struct Message {
    files: VecDeque<Document>,
    errors: Vec<String>,
}

struct Notice {
    text: String,
    error: bool,
}

pub struct ComplyApp {
    paths: Option<WorkspacePaths>,
    workspace: Option<Workspace>,
    catalog: Option<LibraryCatalog>,
    library: LibrarySummary,
    library_error: Option<String>,
    library_view: LibraryView,
    guide: crate::user_guide::Guide,
    reader_view: crate::reader_view::ReaderView,
    check_view: crate::check_view::CheckView,
    review_tools: crate::review_tools::ReviewTools,
    document_versions: crate::document_versions::DocumentVersions,
    folder_watch: crate::folder_watch::FolderWatch,
    provision_view: crate::provision_view::ProvisionView,
    ai_view: crate::ai_view::AiView,
    ai_safety: crate::ai_safety::AiSafety,
    workspace_picker: FileDialog,
    import_source: Option<PathBuf>,
    startup_error: Option<String>,
    preferences: Preferences,
    page: Page,
    documents: Vec<Document>,
    selected: Option<i64>,
    temporary: Option<Document>,
    queued: VecDeque<Document>,
    reading_kept: bool,
    search: String,
    sender: Sender<Message>,
    receiver: Receiver<Message>,
    choosing: bool,
    notice: Option<Notice>,
    storage: Option<storage_view::StorageView>,
    pending_remove: Option<i64>,
    remove_focus: Option<i64>,
    file_dialog: FileDialog,
    review_pane: ReviewPane,
    focus_search: bool,
}

impl ComplyApp {
    pub fn new(paths: Result<WorkspacePaths, WorkspaceError>) -> Self {
        let (sender, receiver) = mpsc::channel();
        let mut app = Self {
            paths: None,
            workspace: None,
            catalog: None,
            library: LibrarySummary::default(),
            library_error: None,
            library_view: LibraryView::default(),
            guide: crate::user_guide::Guide::default(),
            reader_view: crate::reader_view::ReaderView::default(),
            check_view: crate::check_view::CheckView::default(),
            review_tools: crate::review_tools::ReviewTools::default(),
            document_versions: crate::document_versions::DocumentVersions::default(),
            folder_watch: crate::folder_watch::FolderWatch::default(),
            provision_view: crate::provision_view::ProvisionView::default(),
            ai_view: crate::ai_view::AiView::default(),
            ai_safety: crate::ai_safety::AiSafety::default(),
            workspace_picker: FileDialog::new()
                .title("Choose existing workspace folder")
                .as_modal(true),
            import_source: None,
            startup_error: None,
            preferences: Preferences::default(),
            page: Page::Review,
            documents: Vec::new(),
            selected: None,
            temporary: None,
            queued: VecDeque::new(),
            reading_kept: false,
            search: String::new(),
            sender,
            receiver,
            choosing: false,
            notice: None,
            storage: None,
            pending_remove: None,
            remove_focus: None,
            file_dialog: FileDialog::new()
                .title("Choose documents")
                .add_file_filter(
                    "PDF and Word documents",
                    Filter::new(|path: &std::path::Path| {
                        complyph_core::DocumentKind::from_path(path).is_some()
                    }),
                )
                .default_file_filter("PDF and Word documents")
                .default_size([760.0, 500.0])
                .show_new_folder_button(false)
                .show_pinned_folders(false)
                .show_devices(false)
                .show_removable_devices(false)
                .show_hidden_option(false)
                .show_system_files_option(false)
                .show_all_files_filter(false)
                .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                .as_modal(true),
            review_pane: ReviewPane::Document,
            focus_search: false,
        };
        match paths.and_then(|paths| Workspace::open(&paths).map(|workspace| (paths, workspace))) {
            Ok((paths, workspace)) => {
                match workspace.preferences() {
                    Ok(preferences) => app.preferences = preferences,
                    Err(error) => app.startup_error = Some(error.to_string()),
                }
                match workspace.documents() {
                    Ok(documents) => app.documents = documents,
                    Err(error) => app.startup_error = Some(error.to_string()),
                }
                match LibraryCatalog::open(&paths.library_dir) {
                    Ok(catalog) => {
                        if let Err(error) = app.library_view.load(&catalog) {
                            app.library_error = Some(error.to_string());
                        }
                        match catalog.summary() {
                            Ok(summary) => app.library = summary,
                            Err(error) => app.library_error = Some(error.to_string()),
                        }
                        app.catalog = Some(catalog);
                    }
                    Err(error) => app.library_error = Some(error.to_string()),
                }
                app.paths = Some(paths);
                app.workspace = Some(workspace);
                if app.preferences.remember_page {
                    app.page = Page::parse(&app.preferences.last_page);
                }
            }
            Err(error) => app.startup_error = Some(error.to_string()),
        }
        app
    }

    fn navigate(&mut self, page: Page) {
        self.storage = None;
        self.focus_search = false;
        self.page = page;
        self.preferences.last_page = page.key().to_owned();
        self.save_preferences();
    }

    fn save_preferences(&mut self) {
        if self.startup_error.is_some() {
            return;
        }
        if let Some(workspace) = &self.workspace
            && let Err(error) = workspace.save_preferences(&self.preferences)
        {
            self.notice = Some(Notice {
                text: error.to_string(),
                error: true,
            });
        }
    }

    fn choose_documents(&mut self, ctx: &egui::Context) {
        if self.choosing || self.workspace.is_none() || self.startup_error.is_some() {
            return;
        }
        self.file_dialog.pick_multiple();
        ctx.request_repaint();
    }

    fn accept_files(&mut self, files: Vec<PathBuf>, ctx: &egui::Context) {
        if files.is_empty() || self.choosing || self.startup_error.is_some() {
            return;
        }
        self.choosing = true;
        let sender = self.sender.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = sender.send(inspect_files(files));
            ctx.request_repaint();
        });
    }

    fn try_sample(&mut self, name: &str, ctx: &egui::Context) {
        let packaged = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|path| path.join("Samples").join(name)));
        #[cfg(debug_assertions)]
        let packaged = packaged.filter(|path| path.is_file()).or_else(|| {
            Some(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../examples")
                    .join(name),
            )
        });
        if let Some(path) = packaged.filter(|path| path.is_file()) {
            self.accept_files(vec![path], ctx);
        } else {
            self.notice = Some(Notice { text: "The synthetic Samples folder is missing. Reinstall the app or choose a PDF/DOCX file.".into(), error: true });
        }
    }

    fn active(&self) -> bool {
        self.temporary.is_some() || self.selected.is_some()
    }

    fn end_session(&mut self) {
        self.temporary = None;
        self.selected = None;
        self.queued.clear();
        self.reading_kept = false;
        self.reader_view.clear();
        self.check_view.clear();
        self.ai_view = Default::default();
        self.provision_view = Default::default();
        self.notice = None;
        if self.choosing {
            // Disconnect an earlier file selection so it cannot reopen after closing.
            (self.sender, self.receiver) = mpsc::channel();
            self.choosing = false;
        }
    }

    /// A fresh window, using the same in-memory review as a dropped file.
    pub(crate) fn open_offer(&mut self, offer: crate::offer::Offer, ctx: &egui::Context) {
        if self.startup_error.is_some() || self.workspace.is_none() {
            return;
        }
        // Do not change the user's remembered page just because another app launched us.
        self.page = Page::Review;
        self.reader_view
            .start_offer(offer.document.clone(), offer.source, ctx);
        self.temporary = Some(offer.document);
    }

    fn next_file(&mut self, ctx: &egui::Context) {
        let mut queue = std::mem::take(&mut self.queued);
        if let Some(document) = queue.pop_front() {
            self.end_session();
            self.queued = queue;
            self.review_pane = ReviewPane::Document;
            self.reader_view.start(document.clone(), ctx);
            self.temporary = Some(document);
        }
    }

    fn select_document(&mut self, id: i64, ctx: &egui::Context) {
        if let Some(document) = self.documents.iter().find(|d| d.id == id).cloned() {
            self.end_session();
            self.review_pane = ReviewPane::Document;
            self.selected = Some(id);
            self.reader_view.start(document, ctx);
        }
    }

    fn mark_kept(&mut self, id: i64) {
        self.reading_kept = true;
        self.temporary = None;
        self.selected = Some(id);
        match self
            .workspace
            .as_ref()
            .expect("saving requires a workspace")
            .documents()
        {
            Ok(documents) => self.documents = documents,
            Err(error) => {
                self.notice = Some(Notice {
                    text: format!("Saved. Reopen Documents to refresh the list. {error}"),
                    error: true,
                })
            }
        }
    }

    fn open_saved_review(&mut self, review: complyph_core::SavedReview, ctx: &egui::Context) {
        let reading = self
            .workspace
            .as_ref()
            .map(|w| w.reading_for_review(review.id));
        match reading {
            Some(Ok(Some(reading))) => {
                if reading.saved.sha256 != review.review.document_sha256
                    || reading.document_id != review.document_id
                {
                    self.notice = Some(Notice {
                        text: "The saved review changed. Refresh Reports before reopening it."
                            .into(),
                        error: true,
                    });
                    return;
                }
                self.end_session();
                self.selected = Some(review.document_id);
                self.reader_view.open_retained(reading.saved);
                self.check_view.set_review(review);
                self.review_pane = ReviewPane::Findings;
                self.notice=Some(Notice{text:"Showing the saved reading. Choose Review current file to start a new assessment.".into(),error:false});
            }
            Some(Ok(None)) => {
                self.select_document(review.document_id, ctx);
                self.check_view.set_review(review);
                self.notice=Some(Notice{text:"This earlier review did not record its complete reading. The current original is opened if available; passage navigation requires its matching file hash and evidence. No old text is reconstructed from a changed file.".into(),error:false});
            }
            Some(Err(error)) => {
                self.notice = Some(Notice {
                    text: error.to_string(),
                    error: true,
                })
            }
            None => return,
        }
        self.navigate(Page::Review);
    }

    fn messages(&mut self, ctx: &egui::Context) {
        while let Ok(message) = self.receiver.try_recv() {
            self.choosing = false;
            if !message.files.is_empty() {
                self.queued = message.files;
                self.next_file(ctx);
                self.navigate(Page::Review);
            }
            if !message.errors.is_empty() {
                self.notice = Some(Notice {
                    text: message.errors.join(" "),
                    error: true,
                });
            }
        }
    }

    fn open_guide(&mut self) {
        use crate::user_guide::Topic;
        self.guide.open(match self.page {
            Page::Review => Topic::Review,
            Page::Library => self.library_view.guide_topic(),
            Page::Documents | Page::Reports | Page::Settings => Topic::History,
        });
    }

    fn sidebar(&mut self, ui: &mut Ui, rect: Rect) {
        let compact = crate::layout::DesktopLayout::new(ui.ctx().content_rect()).compact_navigation;
        ui.painter().rect_filled(rect, 0, NAVY_DEEP);
        widgets::brand(ui.painter(), rect, compact);
        let inset = if compact { 10. } else { 12. };
        let nav = Rect::from_min_max(
            rect.min + vec2(inset, if compact { 74. } else { 88. }),
            rect.right_bottom() - vec2(inset, if compact { 12. } else { 165. }),
        );
        ui.scope_builder(UiBuilder::new().max_rect(nav), |ui| {
            ScrollArea::vertical()
                .id_salt("workspace-navigation")
                .max_height(nav.height())
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.;
                    for page in Page::ALL {
                        if !compact && matches!(page, Page::Review | Page::Settings) {
                            if page == Page::Settings {
                                ui.add_space(17.);
                            }
                            ui.label(
                                RichText::new(if page == Page::Review {
                                    "    WORKSPACE"
                                } else {
                                    "    TOOLS"
                                })
                                .font(heading(12.))
                                .color(NAV_MUTED),
                            );
                            ui.add_space(1.);
                        }
                        let count = if page == Page::Documents {
                            Some(self.documents.len())
                        } else {
                            None
                        };
                        if widgets::navigation(
                            ui,
                            page.label(),
                            page.icon(),
                            self.page == page,
                            count,
                            compact,
                        )
                        .clicked()
                        {
                            self.navigate(page);
                        }
                        ui.add_space(1.0);
                    }
                    if widgets::navigation(
                        ui,
                        "User guide",
                        Icon::Guide,
                        self.guide.is_open(),
                        None,
                        compact,
                    )
                    .on_hover_text("Open the offline guide (F1)")
                    .clicked()
                    {
                        self.open_guide();
                    }
                });
        });
        if !compact {
            let base = pos2(rect.left(), rect.bottom() - 70.);
            widgets::civic_footer(
                ui.painter(),
                Rect::from_min_size(base - vec2(0., 86.), vec2(rect.width(), 86.)),
            );
            widgets::paint_icon(
                ui.painter(),
                Rect::from_min_size(base + vec2(22., 24.), vec2(20., 20.)),
                Icon::Lock,
                NAV_ACTIVE,
            );
            ui.painter().text(
                base + vec2(55., 24.),
                Align2::LEFT_CENTER,
                "Local workspace",
                heading(14.),
                NAV_TEXT,
            );
            ui.painter().text(
                base + vec2(55., 45.),
                Align2::LEFT_CENTER,
                "On this computer",
                FontId::proportional(13.),
                NAV_MUTED,
            );
        }
    }

    fn topbar(&self, ui: &mut Ui, rect: Rect) {
        ui.painter().rect_filled(rect, 0, palette(ui).surface);
        ui.painter().line_segment(
            [rect.left_bottom(), rect.right_bottom()],
            Stroke::new(1.0, palette(ui).border),
        );
        let p = palette(ui);
        let start = rect.left_center() + vec2(if rect.width() < 920. { 16. } else { 30. }, 0.);
        widgets::paint_icon(
            ui.painter(),
            Rect::from_center_size(start + vec2(10., 0.), vec2(20., 20.)),
            self.page.icon(),
            p.accent,
        );
        let crumb = ui.painter().text(
            start + vec2(34., 0.),
            Align2::LEFT_CENTER,
            "Workspace",
            FontId::proportional(14.),
            p.muted,
        );
        widgets::paint_icon(
            ui.painter(),
            Rect::from_center_size(crumb.right_center() + vec2(18., 0.), vec2(15., 15.)),
            Icon::Arrow,
            p.muted,
        );
        ui.painter().text(
            crumb.right_center() + vec2(36., 0.),
            Align2::LEFT_CENTER,
            self.page.label(),
            heading(14.),
            p.ink,
        );
        let pill_rect = Rect::from_min_size(rect.right_center() - vec2(162., 15.), vec2(144., 30.));
        ui.scope_builder(UiBuilder::new().max_rect(pill_rect), |ui| {
            widgets::pill(ui, "Local workspace", p.green, p.green_tint, true);
        });
    }

    fn page_header(&self, ui: &mut Ui, title: &str, subtitle: &str) {
        widgets::title(ui, title);
        widgets::muted(ui, subtitle);
        ui.add_space(10.);
    }

    fn stats(&self, ui: &mut Ui, total: Option<u64>) {
        let p = palette(ui);
        let compact = ui.available_width() < 650.;
        ui.columns(3, |columns| {
            for (ui, (icon, label, value, fg, bg)) in columns.iter_mut().zip([
                (
                    Icon::Document,
                    "Documents",
                    Some(self.documents.len() as u64),
                    p.accent,
                    p.info_tint,
                ),
                (Icon::Reports, "Saved reviews", total, p.green, p.green_tint),
                (
                    Icon::Library,
                    "Legal sources",
                    Some(self.library.source_count),
                    p.amber,
                    p.amber_tint,
                ),
            ]) {
                widgets::card(ui)
                    .inner_margin(if compact { 12 } else { 18 })
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 5.;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = if compact { 6. } else { 10. };
                            if ui.available_width() >= 145. {
                                let (r, _) = ui.allocate_exact_size(vec2(34., 34.), Sense::hover());
                                ui.painter().rect_filled(r, 10, bg);
                                widgets::paint_icon(ui.painter(), r.shrink(7.), icon, fg);
                            } else {
                                widgets::icon(ui, icon, 18., fg);
                            }
                            ui.label(
                                RichText::new(label)
                                    .font(heading(if compact { 13. } else { 15. }))
                                    .color(p.body),
                            );
                        });
                        let text =
                            value.map_or_else(|| "Unavailable".to_owned(), |n| n.to_string());
                        ui.label(RichText::new(&text).font(display(if text.len() > 8 {
                            16.
                        } else {
                            30.
                        })));
                    });
            }
        });
    }

    fn recent_documents(
        &mut self,
        ui: &mut Ui,
        counts: Option<&std::collections::BTreeMap<i64, u64>>,
    ) {
        widgets::card(ui).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                widgets::section(ui, Icon::Document, "Recent documents");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.link("View all").clicked() {
                        self.navigate(Page::Documents);
                    }
                });
            });
            ui.separator();
            if self.documents.is_empty() {
                widgets::muted(
                    ui,
                    "Choose a PDF or Word document to start. The original stays in place.",
                );
            }
            for document in self.documents.iter().take(4).cloned().collect::<Vec<_>>() {
                if document_row(
                    ui,
                    &document,
                    false,
                    false,
                    counts.map(|c| c.get(&document.id).copied().unwrap_or(0)),
                )
                .clicked()
                {
                    self.select_document(document.id, ui.ctx());
                }
            }
        });
    }

    fn latest_review(&mut self, ui: &mut Ui) {
        widgets::card(ui).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                widgets::section(ui, Icon::Reports, "Latest review");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.link("Reports").clicked() {
                        self.navigate(Page::Reports);
                    }
                });
            });
            ui.separator();
            let Some(workspace) = &self.workspace else {
                return;
            };
            match workspace.latest_review() {
                Ok(Some(saved)) => {
                    let name = self
                        .documents
                        .iter()
                        .find(|d| d.id == saved.document_id)
                        .map_or("Document", |d| d.name.as_str());
                    ui.add(egui::Label::new(RichText::new(name).font(heading(17.))).truncate())
                        .on_hover_text(name);
                    widgets::muted(
                        ui,
                        &format!(
                            "Review #{}  ·  {}  ·  {} checks",
                            saved.id,
                            format_date(saved.created_at),
                            saved.review.findings.len()
                        ),
                    );
                    ui.add_space(3.);
                    crate::finding_cards::outcome_rows(ui, &saved.review);
                    ui.separator();
                    ui.label(
                        RichText::new(
                            "Saved numeric checks only. The current file has not been rechecked.",
                        )
                        .size(13.)
                        .color(palette(ui).muted),
                    );
                    if widgets::secondary(ui, "Open saved review").clicked() {
                        self.open_saved_review(saved, ui.ctx());
                    }
                }
                Ok(None) => {
                    widgets::muted(ui, "Your first saved review will appear here.");
                    ui.add_space(6.);
                    for (number, step) in [
                        ("01", "Open a document to see automatic flags."),
                        ("02", "Check the passages and legal basis."),
                        ("03", "Review the flags and save if needed."),
                    ] {
                        ui.horizontal_top(|ui| {
                            ui.label(
                                RichText::new(number)
                                    .font(heading(14.))
                                    .color(palette(ui).accent),
                            );
                            ui.add(egui::Label::new(step).wrap());
                        });
                    }
                }
                Err(err) => {
                    ui.colored_label(palette(ui).red, err.to_string());
                }
            }
        });
    }

    fn review(&mut self, ui: &mut Ui) {
        if let Some(document) = self
            .temporary
            .as_ref()
            .or_else(|| {
                self.selected
                    .and_then(|id| self.documents.iter().find(|d| d.id == id))
            })
            .cloned()
        {
            self.document_details(ui, &document);
            return;
        }
        ui.horizontal(|ui| {
            widgets::title(ui, "Review overview");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let label = if self.choosing {
                    "Opening…"
                } else {
                    "Choose document"
                };
                if widgets::review_button(ui, label, Icon::Upload, !self.choosing).clicked() {
                    self.choose_documents(ui.ctx());
                }
            });
        });
        if ui.ctx().input(|i| !i.raw.hovered_files.is_empty()) {
            ui.colored_label(palette(ui).accent, "Release to review without saving.");
        } else {
            widgets::muted(
                ui,
                "Drop a PDF or DOCX here for a one-time review. You choose what to save.",
            );
        }
        ui.add_space(8.);
        let counts = self.workspace.as_ref().and_then(|w| w.review_counts().ok());
        ui.spacing_mut().item_spacing.x = 16.;
        self.stats(ui, counts.as_ref().map(|c| c.values().sum()));
        ui.add_space(6.);
        if ui.available_width() >= 810. {
            let width = (ui.available_width() - ui.spacing().item_spacing.x) * 0.59;
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(vec2(width, 0.), Layout::top_down(Align::Min), |ui| {
                    self.recent_documents(ui, counts.as_ref());
                    widgets::card(ui).inner_margin(16).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        self.samples(ui);
                    });
                });
                ui.vertical(|ui| self.latest_review(ui));
            });
        } else {
            self.recent_documents(ui, counts.as_ref());
            self.latest_review(ui);
            ui.add_space(6.);
            self.samples(ui);
        }
    }

    fn samples(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            widgets::muted(ui, "Try a synthetic sample");
            for (label, name) in [
                ("PDF", "Synthetic employment.pdf"),
                ("Word", "Synthetic workplace policy.docx"),
                ("Scan", "Synthetic scan.pdf"),
            ] {
                if ui
                    .add_enabled(!self.choosing, egui::Button::new(label))
                    .clicked()
                {
                    self.try_sample(name, ui.ctx());
                }
            }
        });
    }

    fn document_details(&mut self, ui: &mut Ui, document: &Document) {
        self.check_view
            .historical_reading(self.reader_view.is_retained());
        if let Some(screen) = self.reader_view.screening.take()
            && let Some(catalog) = &self.catalog
        {
            if let Some(crate::check_view::ReviewAction::Passage { hash, evidence }) =
                self.check_view.accept_screen(screen, catalog)
            {
                self.reader_view.jump_to(&hash, &evidence);
            }
            self.review_pane = ReviewPane::Findings;
        }
        let ready = self
            .reader_view
            .current()
            .is_some_and(|s| s.report.status == complyph_extract::Status::Ready);
        let compact = ui.available_width() < 710.;
        let file_title = |ui: &mut Ui| {
            widgets::icon(ui, Icon::Document, 20., palette(ui).accent);
            ui.add(
                egui::Label::new(RichText::new(&document.name).font(display(if compact {
                    20.
                } else {
                    25.
                })))
                .truncate(),
            )
            .on_hover_text(&document.name);
        };
        if compact {
            ui.horizontal(file_title);
        }
        ui.horizontal(|ui| {
            if !compact {
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width() - 404., 42.),
                    Layout::left_to_right(Align::Center),
                    file_title,
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let menu = ui.menu_button("•••", |ui| {
                    if ui.button("Back to overview").clicked() {
                        self.end_session();
                        ui.close();
                    }
                    if ui.button("Choose another").clicked() {
                        self.choose_documents(ui.ctx());
                        ui.close();
                    }
                    if document.is_unregistered() {
                        return;
                    }
                    if ui.button("Version history / compare…").clicked()
                        && let Some(workspace) = &self.workspace
                    {
                        self.document_versions.open(workspace, document.id);
                        ui.close();
                    }
                    ui.separator();
                    if ui
                        .button(RichText::new("Remove entry").color(palette(ui).red))
                        .clicked()
                    {
                        self.pending_remove = Some(document.id);
                        ui.close();
                    }
                });
                menu.response
                    .accessible_name("Document actions")
                    .on_hover_text("Document actions");
                if self.reader_view.is_retained() {
                    if widgets::review_button(ui, "Review current file", Icon::Document, true)
                        .clicked()
                    {
                        self.select_document(document.id, ui.ctx());
                    }
                } else if widgets::review_button(
                    ui,
                    if self.check_view.has_saved_review() {
                        "Advanced checks"
                    } else {
                        "Save review…"
                    },
                    Icon::Check,
                    ready && self.catalog.is_some() && self.library_error.is_none(),
                )
                .clicked()
                {
                    if self.check_view.has_saved_review() {
                        self.check_view.edit_scope();
                    } else {
                        self.check_view.toggle_save();
                    }
                    self.review_pane = ReviewPane::Findings;
                }
                if widgets::review_button(ui, "AI preview", Icon::Spark, ready)
                    .on_hover_text(
                        "AI review · Future preview. Try local redaction without sending anything.",
                    )
                    .clicked()
                    && let (Some(workspace), Some(reading)) =
                        (&self.workspace, self.reader_view.current())
                {
                    self.ai_view
                        .open(workspace, self.catalog.as_ref(), document, reading);
                }
            });
        });
        if !self.active() {
            return;
        }
        if !self.reader_view.is_retained() {
            let mut close = false;
            let mut next = false;
            ui.horizontal_wrapped(|ui| {
                if self.reading_kept {
                    widgets::muted(ui,"Reading saved · See Documents for version history.");
                } else {
                    widgets::pill(ui,"One-time review",palette(ui).accent,palette(ui).info_tint,true);
                    widgets::muted(ui, "Saving keeps the file path and text on this PC.");
                    if ui.add_enabled(ready, egui::Button::new("Save reading"))
                        .on_hover_text("Keep this version for comparison without saving an HR assessment.")
                        .clicked() && let (Some(workspace),Some(reading))=(&self.workspace,self.reader_view.current()) {
                        match workspace.keep_reading(document,reading) {
                            Ok(saved) => self.mark_kept(saved.id),
                            Err(error) => self.notice=Some(Notice{text:error.to_string(),error:true}),
                        }
                    }
                }
                if !self.queued.is_empty() {
                    next = ui.button(format!("Next file ({})",self.queued.len())).on_hover_text("Leave this reading and open the next selected file. Unsaved changes are discarded.").clicked();
                }
                close = ui.button("End session").on_hover_text("Discard unsaved readings and decisions and clear the remaining selection. Saved history is preserved.").clicked();
            });
            if close || next {
                if next {
                    self.next_file(ui.ctx());
                } else {
                    self.end_session();
                }
                ui.ctx().request_repaint();
                return;
            }
        }
        if self.preferences.show_full_paths {
            let path = document.path.display().to_string();
            ui.add(
                egui::Label::new(RichText::new(&path).color(palette(ui).muted))
                    .truncate()
                    .selectable(true),
            )
            .on_hover_text(path);
        }
        self.check_view.summary(ui);
        ui.add_space(4.0);
        let pane_height = crate::layout::remaining_height(ui);
        let had_review = self.check_view.has_saved_review();
        let mut reread = false;
        let mut action = None;
        if crate::layout::review_split(ui) {
            ui.spacing_mut().item_spacing.x = 16.;
            ui.columns(2, |columns| {
                ScrollArea::vertical()
                    .id_salt(("document-pane", document.id))
                    .max_height(pane_height)
                    .auto_shrink([false, false])
                    .show(&mut columns[0], |ui| {
                        reread = self
                            .reader_view
                            .show(ui, crate::layout::remaining_height(ui));
                    });
                ScrollArea::vertical()
                    .id_salt(("findings-pane", document.id))
                    .max_height(pane_height)
                    .auto_shrink([false, false])
                    .show(&mut columns[1], |ui| {
                        if let (Some(workspace), Some(catalog)) = (&self.workspace, &self.catalog) {
                            action = self.check_view.show(
                                ui,
                                workspace,
                                catalog,
                                document,
                                self.reader_view.current(),
                                &mut self.review_tools,
                            );
                        } else {
                            widgets::muted(
                                ui,
                                "Resolve the local library/workspace error before reviewing.",
                            );
                        }
                    });
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.review_pane, ReviewPane::Document, "Document text");
                ui.selectable_value(&mut self.review_pane, ReviewPane::Findings, "Findings");
            });
            match self.review_pane {
                ReviewPane::Document => {
                    reread = self
                        .reader_view
                        .show(ui, crate::layout::remaining_height(ui));
                }
                ReviewPane::Findings => {
                    if let (Some(workspace), Some(catalog)) = (&self.workspace, &self.catalog) {
                        action = self.check_view.show(
                            ui,
                            workspace,
                            catalog,
                            document,
                            self.reader_view.current(),
                            &mut self.review_tools,
                        );
                    } else {
                        widgets::muted(
                            ui,
                            "Resolve the local library/workspace error before reviewing.",
                        );
                    }
                }
            }
        }
        if let Some(action) = action {
            self.review_action(action, ui.ctx());
        }
        if !had_review && let Some(id) = self.check_view.saved_document_id() {
            self.mark_kept(id);
        }
        let ocr = self.reader_view.take_ocr_request();
        if ocr || reread {
            self.reading_kept = false;
            self.review_pane = ReviewPane::Document;
            self.check_view.clear();
            self.ai_view = Default::default();
            if ocr {
                self.reader_view.start_ocr(document.clone(), ui.ctx());
            } else {
                self.reader_view.reread(document.clone(), ui.ctx());
            }
        }
    }

    fn review_action(&mut self, action: crate::check_view::ReviewAction, ctx: &egui::Context) {
        match action {
            crate::check_view::ReviewAction::SavedReading { review } => {
                self.open_saved_review(*review, ctx)
            }
            crate::check_view::ReviewAction::Passage { hash, evidence } => {
                self.review_pane = ReviewPane::Document;
                self.reader_view.jump_to(&hash, &evidence)
            }
            crate::check_view::ReviewAction::ScreenProvision(index) => {
                if let Some(catalog) = &self.catalog {
                    self.check_view
                        .open_basis(&mut self.provision_view, catalog, index);
                }
            }
            crate::check_view::ReviewAction::Provision { review, finding } => {
                if let Some(catalog) = &self.catalog {
                    self.provision_view.open(catalog, &review, finding);
                } else {
                    self.notice = Some(Notice {
                        text: "The local library is unavailable. No online request was made."
                            .into(),
                        error: true,
                    });
                }
            }
        }
    }

    fn documents_page(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            widgets::title(ui, "Your documents");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::review_button(ui, "Choose document", Icon::Upload, !self.choosing)
                    .clicked()
                {
                    self.choose_documents(ui.ctx());
                }
            });
        });
        widgets::muted(
            ui,
            "Search saved files or open a document for a one-time review.",
        );
        ui.add_space(8.);
        ui.horizontal_wrapped(|ui| {
            widgets::icon(ui, Icon::Search, 18.0, palette(ui).muted);
            let width = (ui.available_width() - 24.).clamp(130., 560.);
            let response = ui
                .add(
                    egui::TextEdit::singleline(&mut self.search)
                        .id(egui::Id::unique("documents-search"))
                        .hint_text("Search by filename...")
                        .desired_width(width)
                        .margin(vec2(10.0, 10.0)),
                )
                .accessible_name("Search documents by filename");
            if std::mem::take(&mut self.focus_search) {
                response.request_focus();
                response.scroll_to_me(Some(egui::Align::Center));
            }
        });
        let query = self.search.to_lowercase();
        let filtered = self
            .documents
            .iter()
            .filter(|d| d.name.to_lowercase().contains(&query))
            .cloned()
            .collect::<Vec<_>>();
        ui.label(
            RichText::new(format!(
                "{} document{}",
                filtered.len(),
                if filtered.len() == 1 { "" } else { "s" }
            ))
            .size(12.0)
            .color(palette(ui).muted),
        );
        ui.add_space(6.0);
        if self.documents.is_empty() {
            self.empty_state(
                ui,
                Icon::Document,
                "No documents yet",
                "Choose a document, then save a reading or review to see it here.",
            );
            self.samples(ui);
            return;
        }
        widgets::card(ui)
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                if filtered.is_empty() {
                    ui.add_space(20.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("No matching documents").font(heading(20.0)));
                        widgets::muted(ui, "Try another filename or clear your search.");
                        if widgets::secondary(ui, "Clear search").clicked() {
                            self.search.clear();
                        }
                    });
                    ui.add_space(20.0);
                }
                let counts = self.workspace.as_ref().and_then(|w| w.review_counts().ok());
                if !filtered.is_empty() {
                    row_heading(ui, "Document", "Added", "Reviews");
                }
                for document in filtered {
                    if document_row(
                        ui,
                        &document,
                        self.selected == Some(document.id),
                        self.preferences.show_full_paths,
                        counts
                            .as_ref()
                            .map(|c| c.get(&document.id).copied().unwrap_or(0)),
                    )
                    .clicked()
                    {
                        self.select_document(document.id, ui.ctx());
                        self.navigate(Page::Review);
                    }
                }
            });
    }

    fn library_page(&mut self, ui: &mut Ui) {
        self.page_header(
            ui,

            "Legal library",
            "Check the wording, source and date. This collection has gaps and may omit later changes.",
        );
        if let Some(error) = &self.library_error {
            widgets::card(ui).show(ui, |ui| {
                ui.colored_label(palette(ui).red, error);
            });
            return;
        }
        if let Some(catalog) = &self.catalog {
            self.library_view.show(ui, catalog, &self.library);
        }
    }

    fn reports_page(&mut self, ui: &mut Ui) {
        self.page_header(
            ui,
            "Saved reports",
            "Expand a review to inspect findings, compare versions or export a PDF.",
        );
        let mut open = None;
        let mut action = None;
        let mut history = None;
        if let Some(workspace) = &self.workspace {
            match workspace.reviews() {
                Ok(reviews) if reviews.is_empty() => self.empty_state(
                    ui,
                    Icon::Reports,
                    "Your first report will appear here.",
                    "Open a document, inspect automatic flags and choose Save review to keep your decisions.",
                ),
                Ok(reviews) => {
                    widgets::card(ui).inner_margin(10).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        row_heading(ui, "Document", "Saved", "Review");
                        for saved in reviews {
                            let name = self
                                .documents
                                .iter()
                                .find(|d| d.id == saved.document_id)
                                .map(|d| d.name.as_str())
                                .unwrap_or("Document");
                            let mut state = report_header(ui, name, &saved);
                            state.show_body_unindented(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    if ui.button("Open connected review").clicked() {
                                        open = Some(saved.clone());
                                    }
                                    if ui.button("Version history / compare…").clicked() {
                                        history = Some(saved.document_id);
                                    }
                                });
                                if let Some(event) = crate::check_view::show_review(
                                    ui,
                                    &saved,
                                    None,
                                    None,
                                    workspace,
                                    &mut self.review_tools,
                                    None,
                                ) {
                                    action = Some(event);
                                }
                            });
                        }
                    });
                }
                Err(error) => {
                    ui.colored_label(palette(ui).red, error.to_string());
                }
            }
        }
        if let Some(action) = action {
            self.review_action(action, ui.ctx());
        }
        if let Some(review) = open {
            self.open_saved_review(review, ui.ctx());
        }
        if let Some(id) = history
            && let Some(workspace) = &self.workspace
        {
            self.document_versions.open(workspace, id);
        }
    }

    fn empty_state(&self, ui: &mut Ui, icon: Icon, title: &str, text: &str) {
        widgets::card(ui).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.add_space(32.0);
            ui.vertical_centered(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(66.0, 66.0), Sense::hover());
                ui.painter()
                    .circle_filled(rect.center(), 33.0, palette(ui).canvas);
                widgets::paint_icon(ui.painter(), rect.shrink(16.0), icon, palette(ui).ink);
                ui.add_space(12.0);
                ui.label(RichText::new(title).font(heading(23.0)));
                ui.add_space(3.0);
                ui.label(RichText::new(text).size(14.0).color(palette(ui).muted));
            });
            ui.add_space(36.0);
        });
    }

    fn settings_page(&mut self, ui: &mut Ui) {
        if self.storage.is_some() {
            self.storage_page(ui);
            return;
        }
        self.page_header(
            ui,
            "Settings",
            "Appearance, document privacy and local storage.",
        );
        let mut changed = false;
        widgets::card(ui).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                widgets::section(ui, Icon::Settings, "Workspace preferences");
                if widgets::secondary(ui, "AI review · Future preview…").clicked() {
                    self.ai_view.open_connection();
                }
            });
            ui.add_space(12.0);
            changed |= ui
                .checkbox(&mut self.preferences.dark_mode, "Dark mode")
                .changed();
            widgets::muted(
                ui,
                "Use navy and slate surfaces. PDF exports keep their print colors.",
            );
            ui.separator();
            changed |= ui
                .checkbox(
                    &mut self.preferences.remember_page,
                    "Remember where I left off",
                )
                .changed();
            widgets::muted(ui, "Open the last section you used when ComplyPH starts.");
            ui.add_space(12.0);
            ui.separator();
            ui.add_space(12.0);
            changed |= ui
                .checkbox(
                    &mut self.preferences.show_full_paths,
                    "Show full document paths",
                )
                .changed();
            widgets::muted(
                ui,
                "Display the original file location in document details and lists.",
            );
        });
        if changed {
            self.save_preferences();
        }
        ui.add_space(18.0);
        widgets::card(ui).show(ui,|ui|{
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("Storage and privacy").font(heading(19.)));
            widgets::muted(ui,"See what is saved, remove history or set an automatic cleanup period. One-time reviews stay out of saved history.");
            ui.add_space(8.);
            if widgets::secondary(ui,"Manage storage").clicked(){ self.reload_storage(); }
        });
        ui.add_space(18.);
        self.ai_safety.show(ui);
        ui.add_space(18.0);
        widgets::card(ui).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("Keyboard navigation").font(heading(19.0)));
            widgets::muted(ui,"Tab / Shift+Tab moves between controls. Enter or Space activates a focused button. Escape dismisses the file picker or cancels document removal.");
            widgets::muted(ui,"F1 opens the offline user guide. Ctrl+1–5 opens Review, Documents, Legal library, Reports or Settings. Ctrl+O chooses a document. Ctrl+F focuses search in Documents, an open document or the legal library.");
        });
        ui.add_space(18.0);
        if let Some(workspace) = &self.workspace {
            self.folder_watch.show(ui, workspace);
        }
        ui.add_space(18.0);
        widgets::card(ui).show(ui,|ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| { widgets::section(ui,Icon::Lock,"Stored on this computer"); });
            ui.add_space(8.0);
            widgets::muted(ui,"The workspace stores document references, extracted text, preferences and saved findings locally. Original files stay in place. AI review is a future preview. Document sharing is disabled.");
            #[cfg(windows)]
            if let Some(paths)=&self.paths {
                widgets::muted(ui,"Windows protects saved reviews and private backups. You need this Windows profile on this PC to open them. Originals, exports and the legal library are separate.");
                if widgets::secondary(ui,"Create encrypted backup").clicked() {
                    self.notice=Some(match complyph_core::protection::backup(paths) {
                        Ok(folder)=>Notice{text:format!("Private backup verified. Keep the whole folder together. {}",folder.display()),error:false},
                        Err(error)=>Notice{text:error.to_string(),error:true},
                    });
                }
            }
            if widgets::secondary(ui,"Import an existing workspace…").clicked() {self.workspace_picker.pick_directory();}
            widgets::muted(ui,"Choose the backup or workspace folder containing private. Import requires an empty workspace. Original files stay in place.");
            if let Some(paths) = &self.paths {
                ui.add_space(10.0);
                widgets::eyebrow(ui,"WORKSPACE LOCATION");
                ui.add(egui::Label::new(RichText::new(paths.root.display().to_string()).size(12.0).color(palette(ui).muted)).wrap().selectable(true));
                if widgets::secondary(ui,"Copy location").clicked() {
                    ui.ctx().copy_text(paths.root.display().to_string());
                    self.notice=Some(Notice {text:"Workspace location copied.".into(),error:false});
                }
            }
        });
        ui.add_space(18.0);
        widgets::card(ui).show(ui,|ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("ComplyPH").font(heading(20.0)));
            widgets::muted(ui,"A private workspace for Philippine compliance document review.");
            ui.label(RichText::new(concat!("Version ", env!("CARGO_PKG_VERSION"), " · Offline review and optional AI")).size(12.5).color(palette(ui).muted));
            ui.add_space(8.0);
            ui.label(RichText::new("Twenty source-cited checks across seven domains are available. Each requires confirmed applicability and evidence. Approved source URLs can be checked daily while the app is open.").size(12.5).color(palette(ui).amber));
        });
    }

    fn show_notice(&mut self, ui: &mut Ui) {
        let Some(notice) = &self.notice else {
            return;
        };
        let mut close = false;
        Frame::new()
            .fill(if notice.error {
                palette(ui).red_tint
            } else {
                palette(ui).info_tint
            })
            .corner_radius(10)
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    let color = if notice.error {
                        palette(ui).red
                    } else {
                        palette(ui).accent
                    };
                    let message = RichText::new(&notice.text).size(13.).color(color);
                    // Reserve space before wrapping, including for long paths and errors.
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width() - 108., 0.),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.add(egui::Label::new(message).wrap());
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        close = ui.small_button("Dismiss").clicked();
                    });
                });
            });
        if close {
            self.notice = None;
        }
    }

    fn removal_dialog(&mut self, ctx: &egui::Context) {
        let Some(id) = self.pending_remove else {
            return;
        };
        let document = self.documents.iter().find(|d| d.id == id).cloned();
        let Some(document) = document else {
            self.pending_remove = None;
            self.remove_focus = None;
            return;
        };
        let mut remove = false;
        let mut cancel = false;
        let shown=egui::Modal::new(egui::Id::unique("remove-entry-confirmation")).show(ctx,|ui| {
                ui.set_width(420.0_f32.min(ctx.content_rect().width()-64.0));
                ui.label(RichText::new("Remove this workspace entry?").font(heading(21.0)));
                ui.label(RichText::new(&document.name).font(heading(17.0)));
                ui.label("Its workspace entry, retained readings, saved reviews and follow-up history will be removed. Other linked files keep their own history. The original file stays where it is.");
                ui.add_space(14.0);
                ui.horizontal_wrapped(|ui| {
                    remove=widgets::primary(ui,"Remove entry",true).clicked();
                    let keep=widgets::secondary(ui,"Keep document");
                    if self.remove_focus!=Some(id){keep.request_focus();self.remove_focus=Some(id);}
                    cancel=keep.clicked();
                });
            });
        cancel |= shown.should_close();
        if remove && let Some(workspace) = &self.workspace {
            match workspace
                .remove_document(id)
                .and_then(|()| workspace.documents())
            {
                Ok(documents) => {
                    self.document_versions.clear();
                    self.documents = documents;
                    if self.selected == Some(id) {
                        self.end_session();
                    }
                    self.notice = Some(Notice {
                        text: "Workspace entry and cached text removed. The original file is unchanged.".into(),
                        error: false,
                    });
                }
                Err(error) => {
                    self.notice = Some(Notice {
                        text: error.to_string(),
                        error: true,
                    })
                }
            }
        }
        if remove || cancel {
            self.pending_remove = None;
            self.remove_focus = None;
        }
    }
}

impl eframe::App for ComplyApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.messages(ctx);
        self.reader_view.poll();
        self.ai_view.tick(ctx, self.workspace.as_ref());
        if self
            .folder_watch
            .tick(ctx, self.workspace.as_ref(), self.paths.as_ref())
            && let Some(workspace) = &self.workspace
        {
            if let Ok(documents) = workspace.documents() {
                self.documents = documents;
            }
            self.notice=Some(Notice {text:"Folder intake added or updated local document entries. Open them from Documents for automatic flags. No review was saved.".into(),error:false});
        }
        self.review_tools.tick(ctx, self.workspace.as_ref());
        self.shortcuts(ctx);
        let files = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect::<Vec<_>>()
        });
        self.accept_files(files, ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.render(ui);
    }
}

impl ComplyApp {
    pub(crate) fn preferred_theme(&self) -> egui::Theme {
        if self.preferences.dark_mode {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        }
    }

    fn render(&mut self, ui: &mut Ui) {
        let theme = self.preferred_theme();
        if ui.ctx().theme() != theme {
            ui.ctx().set_theme(theme);
            ui.ctx().request_repaint();
        }
        let rect = ui.available_rect_before_wrap();
        ui.painter().rect_filled(rect, 0, palette(ui).canvas);
        let layout = crate::layout::DesktopLayout::new(rect);
        let sidebar_rect = layout.sidebar;
        let header_rect = layout.header;
        self.sidebar(ui, sidebar_rect);
        let content_rect = layout.content;
        self.topbar(ui, header_rect);
        ui.scope_builder(UiBuilder::new().max_rect(content_rect).layout(Layout::top_down(Align::Min)),|ui| {
            if layout.split_review && self.page==Page::Review && self.active() && self.startup_error.is_none() {
                self.show_notice(ui);self.review(ui);return;
            }
            let library_key = (self.page == Page::Library).then(|| self.library_view.scroll_key());
            ScrollArea::vertical().id_salt(("main",self.page.key(),library_key,self.storage.is_some())).auto_shrink([false,false]).show(ui,|ui| {
                if let Some(error) = &self.startup_error {
                    widgets::title(ui,"Your workspace needs attention.");
                    ui.add_space(15.0);
                    widgets::card(ui).show(ui,|ui| {
                        ui.colored_label(palette(ui).red,error);
                        ui.label("Your existing files have been preserved. Close all other review-app windows before migration.");
                        if ui.button("Choose existing workspace folder…").clicked(){self.workspace_picker.pick_directory();}
                    });
                    return;
                }
                self.show_notice(ui);
                match self.page {
                    Page::Review=>self.review(ui),
                    Page::Documents=>self.documents_page(ui),
                    Page::Library=>self.library_page(ui),
                    Page::Reports=>self.reports_page(ui),
                    Page::Settings=>self.settings_page(ui),
                }
                ui.add_space(18.0);
            });
        });
        if let (Some(workspace), Some(paths)) = (&self.workspace, &self.paths) {
            self.ai_view.show(
                ui.ctx(),
                workspace,
                paths,
                self.catalog.as_ref(),
                &mut self.provision_view,
            );
        }
        self.provision_view.show(ui.ctx());
        self.guide.show(ui.ctx());
        if let (Some(workspace), Some(paths)) = (&self.workspace, &self.paths) {
            let (changed, action) = self.document_versions.show(ui.ctx(), workspace, paths);
            if changed && let Ok(documents) = workspace.documents() {
                self.documents = documents;
            }
            if let Some(action) = action {
                match action {
                    crate::document_versions::VersionAction::Reading(reading) => {
                        self.end_session();
                        self.selected = Some(reading.document_id);
                        self.review_pane = ReviewPane::Document;
                        self.reader_view.open_retained(reading.saved);
                        self.check_view.clear();
                        self.navigate(Page::Review);
                    }
                    crate::document_versions::VersionAction::Review(review) => {
                        self.open_saved_review(*review, ui.ctx())
                    }
                    crate::document_versions::VersionAction::CurrentFile {
                        document_id,
                        context,
                    } => {
                        self.select_document(document_id, ui.ctx());
                        if let Some(context) = context {
                            self.check_view.start_with_scope(context);
                        } else {
                            self.check_view.edit_scope();
                        }
                        self.notice=Some(Notice{text:"Reviewing the current original file. Reconfirm text accuracy, applicability and any OCR before saving a fresh review. Earlier notes and statuses remain with their original review.".into(),error:false});
                        self.navigate(Page::Review);
                    }
                }
            }
        }
        self.removal_dialog(ui.ctx());
        self.workspace_picker.update(ui.ctx());
        if let Some(source) = self.workspace_picker.take_picked() {
            self.import_source = Some(source);
        }
        if let Some(source) = self.import_source.clone() {
            crate::layout::window(ui.ctx(),egui::Window::new("Import existing workspace").collapsible(false).resizable(false)).show(ui.ctx(),|ui| {
                ui.label(format!("Copy from: {}",source.display()));
                let target=self.paths.as_ref().map(|p|p.root.clone()).map(Ok).unwrap_or_else(complyph_core::default_workspace_target);
                if let Ok(target)=&target {ui.label(format!("Activate at: {}",target.display()));}
                ui.label("Copy databases only. Original documents and the old workspace remain in place as a backup. A destination with documents or reports cannot be replaced or merged.");
                ui.horizontal(|ui| {
                    if ui.button("Copy and activate workspace").clicked() {
                        self.reader_view.clear();
                        self.workspace=None;
                        self.catalog=None;
                        let result=target.and_then(|target|complyph_core::migration::import_into_empty(&source,&target));
                        match result {
                            Ok(paths)=>*self=Self::new(Ok(paths)),
                            Err(error)=>{
                                let text=error.to_string();
                                if let Some(paths)=self.paths.clone(){*self=Self::new(Ok(paths));self.notice=Some(Notice{text,error:true});}
                                else{self.startup_error=Some(text);}
                            }
                        }
                        self.import_source=None;
                    }
                    if ui.button("Cancel").clicked(){self.import_source=None;}
                });
            });
        }
        self.file_dialog.update(ui.ctx());
        if let (Some(catalog), Some(paths)) = (&self.catalog, &self.paths)
            && self
                .library_view
                .update_dialog(ui.ctx(), catalog, &paths.library_dir)
        {
            match catalog.summary() {
                Ok(summary) => self.library = summary,
                Err(error) => self.library_error = Some(error.to_string()),
            }
        }
        if let Some(files) = self.file_dialog.take_picked_multiple() {
            self.accept_files(files, ui.ctx());
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if self.pending_remove.is_some()
            || self.import_source.is_some()
            || self.file_dialog.state() == &egui_file_dialog::DialogState::Open
            || self.workspace_picker.state() == &egui_file_dialog::DialogState::Open
            || ctx.memory(|m| m.top_modal_layer().is_some())
        {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F1)) {
            self.open_guide();
            return;
        }
        let shortcut = |key| {
            ctx.input_mut(|i| {
                i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, key))
            })
        };
        for (page, key) in Page::ALL.into_iter().zip([
            egui::Key::Num1,
            egui::Key::Num2,
            egui::Key::Num3,
            egui::Key::Num4,
            egui::Key::Num5,
        ]) {
            if shortcut(key) {
                self.navigate(page);
                ctx.memory_mut(|m| {
                    m.request_focus(egui::Id::unique(("workspace-page", page.label())))
                });
                return;
            }
        }
        if shortcut(egui::Key::O) {
            self.choose_documents(ctx);
        }
        if shortcut(egui::Key::F) {
            match self.page {
                Page::Documents => self.focus_search = true,
                Page::Library => self.library_view.focus_find(),
                Page::Review if self.active() => {
                    self.review_pane = ReviewPane::Document;
                    self.reader_view.focus_find();
                }
                _ => {}
            }
        }
    }
}

fn inspect_files(files: Vec<PathBuf>) -> Message {
    let mut queue = VecDeque::new();
    let mut paths = std::collections::HashSet::new();
    let mut errors = Vec::new();
    for file in files {
        match Document::for_review(&file) {
            Ok(document) => {
                if paths.insert(document.path.clone()) {
                    queue.push_back(document);
                }
            }
            Err(error) => errors.push(error.to_string()),
        }
    }
    Message {
        files: queue,
        errors,
    }
}

fn report_header(
    ui: &mut Ui,
    name: &str,
    saved: &complyph_core::SavedReview,
) -> egui::collapsing_header::CollapsingState {
    let id = ui.make_persistent_id(("report", saved.id));
    let mut state =
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
    let hash = &saved.review.document_sha256;
    let row = HistoryRow {
        name,
        subtitle: format!("File {}", hash.get(..12).unwrap_or(hash)),
        date: format_date(saved.created_at),
        status: format!("Review #{}", saved.id),
        icon: Icon::Reports,
        positive: false,
        selected: state.is_open(),
        path: None,
    };
    if row.show(ui, id.with("toggle")).clicked() {
        state.toggle(ui);
    }
    state
}

fn document_row(
    ui: &mut Ui,
    document: &Document,
    selected: bool,
    show_path: bool,
    reviews: Option<u64>,
) -> egui::Response {
    HistoryRow {
        name: &document.name,
        subtitle: format!(
            "{}   ·   {}",
            document.kind.label(),
            format_size(document.bytes)
        ),
        date: format_date(document.added_at),
        status: match reviews {
            Some(0) => "No saved reviews".to_owned(),
            Some(1) => "1 saved review".to_owned(),
            Some(count) => format!("{count} saved reviews"),
            None => "Status unavailable".to_owned(),
        },
        positive: reviews.is_some_and(|n| n > 0),
        icon: Icon::Document,
        selected,
        path: show_path.then(|| document.path.display().to_string()),
    }
    .show(ui, egui::Id::unique(("document-row", document.id)))
}

const TABLE_WIDTH: f32 = 650.;
const DATE_FROM_RIGHT: f32 = 222.;
const STATUS_FROM_RIGHT: f32 = 45.;

fn row_heading(ui: &mut Ui, name: &str, date: &str, status: &str) {
    if ui.available_width() < TABLE_WIDTH {
        return;
    }
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::hover());
    ui.painter().rect_filled(r, 7, palette(ui).canvas);
    for (text, align, x) in [
        (name, Align2::LEFT_CENTER, r.left() + 60.),
        (date, Align2::RIGHT_CENTER, r.right() - DATE_FROM_RIGHT),
        (status, Align2::RIGHT_CENTER, r.right() - STATUS_FROM_RIGHT),
    ] {
        ui.painter().text(
            pos2(x, r.center().y),
            align,
            text,
            heading(13.),
            palette(ui).muted,
        );
    }
}

struct HistoryRow<'a> {
    name: &'a str,
    subtitle: String,
    date: String,
    status: String,
    icon: Icon,
    positive: bool,
    selected: bool,
    path: Option<String>,
}

impl HistoryRow<'_> {
    fn show(self, ui: &mut Ui, id: egui::Id) -> egui::Response {
        let width = ui.available_width();
        let table = width >= TABLE_WIDTH;
        let stacked = width < 454.;
        let lines = if stacked { 92. } else { 64. };
        let height = lines + if self.path.is_some() { 22. } else { 0. };
        let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        let response = ui.interact(rect, id, Sense::click());
        let p = palette(ui);
        if self.selected || response.hovered() {
            ui.painter()
                .rect_filled(rect, 9, if self.selected { p.info_tint } else { p.canvas });
        }
        widgets::focus_ring(ui, &response, p.ink);
        let y = rect.top() + 32.;
        let right = rect.right();
        let icon = Rect::from_center_size(pos2(rect.left() + 27., y), vec2(36., 36.));
        ui.painter().rect_filled(icon, 9, p.info_tint);
        widgets::paint_icon(ui.painter(), icon.shrink(8.), self.icon, p.accent);
        let start = rect.left() + 60.;
        let end = right
            - if stacked {
                40.
            } else if table {
                DATE_FROM_RIGHT + 112.
            } else {
                190.
            };
        let label = |ui: &mut Ui, text: RichText, top: f32, x: f32| {
            let mut cell = ui.new_child(
                UiBuilder::new().max_rect(Rect::from_min_max(pos2(start, top), pos2(x, top + 22.))),
            );
            cell.add(egui::Label::new(text).truncate().selectable(false));
        };
        label(
            ui,
            RichText::new(self.name).font(heading(15.)),
            y - 23.,
            end,
        );
        let sub = if table {
            ui.painter().text(
                pos2(right - DATE_FROM_RIGHT, y),
                Align2::RIGHT_CENTER,
                &self.date,
                FontId::proportional(14.),
                p.muted,
            );
            self.subtitle.clone()
        } else {
            format!("{}   ·   {}", self.subtitle, self.date)
        };
        label(ui, RichText::new(sub).size(13.).color(p.muted), y + 2., end);
        if let Some(path) = self.path {
            label(
                ui,
                RichText::new(path).size(12.).color(p.muted),
                rect.top() + lines - 2.,
                right - 20.,
            );
        }
        let (fg, bg) = if self.positive {
            (p.green, p.green_tint)
        } else if matches!(self.icon, Icon::Reports) {
            (p.accent, p.info_tint)
        } else {
            (p.muted, p.canvas)
        };
        let galley = ui
            .painter()
            .layout_no_wrap(self.status.clone(), heading(13.), fg);
        let size = galley.size() + vec2(20., 8.);
        let origin = if stacked {
            pos2(start, y + 26.)
        } else {
            pos2(right - STATUS_FROM_RIGHT - size.x, y - size.y / 2.)
        };
        ui.painter()
            .rect_filled(Rect::from_min_size(origin, size), 14, bg);
        ui.painter().galley(origin + vec2(10., 4.), galley, fg);
        let arrow = Rect::from_center_size(pos2(right - 20., y), vec2(18., 18.));
        widgets::paint_icon(
            ui.painter(),
            arrow,
            if self.selected && matches!(self.icon, Icon::Reports) {
                Icon::Collapse
            } else {
                Icon::Arrow
            },
            p.accent,
        );
        ui.painter().line_segment(
            [rect.left_bottom(), rect.right_bottom()],
            Stroke::new(1., p.border),
        );
        let name = if matches!(self.icon, Icon::Reports) {
            format!(
                "{} · {} · {} · {}",
                self.name, self.date, self.status, self.subtitle
            )
        } else {
            self.name.to_owned()
        };
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), self.selected, &name)
        });
        response
            .on_hover_text(name)
            .on_hover_cursor(egui::CursorIcon::PointingHand)
    }
}

fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

pub(crate) fn format_date(timestamp: i64) -> String {
    format_date_in_zone(timestamp, TimeZone::system())
}

fn format_date_in_zone(timestamp: i64, zone: TimeZone) -> String {
    Timestamp::from_second(timestamp)
        .ok()
        .map(|d| d.to_zoned_datetime(zone).strftime("%b %-d, %Y").to_string())
        .unwrap_or_else(|| "Unknown date".to_owned())
}

#[cfg(test)]
mod date_tests {
    use super::*;

    #[test]
    fn local_dates_preserve_day_year_boundaries_and_unknown_values() {
        // 2024-01-01 00:30 UTC falls on the prior local day at UTC-8.
        let timestamp = 1704069000;
        assert_eq!(format_date_in_zone(timestamp, TimeZone::UTC), "Jan 1, 2024");
        assert_eq!(
            format_date_in_zone(timestamp, TimeZone::fixed(jiff::tz::offset(8))),
            "Jan 1, 2024"
        );
        assert_eq!(
            format_date_in_zone(timestamp, TimeZone::fixed(jiff::tz::offset(-8))),
            "Dec 31, 2023"
        );
        assert_eq!(format_date_in_zone(-1, TimeZone::UTC), "Dec 31, 1969");
        assert_eq!(format_date_in_zone(i64::MAX, TimeZone::UTC), "Unknown date");
    }
}
