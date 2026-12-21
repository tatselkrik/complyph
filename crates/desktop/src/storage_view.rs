//! Settings → Storage and privacy. Only read the inventory when requested.
use super::*;
use complyph_core::storage::{Retention, SavedEntry, Storage};
use std::collections::BTreeSet;

const PAGE_SIZE: usize = 10;

fn quantity(n: u64, unit: &str) -> String {
    let suffix = if n == 1 { "" } else { "s" };
    format!("{n} {unit}{suffix}")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Schedule,
    Selected,
    All,
}

pub(super) struct StorageView {
    shown: Storage,
    choice: Retention,
    selected: BTreeSet<i64>,
    page: usize,
    pending: Option<Action>,
    focus_cancel: bool,
}

fn period(rule: Retention) -> String {
    rule.days()
        .map_or_else(|| "Keep until removed".into(), |n| format!("{n} days"))
}

impl StorageView {
    fn new(shown: Storage) -> Self {
        Self {
            choice: shown.retention,
            shown,
            selected: BTreeSet::new(),
            page: 0,
            pending: None,
            focus_cancel: false,
        }
    }

    fn affected(&self, action: Action, entry: &SavedEntry, at: i64) -> bool {
        match action {
            Action::All => true,
            Action::Selected => self.selected.contains(&entry.id),
            Action::Schedule => self.choice.expired(entry.last_saved, at),
        }
    }

    fn confirm(&mut self, ctx: &egui::Context, at: i64) -> Option<Action> {
        let action = self.pending?;
        let schedule = action == Action::Schedule;
        let affected: Vec<_> = self
            .shown
            .entries
            .iter()
            .filter(|e| self.affected(action, e, at))
            .collect();
        let reviews: u64 = affected
            .iter()
            .map(|e| u64::from(e.reviews) + u64::from(e.ai_reviews))
            .sum();
        let notes: u64 = affected.iter().map(|e| u64::from(e.notes)).sum();
        let mut confirmed = false;
        let mut cancel = false;
        let response=egui::Modal::new(egui::Id::unique("confirm-storage")).show(ctx,|ui|{
            ui.set_width(430.0_f32.min(ctx.content_rect().width()-64.));
            let title=match action {
                Action::Schedule=>"Enable automatic cleanup?",
                Action::Selected=>"Remove selected history?",
                Action::All=>"Clear all saved history?",
            };
            ui.label(RichText::new(title).font(heading(21.)));
            ui.add_space(8.);
            if schedule{
                ui.label(format!("At each startup, ComplyPH will remove history for documents with no saved activity for {}. This also applies to future saves. Nothing is removed now.",period(self.choice)));
                widgets::eyebrow(ui,"ELIGIBLE TODAY");
            }else{
                ui.label("This removes saved readings, versions, reviews and follow-up notes from this workspace. You cannot undo it here.");
            }
            ui.label(RichText::new(format!("{}  ·  {}  ·  {}",quantity(affected.len() as u64,"document"),quantity(reviews,"review"),quantity(notes,"note"))).strong());
            ScrollArea::vertical().max_height((ctx.content_rect().height()*0.22).min(160.)).show(ui,|ui|{
                for e in &affected{ ui.label(format!("#{}  {}",e.id,e.name)); }
            });
            ui.add_space(8.);
            widgets::muted(ui,"Original files, exported reports, the legal library and existing backups stay intact. Watched folders keep their intake log to avoid adding unchanged files again.");
            ui.add_space(10.);
            ui.horizontal_wrapped(|ui|{
                let keep=widgets::secondary(ui,"Cancel");
                if self.focus_cancel {keep.request_focus();self.focus_cancel=false;}
                cancel=keep.clicked();
                let text=if schedule{"Enable cleanup"}else{"Remove history"};
                let p=palette(ui);
                confirmed=ui.add(egui::Button::new(RichText::new(text).strong().color(p.red)).fill(p.red_tint).min_size(vec2(0.,34.))).clicked();
            });
        });
        if cancel || response.should_close() {
            self.pending = None;
            return None;
        }
        if confirmed {
            self.pending = None;
            return Some(action);
        }
        None
    }

