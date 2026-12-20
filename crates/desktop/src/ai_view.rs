//! Optional document action. Preparing/editing/history are entirely local.
use crate::{ai_transport, theme::*, widgets};
use complyph_ai::{
    credentials::{State, Store},
    protocol::{LIVE_REVIEW_ENABLED, PREVIEW_NOTICE},
    review::{CapturedReview, Draft, Reference},
};
use complyph_core::{
    Document, SavedExtraction, Workspace, WorkspacePaths, ai_review::SavedAiReview,
};
use complyph_library::LibraryCatalog;
use eframe::egui::{self, RichText};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver},
};

enum Event {
    SignIn(ai_transport::SignInProgress),
    Done(Result<String, String>),
}
struct Job {
    cancel: Arc<AtomicBool>,
    receiver: Receiver<Event>,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}
#[derive(Default)]
pub struct AiView {
    open: bool,
    connection_only: bool,
    document: Option<(i64, String, String, String)>,
    units: Vec<(String, String, bool)>,
    draft: Option<Draft>,
    candidates: Vec<(Reference, bool)>,
    manual: String,
    approved: Option<String>,
    model: String,
    state: Option<State>,
    store: Option<Store>,
    job: Option<Job>,
    retry: Option<ai_transport::RegistrationRetry>,
    notice: Option<String>,
    history: Vec<SavedAiReview>,
    selected_history: Option<i64>,
}
impl AiView {
    fn approval_matches(&mut self, key: &str) -> bool {
        if self.approved.as_deref() != Some(key) {
            self.approved = None;
            return false;
        }
        true
    }
    pub fn open_connection(&mut self) {
        self.open_connection_with_store(Store::default_location().ok());
    }

    pub(crate) fn open_connection_with_store(&mut self, store: Option<Store>) {
        if self.open && self.connection_only {
            return;
        }
        self.open = true;
        self.connection_only = true;
        self.approved = None;
        if self.job.is_none() {
            self.notice = None;
            self.store = store;
            self.load_connection();
        }
    }

    pub fn open(
        &mut self,
        workspace: &Workspace,
        catalog: Option<&LibraryCatalog>,
        document: &Document,
        reading: &SavedExtraction,
    ) {
        self.open_with_store(
            workspace,
            catalog,
            document,
            reading,
            LIVE_REVIEW_ENABLED
                .then(Store::default_location)
                .and_then(Result::ok),
        );
    }
    pub(crate) fn open_with_store(
        &mut self,
        workspace: &Workspace,
        catalog: Option<&LibraryCatalog>,
        document: &Document,
        reading: &SavedExtraction,
        store: Option<Store>,
    ) {
        self.retry = None;
        self.connection_only = false;
        self.open = true;
        let reading_hash = match complyph_core::document_history::reading_sha256(&reading.report) {
            Ok(hash) => hash,
            Err(e) => {
                self.notice = Some(e.to_string());
                return;
            }
        };
        if self
            .document
            .as_ref()
            .is_some_and(|(id, _, hash, retained)| {
                *id == document.id && hash == &reading.sha256 && retained == &reading_hash
            })
        {
            self.reload(workspace);
            return;
        }
        self.document = Some((
            document.id,
            document.name.clone(),
            reading.sha256.clone(),
            reading_hash,
        ));
        self.units = reading
            .report
            .units
            .iter()
            .map(|u| (u.location.label(), u.text.clone(), false))
            .collect();
        self.candidates = workspace
            .reviews()
            .ok()
            .and_then(|r| {
                r.into_iter().find(|r| {
                    r.document_id == document.id && r.review.document_sha256 == reading.sha256
                })
            })
            .and_then(|r| {
                catalog.map(|c| crate::provision_view::ProvisionView::ai_references(c, &r))
            })
            .unwrap_or_default()
            .into_iter()
            .map(|r| (r, false))
            .collect();
        self.draft = Some(Draft::new(String::new(), vec![]));
        self.manual.clear();
        self.approved = None;
        self.selected_history = None;
        self.reload(workspace);
        self.store = store;
        if LIVE_REVIEW_ENABLED {
            self.load_connection();
        } else {
            self.notice = None;
            self.state = None;
            self.model.clear();
        }
    }
    pub(crate) fn quality_prepare(&mut self) -> Result<(), String> {
        let history_count = self.history.len();
        let mut draft = Draft::new(
            "Employee name: Synthetic Example\nContact: fictional@example.invalid\nDaily hours: 9"
                .into(),
            self.candidates
                .first()
                .map(|(r, _)| vec![r.clone()])
                .unwrap_or_default(),
        );
        draft.redact("Synthetic Example")?;
        if draft.document_text.contains("Synthetic Example")
            || draft.document_text.contains("fictional@example.invalid")
        {
            return Err("Local redaction did not remove synthetic identifiers.".into());
        }
        self.model = "synthetic-model".into();
        let before = draft.request(&self.model)?.fingerprint()?;
        draft.document_text.push_str("\nEdited relevant passage.");
        if before == draft.request(&self.model)?.fingerprint()? {
            return Err("An edited preview retained its approval fingerprint.".into());
        }
        self.draft = Some(draft);
        self.approved = None;
        if self.job.is_some() || self.history.len() != history_count {
            return Err("Preparing AI preview unexpectedly submitted a request.".into());
        }
        Ok(())
    }
    pub(crate) fn quality_account(&mut self) -> Result<(), String> {
        use complyph_ai::{
            auth::{Credentials, Identity},
            credentials::Model,
        };
        let mut state = State {
            version: 1,
            host_id: complyph_ai::host_id()?,
            accounts: vec![],
            active: None,
        };
        let id = state.install(Credentials {
            identity: Identity {
                issuer: "https://auth.openai.com".into(),
                subject: "synthetic-quality-subject".into(),
                email: format!("synthetic-{}@example.invalid", "long-label-".repeat(16)),
                client_id: "synthetic-quality-client".into(),
            },
            access_token: "synthetic-not-a-real-access-token".into(),
            refresh_token: None,
            id_token: "synthetic-not-a-real-identity-token".into(),
            scopes: vec!["resource.invoke".into(), "chatgpt.tokens.use.direct".into()],
            expires_at: complyph_ai::now() + 3600,
            nonce: "synthetic-quality-nonce".into(),
        })?;
        state
            .accounts
            .iter_mut()
            .find(|a| a.id == id)
            .ok_or("Synthetic account unavailable.")?
            .models = vec![Model {
            slug: "synthetic-model".into(),
            display_name: format!("Synthetic display model {}", "long-label ".repeat(14)),
        }];
        self.state = Some(state);
        self.model = "synthetic-model".into();
        self.approved = None;
        Ok(())
    }
    pub(crate) fn quality_history(
        &mut self,
        workspace: &Workspace,
        matched: bool,
    ) -> Result<(), String> {
        let (id, _, document_sha256, reading_sha256) = self
            .document
            .as_ref()
            .ok_or("Synthetic document unavailable.")?;
        let draft = self
            .draft
            .as_ref()
            .ok_or("Synthetic preview unavailable.")?;
        let source = draft
            .references
            .first()
            .ok_or("Synthetic legal excerpt unavailable.")?;
        let quote = if matched {
            source.excerpt.chars().take(90).collect::<String>()
        } else {
            "Invented fictional quotation: never treat this as a legal rule.".into()
        };
        let captured = CapturedReview {
            profile: complyph_ai::PROFILE.into(),
            document_sha256: document_sha256.clone(),
            reading_sha256: reading_sha256.clone(),
            request: draft.request("synthetic-model")?,
            references: draft.references.clone(),
            account_label: "Synthetic diagnostic identity; not signed in".into(),
        };
        let result=serde_json::json!({"summary":"SIMULATED PROVIDER RESPONSE. No account was contacted and no legal accuracy is established.","issues":[{"description":"Fictional suggestion for interface testing only.","document_quote":"Daily hours: 9","source_id":source.id,"source_quote":quote,"questions":"This is a simulated result. Review applicability and evidence manually."}]}).to_string();
        let (_, evidence) = complyph_ai::review::inspect_answer(&result, &captured)?;
        if evidence[0].source_quote_matched != matched {
            return Err("Synthetic citation expectation failed.".into());
        }
        let saved = workspace
            .begin_ai_review(*id, captured)
            .map_err(|e| e.to_string())?;
        workspace
            .finish_ai_review(
                saved.id,
                &saved.request_sha256,
                Some(complyph_ai::stream::Completed {
                    response_id: "resp_synthetic_diagnostic".into(),
                    model: "synthetic-model".into(),
                    text: result,
                }),
                "Simulated response; no model was invoked.",
                false,
            )
            .map_err(|e| e.to_string())?;
        self.selected_history = Some(saved.id);
        self.reload(workspace);
        Ok(())
    }
    fn load_connection(&mut self) {
        match self
            .store
            .as_ref()
            .ok_or("Account-local connection storage is unavailable.".to_owned())
            .and_then(ai_transport::load)
        {
            Ok(s) => {
                if !s
                    .active()
                    .is_some_and(|a| a.models.iter().any(|m| m.slug == self.model))
                {
                    self.model = s
                        .active()
                        .and_then(|a| a.models.first())
                        .map(|m| m.slug.clone())
                        .unwrap_or_default();
                }
                self.state = Some(s);
            }
            Err(e) => self.notice = Some(e),
        }
    }
    fn reload(&mut self, workspace: &Workspace) {
        if let Some((id, _, _, _)) = &self.document {
            match workspace.ai_reviews(*id) {
                Ok(h) => self.history = h,
                Err(e) => self.notice = Some(e.to_string()),
            }
        }
    }
    fn launch(
        &mut self,
        ctx: &egui::Context,
        action: impl FnOnce(
            Arc<AtomicBool>,
            mpsc::Sender<Event>,
            egui::Context,
        ) -> Result<String, String>
        + Send
        + 'static,
    ) {
        if self.job.is_some() {
            return;
        }
        self.approved = None;
        self.retry = None;
        let (sender, receiver) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = action(flag, sender.clone(), ctx.clone());
            let _ = sender.send(Event::Done(result));
            ctx.request_repaint();
        });
        self.job = Some(Job { cancel, receiver });
        self.notice = Some("Working… No automatic retry will be made.".into());
    }
    pub fn tick(&mut self, ctx: &egui::Context, workspace: Option<&Workspace>) {
        let events: Vec<_> = self
            .job
            .as_ref()
            .map(|j| j.receiver.try_iter().collect())
            .unwrap_or_default();
        for event in events {
            match event {
                Event::SignIn(ai_transport::SignInProgress::Waiting) => {
                    self.notice = Some("Waiting for your browser. Finish signing in within five minutes and keep ComplyPH open. If no tab appears, cancel and try again.".into());
                }
                Event::SignIn(ai_transport::SignInProgress::Exchanging) => {
                    self.notice =
                        Some("Browser sign-in received. Checking your ChatGPT connection…".into());
                }
                Event::SignIn(ai_transport::SignInProgress::Retry(registration)) => {
                    if self.open
                        && self
                            .job
                            .as_ref()
                            .is_some_and(|j| !j.cancel.load(Ordering::Relaxed))
                    {
                        self.retry = Some(registration);
                    }
                }
                Event::Done(result) => {
                    self.job = None;
                    self.notice = Some(result.unwrap_or_else(|e| e));
                    self.load_connection();
                    if !self.connection_only
                        && let Some(w) = workspace
                    {
                        self.reload(w);
                    }
                }
            }
        }
        if self.job.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
        }
    }
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        workspace: &Workspace,
        paths: &WorkspacePaths,
        catalog: Option<&LibraryCatalog>,
        provision: &mut crate::provision_view::ProvisionView,
    ) {
        if !self.open {
            return;
        }
        let mut open = self.open;
        if self.connection_only {
            crate::layout::window(ctx, egui::Window::new("AI review · Future preview")
                .id(egui::Id::unique("ai-connection"))
                .open(&mut open)
                .default_size([610.0, 305.0])
                .collapsible(false))
                .show(ctx, |ui| {
                    ui.label(RichText::new("AI review is in development").font(heading(22.0)));
                    widgets::muted(ui, PREVIEW_NOTICE);
                    widgets::muted(ui, "Open a document and choose AI preview to try local redaction or read saved AI history.");
                    ui.add_space(10.0);
                    if let Some(note) = &self.notice {
                        ui.label(note);
                    }
                    if let Some(job) = &self.job {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            if ui.button("Cancel current action").clicked() {
                                job.cancel.store(true, Ordering::Relaxed);
                            }
                        });
                    }
                    self.connection(ui);
                });
            if !open {
                self.retry = None;
            }
            self.open = open;
            return;
        }
        crate::layout::window(ctx,egui::Window::new("AI review · Future preview").id(egui::Id::unique("ai-review")).open(&mut open).default_size([940.0,750.0]).collapsible(false)).show(ctx,|ui|{
            ui.label(RichText::new("Local preview").font(heading(22.0)));
            widgets::muted(ui, PREVIEW_NOTICE);
            widgets::muted(ui, "Try redacting selected text locally. Check for missed identifiers. No new AI result will be generated.");
            if let Some((_,name,_,_))=&self.document{ui.label(format!("Document: {name}"));}
            if let Some(note)=&self.notice{ui.label(note);}
            if let Some(job)=&self.job{ui.spinner();if ui.button("Cancel current action").clicked(){job.cancel.store(true,Ordering::Relaxed);}widgets::muted(ui,"Cancellation stops this app's connection. It cannot recall content already received by OpenAI.");}
            if LIVE_REVIEW_ENABLED { self.connection(ui); }
            ui.separator();
            ui.collapsing("1. Select passages and legal excerpts locally",|ui|{
                widgets::muted(ui,"Select only relevant passages. Legal excerpts come from the saved offline review's exact source versions. Run an offline check first to populate them. Nothing is selected automatically.");
                ui.horizontal_wrapped(|ui|{if ui.button("Select all passages").clicked(){for (_,_,selected) in &mut self.units{*selected=true;}}
                if ui.button("Clear selection").clicked(){for (_,_,selected) in &mut self.units{*selected=false;}}});
                egui::ScrollArea::vertical().id_salt("ai-units").max_height(160.0).show(ui,|ui|{for (label,text,selected) in &mut self.units{ui.checkbox(selected,format!("{label} · {}",text.chars().take(110).collect::<String>()));}});
                for (reference,selected) in &mut self.candidates{ui.checkbox(selected,format!("{} · {} · {}",reference.id,reference.title,reference.locator));}
                if ui.add_enabled(self.job.is_none(),egui::Button::new("Prepare selected text and redact locally")).clicked(){let mut draft=Draft::new(self.units.iter().filter(|u|u.2).map(|u|format!("{}\n{}",u.0,u.1)).collect::<Vec<_>>().join("\n\n"),self.candidates.iter().filter(|r|r.1).map(|r|r.0.clone()).collect());match draft.redact(&self.manual){Ok(n)=>{self.draft=Some(draft);self.approved=None;self.notice=Some(format!("Prepared locally; {n} pattern replacements. Check the text below for missed identifiers."));},Err(e)=>self.notice=Some(e)}}
            });
            if let Some(draft)=&mut self.draft{
                ui.label(RichText::new("2. Inspect the local preview").strong());
                crate::layout::multiline(ui,"Document passages (editable)",&mut draft.document_text,8,complyph_ai::MAX_TEXT);
                crate::layout::multiline(ui,"Additional names or identifiers to remove (one literal per line)",&mut self.manual,2,8000);
                if ui.button("Apply local redaction again").clicked(){self.notice=Some(match draft.redact(&self.manual){Ok(n)=>format!("{n} replacements applied locally. Inspect the preview again."),Err(e)=>e});}
                ui.collapsing("Example instructions (editable)",|ui|{crate::layout::multiline(ui,"Instructions",&mut draft.instructions,6,complyph_ai::MAX_TEXT);});
                for reference in &mut draft.references{ui.collapsing(format!("{} · {} · {}",reference.id,reference.title,reference.locator),|ui|{ui.label(&reference.url);crate::layout::multiline(ui,"Reference excerpt (editable)",&mut reference.excerpt,5,complyph_ai::MAX_TEXT);widgets::muted(ui,"Edited reference text is not treated as a verified legal quotation. Original source text stays local for citation matching.");});}
            }
            if LIVE_REVIEW_ENABLED {
            let request=self.draft.as_ref().ok_or("No preview is prepared.".into()).and_then(|d|d.request(&self.model));
            match &request{Ok(request)=>{
                let fingerprint=request.fingerprint().unwrap_or_default();let account_id=self.state.as_ref().and_then(|s|s.active.as_deref()).unwrap_or_default();let approval=complyph_ai::hash(format!("{account_id}:{fingerprint}").as_bytes());
                egui::CollapsingHeader::new("Exact outgoing JSON body").default_open(true).show(ui,|ui|{let text=serde_json::to_string_pretty(request).unwrap_or_default();egui::ScrollArea::vertical().id_salt("ai-wire").max_height(200.0).show(ui,|ui|{ui.add(egui::Label::new(RichText::new(text).monospace()).wrap().selectable(true));});});
                widgets::muted(ui,"The account token is sent as an authorization header. Filenames, paths, original files and private reviewer notes are excluded from this body. Any sensitive text remaining in these editable fields will be sent.");
                let mut confirmed=self.approval_matches(&approval);if ui.checkbox(&mut confirmed,"I reviewed the preview, references, selected account and model. Send this text to OpenAI.").changed(){self.approved=confirmed.then_some(approval.clone());}
                let ready=confirmed && self.job.is_none() && self.state.as_ref().and_then(|s|s.active()).is_some_and(|a|a.credentials.as_ref().is_some_and(|c|c.plan_enabled()) && a.models.iter().any(|m|m.slug==self.model));
                if widgets::primary(ui,"Send to OpenAI",ready).clicked(){self.send(ctx,workspace,paths,request.clone());}
            },Err(e)=>{self.approved=None;widgets::muted(ui,e);}}
            }
            ui.separator();ui.label(RichText::new("AI review history · stored locally").strong());
            widgets::muted(ui,"AI suggestions require human review. Matched text establishes quotation identity, not correct legal interpretation. They do not change offline rule findings or issue statuses.");
            for saved in &self.history{let status=saved.terminal.as_ref().map(|t|t.status.as_str()).unwrap_or("interrupted or in progress");if ui.selectable_label(self.selected_history==Some(saved.id),format!("AI review #{} · {status} · {}",saved.id,saved.captured.request.model)).clicked(){self.selected_history=Some(saved.id);}}
            if let Some(saved)=self.history.iter().find(|s|Some(s.id)==self.selected_history){
                ui.label(format!("{} · request SHA-256 {}",saved.captured.account_label,saved.request_sha256));
                ui.collapsing("Approved request and retained source versions",|ui|{ui.add(egui::Label::new(serde_json::to_string_pretty(&saved.captured.request).unwrap_or_default()).wrap().selectable(true));for r in &saved.captured.references{ui.label(format!("{} · {} · source SHA-256 {}",r.id,r.locator,r.raw_sha256));}});
                if let Some(terminal)=&saved.terminal{ui.label(&terminal.message);if let Some(result)=&terminal.result{
                    match complyph_ai::review::inspect_answer(&result.text,&saved.captured){Ok((answer,matches))=>{ui.label(&answer.summary);for (issue,evidence) in answer.issues.iter().zip(matches){widgets::card(ui).show(ui,|ui|{ui.label(RichText::new(&issue.description).strong());ui.label(format!("Document passage: {}",issue.document_quote));ui.label(format!("Legal excerpt: {}",issue.source_quote));ui.label(format!("Passage matched: {} · source quote matched: {}",evidence.document_passage_matched,evidence.source_quote_matched));ui.label(&issue.questions);if evidence.source_quote_matched && let (Some(index),Some(catalog))=(evidence.reference_index,catalog) && ui.button("Open exact offline legal excerpt").clicked(){provision.open_ai(catalog,&saved.captured.references[index],&issue.source_quote);}});}},Err(e)=>{ui.colored_label(palette(ui).red,e);}}
                    ui.collapsing("Raw AI response (unverified)",|ui|{ui.add(egui::Label::new(&result.text).wrap().selectable(true));});
                }}else{widgets::muted(ui,"No completed response was recorded. No automatic retry will occur.");}
            }
        });
        if !open {
            self.retry = None;
        }
        self.open = open;
    }
    fn sign_in(
        &mut self,
        ctx: &egui::Context,
        store: Store,
        id: Option<String>,
        consent: bool,
        retry: Option<ai_transport::RegistrationRetry>,
    ) {
        if !LIVE_REVIEW_ENABLED {
            return;
        }
        self.launch(ctx, move |cancel, sender, ctx| {
            ai_transport::connect_attempt(
                &store,
                id.as_deref(),
                consent,
                &cancel,
                ai_transport::open_sign_in,
                retry,
                |progress| {
                    let _ = sender.send(Event::SignIn(progress));
                    ctx.request_repaint();
                },
            )
        });
        self.notice = Some("Opening your default browser…".into());
    }
    fn connection(&mut self, ui: &mut egui::Ui) {
        if !LIVE_REVIEW_ENABLED {
            if let (Some(store), Some(state)) = (&self.store, &self.state) {
                for account in state.accounts.iter().filter(|a| a.credentials.is_some()) {
                    ui.label(account.label());
                    widgets::muted(
                        ui,
                        "Signing out removes local credentials and asks OpenAI to revoke the saved connection. No document is sent.",
                    );
                    if ui
                        .add_enabled(self.job.is_none(), egui::Button::new("Sign out"))
                        .clicked()
                    {
                        let id = account.id.clone();
                        let store = store.clone();
                        self.launch(ui.ctx(), move |cancel, _, _| {
                            ai_transport::sign_out(&store, &id, &cancel)
                        });
                        return;
                    }
                }
            }
            return;
        }
        let busy = self.job.is_some();
        let ctx = ui.ctx().clone();
        ui.horizontal_wrapped(|ui| {
            if let Some(state) = &mut self.state {
                let mut active = state.active.clone();
                egui::ComboBox::from_id_salt("ai-account")
                    .selected_text(
                        state
                            .active()
                            .map(|a| a.label())
                            .unwrap_or("Choose ChatGPT connection".into()),
                    )
                    .show_ui(ui, |ui| {
                        for account in &state.accounts {
                            ui.selectable_value(
                                &mut active,
                                Some(account.id.clone()),
                                account.label(),
                            );
                        }
                    });
                if active != state.active
                    && !busy
                    && let Some(store) = &self.store
                {
                    match store.lock() {
                        Ok(mut lease) => {
                            lease.state.active = active.clone();
                            if let Err(e) = lease.save() {
                                self.notice = Some(e);
                            } else {
                                state.active = active;
                                self.model.clear();
                                self.approved = None;
                            }
                        }
                        Err(e) => self.notice = Some(e),
                    }
                }
                if let Some(account) = state.active() {
                    ui.label(
                        if account
                            .credentials
                            .as_ref()
                            .is_some_and(|c| c.plan_enabled())
                        {
                            "Using ChatGPT plan"
                        } else {
                            "Plan usage unavailable"
                        },
                    );
                    egui::ComboBox::from_id_salt("ai-model")
                        .selected_text(
                            account
                                .models
                                .iter()
                                .find(|m| m.slug == self.model)
                                .map(|m| m.display_name.as_str())
                                .unwrap_or("Choose a model"),
                        )
                        .show_ui(ui, |ui| {
                            for model in &account.models {
                                ui.selectable_value(
                                    &mut self.model,
                                    model.slug.clone(),
                                    &model.display_name,
                                );
                            }
                        });
                }
            }
            ui.hyperlink_to("Manage plan usage", "https://chatgpt.com/settings/usage");
        });
        let Some(store) = self.store.clone() else {
            return;
        };
        let active = self.state.as_ref().and_then(|s| s.active.clone());
        if self.retry.is_some()
            && ui
                .add_enabled(!busy, egui::Button::new("Retry sign-in"))
                .clicked()
        {
            let retry = self.retry.take();
            self.sign_in(&ctx, store.clone(), None, false, retry);
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!busy, egui::Button::new("Continue with ChatGPT"))
                .clicked()
            {
                self.sign_in(&ctx, store.clone(), active.clone(), false, None);
            }
            if active.is_some()
                && ui
                    .add_enabled(!busy, egui::Button::new("Enable plan usage"))
                    .clicked()
            {
                self.sign_in(&ctx, store.clone(), active.clone(), true, None);
            }
            if ui
                .add_enabled(!busy, egui::Button::new("Add another connection"))
                .clicked()
            {
                self.sign_in(&ctx, store.clone(), None, false, None);
            }
            if let Some(id) = active.clone()
                && ui
                    .add_enabled(!busy, egui::Button::new("Refresh models"))
                    .clicked()
            {
                let store = store.clone();
                self.launch(&ctx, move |cancel, _, _| {
                    ai_transport::catalog(&store, &id, &cancel)
                });
            }
            if let Some(id) = active
                && ui
                    .add_enabled(!busy, egui::Button::new("Sign out"))
                    .clicked()
            {
                let store = store.clone();
                self.launch(&ctx, move |cancel, _, _| {
                    ai_transport::sign_out(&store, &id, &cancel)
                });
            }
        });
        if let Some(account) = self.state.as_ref().and_then(|s| s.active())
            && account
                .credentials
                .as_ref()
                .is_some_and(|c| c.plan_enabled())
            && !account.welcome_seen
        {
            ui.label("You're using your ChatGPT plan. This app shares your plan's allowance with other apps. Availability depends on your account and OpenAI's current preview support.");
            if ui.button("Got it").clicked()
                && let Ok(mut lease) = store.lock()
            {
                if let Some(a) = lease.state.accounts.iter_mut().find(|a| a.id == account.id) {
                    a.welcome_seen = true;
                }
                match lease.save() {
                    Ok(()) => self.load_connection(),
                    Err(e) => self.notice = Some(e),
                }
            }
        }
    }
    fn send(
        &mut self,
        ctx: &egui::Context,
        workspace: &Workspace,
        paths: &WorkspacePaths,
        request: complyph_ai::review::WireRequest,
    ) {
        if !LIVE_REVIEW_ENABLED {
            return;
        }
        let Some((document_id, _, document_sha256, reading_sha256)) = &self.document else {
            return;
        };
        let Some(account) = self.state.as_ref().and_then(|s| s.active()) else {
            return;
        };
        let Some(store) = self.store.clone() else {
            return;
        };
        let captured = CapturedReview {
            profile: complyph_ai::PROFILE.into(),
            document_sha256: document_sha256.clone(),
            reading_sha256: reading_sha256.clone(),
            request,
            references: self
                .draft
                .as_ref()
                .map(|d| d.references.clone())
                .unwrap_or_default(),
            account_label: account.label(),
        };
        let saved = match workspace.begin_ai_review(*document_id, captured) {
            Ok(s) => s,
            Err(e) => {
                self.notice = Some(e.to_string());
                return;
            }
        };
        let id = account.id.clone();
        let paths = paths.clone();
        self.selected_history = Some(saved.id);
        self.approved = None;
        self.reload(workspace);
        self.launch(ctx, move |cancel, _, _| {
            let workspace = Workspace::open(&paths).map_err(|e| e.to_string())?;
            let response = ai_transport::send(
                &store,
                &id,
                saved.captured.request.clone(),
                saved.request_sha256.clone(),
                &cancel,
            );
            let cancelled = cancel.load(Ordering::Relaxed);
            let (result, message) = match response {
                Ok(r) if !cancelled => (
                    Some(r),
                    "AI suggestion received. Human review is required.".to_owned(),
                ),
                Ok(_) => (
                    None,
                    "Cancelled. Content already received by OpenAI cannot be recalled.".into(),
                ),
                Err(e) => (None, e),
            };
            workspace
                .finish_ai_review(saved.id, &saved.request_sha256, result, &message, cancelled)
                .map_err(|e| e.to_string())?;
            Ok(message)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_connection_needs_no_reading_and_starts_no_request() {
        let temp = tempfile::tempdir().unwrap();
        let mut view = AiView {
            approved: Some("old".into()),
            ..Default::default()
        };
        view.open_connection_with_store(Some(Store::under(temp.path().join("fixture"))));
        assert!(view.open && view.connection_only && view.state.is_some());
        assert!(view.document.is_none() && view.draft.is_none() && view.history.is_empty());
        assert!(view.job.is_none() && view.approved.is_none() && view.retry.is_none());
        view.sign_in(
            &egui::Context::default(),
            view.store.clone().unwrap(),
            None,
            false,
            None,
        );
        assert!(view.job.is_none());
    }

    #[test]
    fn editing_and_restoring_a_preview_does_not_restore_old_approval() {
        let mut view = AiView::default();
        let mut draft = Draft::new("Fictional original passage.".into(), vec![]);
        let original = draft
            .request("synthetic-model")
            .unwrap()
            .fingerprint()
            .unwrap();
        view.approved = Some(original.clone());
        assert!(view.approval_matches(&original));
        draft.document_text = "Fictional edited passage.".into();
        let edited = draft
            .request("synthetic-model")
            .unwrap()
            .fingerprint()
            .unwrap();
        assert!(!view.approval_matches(&edited));
        draft.document_text = "Fictional original passage.".into();
        let restored = draft
            .request("synthetic-model")
            .unwrap()
            .fingerprint()
            .unwrap();
        assert_eq!(restored, original);
        assert!(!view.approval_matches(&restored) && view.approved.is_none());
    }
    #[test]
    fn changed_reading_of_identical_file_bytes_refreshes_ai_draft_without_sending() {
        let temp = tempfile::tempdir().unwrap();
        let paths = WorkspacePaths::under(temp.path().join("workspace"));
        let workspace = Workspace::open(&paths).unwrap();
        let original = temp.path().join("Fictional.docx");
        let bytes = include_bytes!("../../../examples/Synthetic labour issues.docx");
        std::fs::write(&original, bytes).unwrap();
        let document = workspace.register_document(&original).unwrap();
        let snapshot = complyph_core::document_snapshot(&original).unwrap();
        let report = complyph_extract::extract(complyph_extract::Format::Docx, bytes);
        let first = workspace
            .save_extraction(&document, &snapshot, report.clone())
            .unwrap();
        let store = Store::under(temp.path().join("synthetic-connections"));
        let mut view = AiView::default();
        view.open_with_store(&workspace, None, &document, &first, Some(store.clone()));
        view.draft.as_mut().unwrap().document_text = "Unsent draft for the first reading".into();
        view.open_with_store(&workspace, None, &document, &first, Some(store.clone()));
        assert_eq!(
            view.draft.as_ref().unwrap().document_text,
            "Unsent draft for the first reading"
        );
        let mut changed = report;
        changed.units[0].text = "A corrected synthetic extraction of the same file bytes".into();
        let second = workspace
            .save_extraction(&document, &snapshot, changed)
            .unwrap();
        assert_eq!(first.sha256, second.sha256);
        view.open_with_store(&workspace, None, &document, &second, Some(store));
        assert_eq!(
            view.units[0].1,
            "A corrected synthetic extraction of the same file bytes"
        );
        assert!(
            view.draft.as_ref().unwrap().document_text.is_empty()
                && view.approved.is_none()
                && view.job.is_none()
        );
        assert_eq!(
            view.document.as_ref().unwrap().3,
            complyph_core::document_history::reading_sha256(&second.report).unwrap()
        );
        view.quality_prepare().unwrap();
        view.quality_account().unwrap();
        let request = view.draft.as_ref().unwrap().request(&view.model).unwrap();
        view.send(&egui::Context::default(), &workspace, &paths, request);
        assert!(view.job.is_none());
        assert!(workspace.ai_reviews(document.id).unwrap().is_empty());
        assert_eq!(std::fs::read(&original).unwrap(), bytes);
        assert!(!paths.library_dir.exists());
    }
}