    fn show(&mut self, ui: &mut Ui, show_paths: bool, documents: &[Document]) -> Option<Action> {
        let at = complyph_core::now();
        let rows = &self.shown.entries;
        let reviews: u64 = rows
            .iter()
            .map(|e| u64::from(e.reviews) + u64::from(e.ai_reviews))
            .sum();
        widgets::card(ui).show(ui,|ui|{
            ui.set_min_width(ui.available_width());
            ui.columns(3,|cols|{
                let values=[("DATABASE",format_size(self.shown.database_bytes)),("DOCUMENTS",rows.len().to_string()),("REVIEWS",reviews.to_string())];
                for (column,(label,value)) in cols.iter_mut().zip(values){
                    widgets::eyebrow(column,label);
                    column.label(RichText::new(value).font(heading(22.)));
                }
            });
            ui.add_space(8.);
            widgets::muted(ui,&format!("{} available for reuse inside the private database. Removing records may leave the file size unchanged. Backups and original files are separate.",format_size(self.shown.reusable_bytes)));
        });
        ui.add_space(14.);
        let mut disable = false;
        let mut request = None;
        widgets::card(ui).show(ui,|ui|{
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui|{
                ui.label(RichText::new("Automatic cleanup").font(heading(19.)));
                let p=palette(ui);
                let status=if self.shown.retention==Retention::Keep{"Off".to_owned()}else{format!("On · {}",period(self.shown.retention))};
                widgets::pill(ui,&status,p.green,p.green_tint,false);
            });
            widgets::muted(ui,"At startup, remove saved history after the chosen period of inactivity. Viewing a report does not extend the period.");
            ui.add_space(6.);
            ui.horizontal_wrapped(|ui|{
                for option in [Retention::Keep,Retention::Week,Retention::Month,Retention::Quarter]{
                    ui.selectable_value(&mut self.choice,option,period(option));
                }
            });
            if self.choice!=Retention::Keep {
                let count=rows.iter().filter(|e|self.choice.expired(e.last_saved,at)).count();
                widgets::muted(ui,&format!("{count} eligible today. A new saved reading, review or note extends retention."));
            }
            if self.choice!=self.shown.retention{
                if self.choice==Retention::Keep{
                    disable=widgets::secondary(ui,"Turn off cleanup").clicked();
                }else if widgets::secondary(ui,"Review schedule…").clicked(){
                    request=Some(Action::Schedule);
                }
            }
        });
        ui.add_space(14.);
        widgets::card(ui).show(ui,|ui|{
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("Saved documents").font(heading(19.)));
            widgets::muted(ui,"Oldest activity first. Sizes estimate stored content, including cached text and history. They exclude file and index overhead.");
            if rows.is_empty(){ui.add_space(10.);ui.label("No saved documents.");return}
            ui.add_space(8.);
            ui.horizontal_wrapped(|ui|{
                if widgets::primary(ui,"Remove selected…",!self.selected.is_empty()).clicked(){request=Some(Action::Selected);}
                if widgets::secondary(ui,"Clear all history…").clicked(){request=Some(Action::All);}
                widgets::muted(ui,&format!("{} selected",self.selected.len()));
            });
            for entry in rows.iter().skip(self.page*PAGE_SIZE).take(PAGE_SIZE){
                ui.add_space(6.);
                ui.separator();
                let mut checked=self.selected.contains(&entry.id);
                ui.horizontal(|ui|{
                    ui.set_max_width(ui.available_width());
                    let label=format!("#{}  {}",entry.id,entry.name);
                    ui.scope(|ui|{
                        ui.set_max_width((ui.available_width()-92.).max(95.));
                        ui.style_mut().wrap_mode=Some(egui::TextWrapMode::Wrap);
                        if ui.checkbox(&mut checked,&label).changed(){
                            if checked {self.selected.insert(entry.id);}else{self.selected.remove(&entry.id);}
                        }
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center),|ui|{ui.label(RichText::new(format_size(entry.bytes)).strong());});
                });
                if show_paths && let Some(doc)=documents.iter().find(|doc|doc.id==entry.id){
                    widgets::muted(ui,&doc.path.display().to_string());
                }
                ui.horizontal_wrapped(|ui|{
                    let date=if entry.last_saved>0{format_date(entry.last_saved)}else{"Date unknown".into()};
                    widgets::muted(ui,&format!("{date}  ·  {}  ·  {}  ·  {}",quantity(entry.readings.into(),"reading"),quantity(u64::from(entry.reviews)+u64::from(entry.ai_reviews),"review"),quantity(entry.notes.into(),"note")));
                    if self.choice.expired(entry.last_saved,at){
                        let p=palette(ui); widgets::pill(ui,"Eligible",p.amber,p.amber_tint,false);
                    }
                });
            }
            if rows.len()>PAGE_SIZE{
                ui.horizontal_wrapped(|ui|{
                    if ui.add_enabled(self.page>0,egui::Button::new("Previous")).clicked(){self.page-=1;}
                    let pages=rows.len().div_ceil(PAGE_SIZE);
                    ui.label(format!("{} of {pages}",self.page+1));
                    if ui.add_enabled(self.page+1<pages,egui::Button::new("Next")).clicked(){self.page+=1;}
                });
            }
        });
        if disable {
            return Some(Action::Schedule);
        }
        if let Some(action) = request {
            self.pending = Some(action);
            self.focus_cancel = true;
        }
        self.confirm(ui.ctx(), at)
    }
}

impl ComplyApp {
    pub fn start(paths: Result<WorkspacePaths, WorkspaceError>) -> Self {
        let mut app = Self::new(paths);
        if app.startup_error.is_none()
            && let Some(w) = &app.workspace
        {
            match w.apply_retention() {
                Ok(0) => {}
                Ok(count) => match w.documents() {
                    Ok(docs) => {
                        app.documents = docs;
                        app.notice = Some(Notice {
                            text: format!(
                                "Automatic cleanup removed {}. Originals and backups are unchanged.",
                                quantity(count as u64, "saved document")
                            ),
                            error: false,
                        });
                    }
                    Err(e) => {
                        app.documents.clear();
                        app.startup_error = Some(e.to_string());
                    }
                },
                Err(e) => {
                    app.notice = Some(Notice {
                        text: format!("Cleanup skipped. {e}"),
                        error: true,
                    })
                }
            }
        }
        app
    }

    pub(super) fn reload_storage(&mut self) {
        self.storage = None;
        if let Some(w) = &self.workspace {
            match w.storage() {
                Ok(shown) => self.storage = Some(StorageView::new(shown)),
                Err(e) => {
                    self.notice = Some(Notice {
                        text: e.to_string(),
                        error: true,
                    })
                }
            }
        }
    }

    pub(super) fn storage_page(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if widgets::secondary(ui, "Back to settings").clicked() {
                self.storage = None;
            }
            if widgets::secondary(ui, "Refresh storage").clicked() {
                self.reload_storage();
            }
        });
        self.page_header(
            ui,
            "SETTINGS",
            "Storage and privacy",
            "Manage saved history on this computer.",
        );
        let Some(view) = self.storage.as_mut() else {
            return;
        };
        let Some(action) = view.show(ui, self.preferences.show_full_paths, &self.documents) else {
            return;
        };
        let Some(w) = &self.workspace else { return };
        let result = if action == Action::Schedule {
            w.set_retention(&view.shown, view.choice).map(|()| {
                if view.choice == Retention::Keep {
                    "Automatic cleanup is off. Keep saved work until you remove it.".to_string()
                } else {
                    format!(
                        "Cleanup will run at startup after {} without saved activity.",
                        period(view.choice)
                    )
                }
            })
        } else {
            let ids: BTreeSet<_> = view
                .shown
                .entries
                .iter()
                .filter(|e| view.affected(action, e, 0))
                .map(|e| e.id)
                .collect();
            w.remove_saved(&view.shown, &ids).map(|count| {
                self.documents.retain(|d| !ids.contains(&d.id));
                self.document_versions.clear();
                self.review_tools = Default::default();
                if self.selected.is_some_and(|id| ids.contains(&id)) {
                    self.end_session();
                }
                format!(
                    "Removed {}. Original files and backups are unchanged.",
                    quantity(count as u64, "saved document")
                )
            })
        };
        self.notice = Some(match result {
            Ok(text) => Notice { text, error: false },
            Err(e) => Notice {
                text: e.to_string(),
                error: true,
            },
        });
        self.reload_storage();
    }
}
