//! Offline acceptance of the shipped UI, through egui's real input/accessibility output.
//! This diagnostic requires a new fixture directory and never opens the default workspace.
use super::*;
use crate::theme;
use egui::accesskit::{Node, NodeId, Role};
use serde::Serialize;
use std::time::{Duration, Instant};
use std::{collections::HashMap, ffi::OsString, fs, path::Path};

pub const PROFILE: &str = "initial-desktop-quality-v1";

#[cfg(test)]
#[path = "desktop_crash.rs"]
mod crash;

#[derive(Serialize)]
struct CaseResult {
    name: &'static str,
    passed: bool,
}
fn passed(name: &'static str) -> CaseResult {
    CaseResult { name, passed: true }
}
fn require(ok: bool, message: &str) -> Result<(), String> {
    if ok { Ok(()) } else { Err(message.into()) }
}

#[derive(Serialize)]
struct LayoutResult {
    physical_width: u32,
    physical_height: u32,
    scale: f32,
    logical_width: f32,
    logical_height: f32,
    scenarios: usize,
    passed: bool,
}

struct Harness {
    ctx: egui::Context,
    screen: Rect,
    scale: f32,
    time: f64,
    clipboard: Option<String>,
}
impl Harness {
    fn new(width: u32, height: u32, scale: f32) -> Self {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        ctx.enable_accesskit();
        ctx.set_zoom_factor(1.0);
        Self {
            ctx,
            screen: Rect::from_min_size(
                egui::Pos2::ZERO,
                vec2(width as f32 / scale, height as f32 / scale),
            ),
            scale,
            time: 0.0,
            clipboard: None,
        }
    }
    fn frame(&mut self, app: &mut ComplyApp, events: Vec<egui::Event>) -> egui::FullOutput {
        self.time += 0.1;
        let mut input = egui::RawInput {
            screen_rect: Some(self.screen),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let modifiers = input
            .events
            .iter()
            .filter_map(|e| match e {
                egui::Event::Key { modifiers, .. } => Some(*modifiers),
                _ => None,
            })
            .next_back()
            .unwrap_or_default();
        input
            .events
            .insert(0, egui::Event::ModifiersChanged(modifiers));
        input
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(self.scale);
        let mut output = self.ctx.run_ui(input, |ui| {
            app.messages(ui.ctx());
            app.reader_view.poll();
            app.shortcuts(ui.ctx());
            app.render(ui);
        });
        // The acceptance assertions inspect actual widget bounds, not raster textures.
        output.textures_delta.clear();
        for command in &output.platform_output.commands {
            if let egui::OutputCommand::CopyText(text) = command {
                self.clipboard = Some(text.clone());
            }
        }
        output
    }
    fn settle(&mut self, app: &mut ComplyApp) -> egui::FullOutput {
        self.frame(app, vec![]);
        self.frame(app, vec![]);
        self.frame(app, vec![])
    }
    fn inspect(
        &self,
        output: &egui::FullOutput,
        scenario: &str,
        navigation: bool,
    ) -> Result<(), String> {
        inspect(
            output,
            self.screen,
            self.scale,
            scenario,
            navigation,
            &self.ctx,
        )
    }
    fn key(
        &mut self,
        app: &mut ComplyApp,
        key: egui::Key,
        modifiers: egui::Modifiers,
    ) -> egui::FullOutput {
        let event = |pressed| egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        self.frame(app, vec![event(true)]);
        self.frame(app, vec![event(false)]);
        self.settle(app)
    }
    fn click(&mut self, app: &mut ComplyApp, name: &str) -> Result<egui::FullOutput, String> {
        for step in 0..32 {
            let output = self.settle(app);
            let tree = nodes(&output)?;
            let target = tree.iter().find(|(_, n)| {
                label(n, &tree) == name
                    && !n.is_disabled()
                    && n.supports_action(egui::accesskit::Action::Click)
            });
            if let Some((target, rect)) = target
                .and_then(|(id, node)| {
                    widget_response(&self.ctx, *id)
                        .map(|r| r.interact_rect)
                        .or_else(|| bounds(node))
                        .map(|r| (*id, r.intersect(self.screen)))
                })
                .filter(|(_, b)| b.is_positive())
            {
                self.frame(
                    app,
                    vec![
                        egui::Event::PointerMoved(rect.center()),
                        egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
                            action: egui::accesskit::Action::Click,
                            target_tree: egui::accesskit::TreeId::ROOT,
                            target_node: target,
                            data: None,
                        }),
                    ],
                );
                return Ok(self.settle(app));
            }
            // Move toward the actual control without jumping over a short row
            // between two viewport positions on a compact display.
            let delta = target
                .and_then(|(_, n)| bounds(n))
                .map(|b| {
                    let visible_top = 74.0;
                    let visible_bottom = self.screen.bottom() - 16.0;
                    if b.bottom() > visible_bottom {
                        -(b.bottom() - visible_bottom + 40.0)
                    } else {
                        visible_top - b.top() + 40.0
                    }
                })
                .unwrap_or(if step < 16 { 400.0 } else { -400.0 });
            self.frame(
                app,
                vec![
                    egui::Event::PointerMoved(self.screen.right_bottom() - vec2(35.0, 70.0)),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: vec2(0.0, delta.clamp(-400.0, 400.0)),
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Unknown,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }
        let output = self.settle(app);
        let tree = nodes(&output)?;
        let windows = tree
            .values()
            .filter(|n| n.role() == Role::Window)
            .map(|n| (label(n, &tree), bounds(n)))
            .collect::<Vec<_>>();
        let controls = tree
            .iter()
            .filter(|(_, n)| n.role() == Role::Button)
            .map(|(id, n)| {
                (
                    label(n, &tree),
                    bounds(n),
                    widget_response(&self.ctx, *id).map(|r| r.interact_rect),
                )
            })
            .collect::<Vec<_>>();
        Err(format!(
            "The control {name:?} could not be reached by scrolling. Page: {}; error: {:?}; windows: {windows:?}; size {:?}; controls: {controls:?}.",
            app.page.label(),
            app.library_error,
            self.screen.size()
        ))
    }
}
fn focused_label(output: &egui::FullOutput) -> Result<String, String> {
    let tree = nodes(output)?;
    let id = output
        .platform_output
        .accesskit_update
        .as_ref()
        .unwrap()
        .focus;
    Ok(tree.get(&id).map(|n| label(n, &tree)).unwrap_or_default())
}
fn keyboard_checks(
    app: &mut ComplyApp,
    doc: &Document,
    saved: &complyph_core::SavedExtraction,
    review: &complyph_core::SavedReview,
) -> Result<Vec<CaseResult>, String> {
    let mut results = vec![];
    let mut h = Harness::new(1280, 960, 2.0);
    app.selected = None;
    app.page = Page::Review;
    h.settle(app);
    let command = egui::Modifiers {
        ctrl: true,
        command: true,
        ..Default::default()
    };
    for (page, key) in Page::ALL.into_iter().zip([
        egui::Key::Num1,
        egui::Key::Num2,
        egui::Key::Num3,
        egui::Key::Num4,
        egui::Key::Num5,
    ]) {
        let output = h.key(app, key, command);
        require(app.page == page, "A page shortcut did not navigate.")?;
        require(
            focused_label(&output)? == page.label(),
            "Page navigation did not retain visible keyboard focus.",
        )?;
    }
    results.push(passed("page_shortcuts_and_focus"));
    h.key(app, egui::Key::Num2, command);
    let output = h.key(app, egui::Key::F, command);
    require(
        focused_label(&output)? == "Search documents by filename",
        "Document search was not labelled/focused.",
    )?;
    h.frame(app, vec![egui::Event::Text("not-a-real-file".into())]);
    require(
        app.search == "not-a-real-file",
        "Typing did not reach the filename search.",
    )?;
    app.search.clear();
    app.selected = Some(doc.id);
    app.page = Page::Review;
    app.review_pane = ReviewPane::Findings;
    app.reader_view.open_retained(saved.clone());
    app.check_view.set_review(review.clone());
    let output = h.key(app, egui::Key::F, command);
    require(
        app.review_pane == ReviewPane::Document && focused_label(&output)? == "Find text",
        "Connected document search did not switch/focus the document tab.",
    )?;
    h.key(app, egui::Key::Num3, command);
    let output = h.key(app, egui::Key::F, command);
    require(
        focused_label(&output)? == "Search legal sources",
        "Legal-source search was not labelled/focused.",
    )?;
    results.push(passed("scoped_search_and_typing"));
    h.key(app, egui::Key::O, command);
    require(
        app.file_dialog.state() == &egui_file_dialog::DialogState::Open,
        "Open-document shortcut did not open its picker.",
    )?;
    let page = app.page;
    h.key(app, egui::Key::Num5, command);
    require(
        app.page == page,
        "A global shortcut navigated behind the file picker.",
    )?;
    for _ in 0..24 {
        let output = h.key(app, egui::Key::Tab, egui::Modifiers::NONE);
        let id = output
            .platform_output
            .accesskit_update
            .as_ref()
            .unwrap()
            .focus;
        require(
            !Page::ALL
                .into_iter()
                .any(|p| egui::Id::unique(("workspace-page", p.label())).accesskit_id() == id),
            "Keyboard focus escaped the modal file picker.",
        )?;
    }
    h.key(app, egui::Key::Escape, egui::Modifiers::NONE);
    require(
        app.file_dialog.state() != &egui_file_dialog::DialogState::Open,
        "Escape failed to dismiss the file picker.",
    )?;
    results.push(passed("file_picker_focus_and_dismissal"));
    app.pending_remove = Some(doc.id);
    let output = h.settle(app);
    require(
        focused_label(&output)? == "Keep document",
        "Removal did not focus its safe default.",
    )?;
    let page = app.page;
    h.key(app, egui::Key::Num1, command);
    require(
        app.page == page,
        "A global shortcut navigated behind a removal confirmation.",
    )?;
    h.key(app, egui::Key::Enter, egui::Modifiers::NONE);
    require(
        app.pending_remove.is_none() && app.documents.iter().any(|d| d.id == doc.id),
        "Enter on the default confirmation removed a document.",
    )?;
    app.pending_remove = Some(doc.id);
    h.settle(app);
    h.key(app, egui::Key::Escape, egui::Modifiers::NONE);
    require(
        app.pending_remove.is_none() && doc.path.exists(),
        "Escape did not preserve the document.",
    )?;
    results.push(passed("safe_confirmation_default_and_escape"));
    let mut h = Harness::new(1280, 960, 2.0);
    app.page = Page::Review;
    app.selected = None;
    h.settle(app);
    let mut found = false;
    for _ in 0..40 {
        let output = h.key(app, egui::Key::Tab, egui::Modifiers::NONE);
        if focused_label(&output)? == "Documents" {
            found = true;
            break;
        }
    }
    require(found, "Tab could not reach document navigation.")?;
    h.key(app, egui::Key::Enter, egui::Modifiers::NONE);
    require(
        app.page == Page::Documents,
        "Enter did not activate navigation.",
    )?;
    let mut found = false;
    for _ in 0..60 {
        let output = h.key(app, egui::Key::Tab, egui::Modifiers::NONE);
        if focused_label(&output)? == doc.name {
            found = true;
            break;
        }
    }
    require(found, "Tab could not reach the document row.")?;
    h.key(app, egui::Key::Space, egui::Modifiers::NONE);
    require(
        app.selected == Some(doc.id) && app.page == Page::Review,
        "Space did not open the focused document row.",
    )?;
    finish_reading(&mut h, app)?;
    let output = h.settle(app);
    h.inspect(&output, "Compact automatic flags", true)?;
    let tree = nodes(&output)?;
    require(
        app.review_pane == ReviewPane::Findings
            && !app.check_view.has_saved_review()
            && tree.values().any(|n| label(n, &tree) == "Legal basis")
            && app
                .workspace
                .as_ref()
                .unwrap()
                .reviews()
                .map_err(|e| e.to_string())?
                .len()
                == 1,
        "Opening the current file must show flags without replacing or adding a review.",
    )?;
    // Opening a historical reading from Findings must reveal the document,
    // rather than leave the compact view on the now-cleared findings pane.
    app.review_pane = ReviewPane::Findings;
    app.document_versions
        .open(app.workspace.as_ref().unwrap(), doc.id);
    h.settle(app);
    h.click(app, "Read saved text")?;
    require(
        app.reader_view.is_retained() && app.review_pane == ReviewPane::Document,
        "Opening a saved version did not select its document tab.",
    )?;
    results.push(passed("tab_enter_and_space_activation"));
    Ok(results)
}
fn finish_reading(h: &mut Harness, app: &mut ComplyApp) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(135);
    while app.choosing || app.reader_view.is_reading() {
        if Instant::now() > deadline {
            return Err("The bounded reader did not finish its synthetic case.".into());
        }
        h.frame(app, vec![]);
        std::thread::sleep(Duration::from_millis(10));
    }
    h.settle(app);
    Ok(())
}

fn require_reading(
    app: &ComplyApp,
    expected: complyph_extract::Status,
    case: &str,
) -> Result<(), String> {
    if let Some(error) = app.reader_view.failure() {
        return Err(format!("{case} Reader failed: {error}"));
    }
    require(
        app.reader_view
            .current()
            .is_some_and(|saved| saved.report.status == expected),
        case,
    )
}

fn recovery_checks(
    app: &mut ComplyApp,
    doc: &Document,
    review: &complyph_core::SavedReview,
    bytes: &[u8],
) -> Result<Vec<CaseResult>, String> {
    let mut results = vec![];
    let mut h = Harness::new(1280, 960, 2.0);
    app.page = Page::Review;
    app.selected = Some(doc.id);
    app.review_pane = ReviewPane::Document;
    let state = app
        .workspace
        .as_ref()
        .unwrap()
        .review_workflow(review.id)
        .map_err(|e| e.to_string())?;
    app.workspace
        .as_ref()
        .unwrap()
        .append_review_action(
            review.id,
            &complyph_core::review_workflow::ReviewActionRequest {
                review_fingerprint: state.review_fingerprint,
                rule_id: Some("PH-LAB-083-01".into()),
                expected_revision: 0,
                reviewer: "Synthetic desktop tester".into(),
                note: "Preserve this fictional history during reading failures.".into(),
                status: Some(complyph_core::review_workflow::ReviewStatus::Resolved),
            },
        )
        .map_err(|e| e.to_string())?;
    let before = app
        .workspace
        .as_ref()
        .unwrap()
        .review_workflow(review.id)
        .map_err(|e| e.to_string())?;
    let old_reading = app
        .workspace
        .as_ref()
        .unwrap()
        .reading_for_review(review.id)
        .map_err(|e| e.to_string())?
        .ok_or("Missing original retained reading.")?;
    let moved = doc.path.with_file_name("Synthetic moved original.docx");
    fs::rename(&doc.path, &moved).map_err(|e| e.to_string())?;
    app.check_view.clear();
    app.reader_view.start(doc.clone(), &h.ctx);
    finish_reading(&mut h, app)?;
    require(
        app.reader_view.current().is_none(),
        "A missing original appeared readable.",
    )?;
    let output = h.settle(app);
    let tree = nodes(&output)?;
    require(
        tree.values()
            .any(|n| label(n, &tree) == "Save review…" && n.is_disabled()),
        "A missing original allowed a numeric review.",
    )?;
    fs::rename(&moved, &doc.path).map_err(|e| e.to_string())?;
    h.click(app, "Read again")?;
    finish_reading(&mut h, app)?;
    require_reading(
        app,
        complyph_extract::Status::Ready,
        "Retry did not recover the restored original.",
    )?;
    require(
        app.review_pane == ReviewPane::Findings,
        "Restored document did not show its automatic flags.",
    )?;
    h.click(app, "Document text")?;
    require(
        app.review_pane == ReviewPane::Document,
        "The original is not reachable from automatic flags.",
    )?;
    results.push(passed("missing_original_and_retry"));
    fs::write(&doc.path, b"PK SYNTHETIC TRUNCATED ZIP - NO REAL DATA")
        .map_err(|e| e.to_string())?;
    h.click(app, "Read again")?;
    finish_reading(&mut h, app)?;
    require_reading(
        app,
        complyph_extract::Status::Unreadable,
        "Malformed Word content did not fail closed.",
    )?;
    let output = h.settle(app);
    let tree = nodes(&output)?;
    require(
        tree.values()
            .any(|n| label(n, &tree) == "Save review…" && n.is_disabled()),
        "Malformed content allowed a numeric review.",
    )?;
    results.push(passed("malformed_original_blocks_review"));
    fs::write(&doc.path, bytes).map_err(|e| e.to_string())?;
    h.click(app, "Read again")?;
    finish_reading(&mut h, app)?;
    require_reading(
        app,
        complyph_extract::Status::Ready,
        "Repair did not restore reading.",
    )?;
    let workspace = app.workspace.as_ref().unwrap();
    let after = workspace
        .review_workflow(review.id)
        .map_err(|e| e.to_string())?;
    require(
        serde_json::to_value(&before.saved).unwrap() == serde_json::to_value(&after.saved).unwrap()
            && before.review_fingerprint == after.review_fingerprint
            && serde_json::to_value(&before.events).unwrap()
                == serde_json::to_value(&after.events).unwrap(),
        "A reading failure rewrote review history.",
    )?;
    require(
        workspace.reviews().map_err(|e| e.to_string())?.len() == 1,
        "A retry created an automatic review.",
    )?;
    let retained = workspace
        .reading_for_review(review.id)
        .map_err(|e| e.to_string())?
        .ok_or("The historical reading disappeared.")?;
    require(
        retained.reading_sha256 == old_reading.reading_sha256
            && retained.saved.report == old_reading.saved.report,
        "A retry replaced historical text.",
    )?;
    results.push(passed("repaired_reading_preserves_history"));
    Ok(results)
}
fn nodes(output: &egui::FullOutput) -> Result<HashMap<NodeId, Node>, String> {
    output
        .platform_output
        .accesskit_update
        .as_ref()
        .map(|u| u.nodes.clone().into_iter().collect())
        .ok_or("No accessibility output was generated.".into())
}
fn label(node: &Node, tree: &HashMap<NodeId, Node>) -> String {
    node.label().map(str::to_owned).unwrap_or_else(|| {
        node.labelled_by()
            .iter()
            .filter_map(|id| tree.get(id))
            .filter_map(|n| n.value().or(n.label()))
            .collect::<Vec<_>>()
            .join(" ")
    })
}
fn bounds(node: &Node) -> Option<Rect> {
    node.bounds().map(|r| {
        Rect::from_min_max(
            pos2(r.x0 as f32, r.y0 as f32),
            pos2(r.x1 as f32, r.y1 as f32),
        )
    })
}
fn widget_response(ctx: &egui::Context, id: NodeId) -> Option<egui::Response> {
    // SAFETY: these are the original high-entropy egui IDs emitted by this frame.
    ctx.read_response(unsafe { egui::Id::from_high_entropy_bits(id.0) })
}
fn check_preview_controls(output: &egui::FullOutput, expect_sign_out: bool) -> Result<(), String> {
    let tree = nodes(output)?;
    let has = |text: &str| tree.values().any(|node| label(node, &tree) == text);
    require(
        ![
            "Continue with ChatGPT",
            "Send to OpenAI",
            "Refresh models",
            "Retry sign-in",
            "Enable plan usage",
            "Add another connection",
        ]
        .iter()
        .any(|name| has(name))
            && has("Sign out") == expect_sign_out,
        "Unexpected AI controls in the future preview",
    )
}

fn window_present(output: &egui::FullOutput, title: &str) -> Result<(), String> {
    let tree = nodes(output)?;
    if !tree
        .values()
        .any(|n| n.role() == Role::Window && label(n, &tree) == title)
    {
        return Err(format!("The {title:?} window did not open."));
    }
    Ok(())
}
fn inspect(
    output: &egui::FullOutput,
    screen: Rect,
    scale: f32,
    scenario: &str,
    check_navigation: bool,
    ctx: &egui::Context,
) -> Result<(), String> {
    if (output.pixels_per_point - scale).abs() > 0.01 {
        return Err(format!("{scenario}: native scale was not applied."));
    }
    let tree = nodes(output)?;
    for node in tree.values().filter(|n| n.role() == Role::Window) {
        if bounds(node).is_some_and(|b| !screen.expand(2.0).contains_rect(b)) {
            return Err(format!(
                "{scenario}: window {} is outside the viewport: {:?}.",
                label(node, &tree),
                bounds(node)
            ));
        }
    }
    for page in Page::ALL.into_iter().filter(|_| check_navigation) {
        let matches = tree
            .values()
            .filter(|n| n.role() == Role::Button && label(n, &tree) == page.label())
            .collect::<Vec<_>>();
        if matches.len() != 1 {
            return Err(format!(
                "{scenario}: navigation {} is absent or ambiguous.",
                page.label()
            ));
        }
        if !bounds(matches[0]).is_some_and(|b| screen.expand(1.0).contains_rect(b)) {
            return Err(format!(
                "{scenario}: navigation {} is off-screen.",
                page.label()
            ));
        }
    }
    for (id, node) in tree.iter().filter(|(_, n)| {
        matches!(
            n.role(),
            Role::Button
                | Role::TextInput
                | Role::MultilineTextInput
                | Role::CheckBox
                | Role::ComboBox
                | Role::RadioButton
                | Role::Tab
        )
    }) {
        if matches!(node.role(), Role::TextInput | Role::MultilineTextInput)
            && label(node, &tree).is_empty()
        {
            return Err(format!(
                "{scenario}: unnamed {:?} with placeholder {:?}.",
                node.role(),
                node.placeholder()
            ));
        }
        let Some(b) = bounds(node) else { continue };
        if !b.is_finite() {
            return Err(format!("{scenario}: non-finite control bounds."));
        }
        // Off-screen items in a clipped horizontal path bar are legitimate.
        // Window bounds and the reachable file-picker actions are checked separately.
        if widget_response(ctx, *id).is_some_and(|r| !r.interact_rect.is_positive()) {
            continue;
        }
        if b.bottom() > screen.top()
            && b.top() < screen.bottom()
            && (b.left() < screen.left() - 2.0 || b.right() > screen.right() + 2.0)
        {
            return Err(format!(
                "{scenario}: {} {:?} overflows horizontally: {b:?} / {screen:?}",
                label(node, &tree),
                node.role()
            ));
        }
    }
    Ok(())
}

const REVIEW_SAMPLE: &[u8] = include_bytes!("../../../examples/Synthetic labour issues.docx");

fn review_fixture(
    root: &Path,
) -> Result<
    (
        ComplyApp,
        Document,
        complyph_core::SavedExtraction,
        complyph_core::SavedReview,
    ),
    String,
> {
    fs::create_dir(root).map_err(|e| e.to_string())?;
    let original =
        root.join("Synthetic document with a long filename for display and keyboard checks.docx");
    let bytes = REVIEW_SAMPLE;
    fs::write(&original, bytes).map_err(|e| e.to_string())?;
    let paths = WorkspacePaths::under(root.join("data"));
    let mut app = ComplyApp::new(Ok(paths));
    if let Some(error) = &app.startup_error {
        return Err(error.clone());
    }
    let workspace = app
        .workspace
        .as_ref()
        .ok_or("Fixture workspace is unavailable.")?;
    let doc = workspace
        .register_document(&original)
        .map_err(|e| e.to_string())?;
    let report = complyph_extract::extract(complyph_extract::Format::Docx, bytes);
    let saved = workspace
        .save_extraction(
            &doc,
            &complyph_core::document_snapshot(&original).map_err(|e| e.to_string())?,
            report,
        )
        .map_err(|e| e.to_string())?;
    let context = complyph_checks::Context {
        normal_hours: complyph_checks::Applicability::Covered,
        ordinary_overtime: complyph_checks::Applicability::Covered,
        night_differential: complyph_checks::Applicability::Covered,
        meal_period: complyph_checks::Applicability::Covered,
        weekly_rest: complyph_checks::Applicability::Covered,
        operative_terms_confirmed: true,
        ..Default::default()
    };
    let review = workspace
        .save_review_for_reading(
            doc.id,
            &saved,
            complyph_checks::review(&saved.report, &saved.sha256, context),
        )
        .map_err(|e| e.to_string())?;
    app.documents = workspace.documents().map_err(|e| e.to_string())?;
    Ok((app, doc, saved, review))
}

// Exercise the same file intake, worker and save buttons used by the desktop.
// Reopen the database as well as checking the visible list.
fn session_checks(root: &Path) -> Result<(), String> {
    let first = root.join("One-time sample.docx");
    let second = root.join("Kept sample.docx");
    for path in [&first, &second] {
        fs::write(path, REVIEW_SAMPLE).map_err(|e| e.to_string())?;
    }
    let paths = WorkspacePaths::under(root.join("one-time"));
    let mut app = ComplyApp::new(Ok(paths.clone()));
    let mut h = Harness::new(1280, 960, 2.);
    h.settle(&mut app);
    app.accept_files(vec![first.clone(), first.clone(), second.clone()], &h.ctx);
    finish_reading(&mut h, &mut app)?;
    require_reading(&app, complyph_extract::Status::Ready, "One-time open")?;
    let output = h.settle(&mut app);
    h.inspect(&output, "One-time review", true)?;
    require(
        app.documents.is_empty()
            && app
                .temporary
                .as_ref()
                .is_some_and(|d| d.name == "One-time sample.docx"),
        "One-time file entered Documents or opened out of order.",
    )?;
    h.click(&mut app, "Next file (1)")?;
    finish_reading(&mut h, &mut app)?;
    require_reading(
        &app,
        complyph_extract::Status::Ready,
        "Next one-time reading",
    )?;
    let workspace = Workspace::open(&paths).map_err(|e| e.to_string())?;
    require(
        workspace.documents().map_err(|e| e.to_string())?.is_empty()
            && workspace.reviews().map_err(|e| e.to_string())?.is_empty(),
        "A one-time file was retained.",
    )?;
    h.click(&mut app, "Save reading")?;
    let id = app
        .selected
        .ok_or("Saving did not open the retained entry.")?;
    require(
        app.documents.len() == 1 && app.documents[0].name == "Kept sample.docx" && app.reading_kept,
        "The wrong file was retained.",
    )?;
    h.click(&mut app, "End session")?;
    require(
        !app.active() && app.queued.is_empty() && app.reader_view.current().is_none(),
        "End session kept an active reading.",
    )?;
    fs::write(
        &second,
        include_bytes!("../../../examples/Synthetic revision corrected.docx"),
    )
    .map_err(|e| e.to_string())?;
    app.select_document(id, &h.ctx);
    finish_reading(&mut h, &mut app)?;
    require_reading(&app, complyph_extract::Status::Ready, "Revised original")?;
    let before = workspace
        .extraction(id)
        .map_err(|e| e.to_string())?
        .ok_or("Saved reading missing.")?;
    require(
        app.reader_view
            .current()
            .is_some_and(|r| r.sha256 != before.sha256)
            && workspace
                .document_history(id)
                .map_err(|e| e.to_string())?
                .versions
                .len()
                == 1,
        "Reopening a changed file overwrote history or displayed stale content.",
    )?;
    h.click(&mut app, "Save reading")?;
    h.click(&mut app, "End session")?;
    drop(app);
    drop(workspace);
    let reopened = Workspace::open(&paths).map_err(|e| e.to_string())?;
    require(
        reopened.documents().map_err(|e| e.to_string())?.len() == 1
            && reopened.reviews().map_err(|e| e.to_string())?.is_empty()
            && reopened
                .document_history(id)
                .map_err(|e| e.to_string())?
                .versions
                .len()
                == 2,
        "Only the two explicitly saved versions should be available after restart.",
    )
}

// Produced by TugmaPH 0.2.0's fictional_exchange test. Keep the export unchanged
// so we test its actual Word structure, escaping and paragraph boundaries.
fn offer_checks(root: &Path) -> Result<(), String> {
    const OFFER: &[u8] = include_bytes!("../tests/fixtures/tugmaph-offer.docx");
    let file =
        std::path::absolute(root.join("Offer & terms – Peña.DOCX")).map_err(|e| e.to_string())?;
    fs::write(&file, OFFER).map_err(|e| e.to_string())?;
    let paths = WorkspacePaths::under(root.join("offer-review"));
    let mut app = ComplyApp::start(Ok(paths.clone()));
    let mut h = Harness::new(1280, 960, 1.);
    app.page = Page::Reports;
    // TugmaPH sends the canonical absolute path, including the Windows verbatim prefix.
    let saved_path = file.canonicalize().map_err(|e| e.to_string())?;
    let offer = crate::offer::Offer::parse(std::iter::once(saved_path.into_os_string()))?;
    app.open_offer(offer, &h.ctx);
    finish_reading(&mut h, &mut app)?;
    require_reading(&app, complyph_extract::Status::Ready, "TugmaPH offer")?;
    let reading = app.reader_view.current().ok_or("Missing offer reading.")?;
    require(
        app.page == Page::Review
            && app.temporary.is_some()
            && !app.check_view.has_saved_review()
            && reading.report.units.iter().map(|u| u.text.as_str()).eq([
                "Offer for review",
                "Role & schedule",
                "8 < 10",
                "Fictional terms only.",
            ]),
        "TugmaPH offer wording or one-time review changed.",
    )?;
    h.click(&mut app, "End session")?;
    drop(app);
    let workspace = Workspace::open(&paths).map_err(|e| e.to_string())?;
    require(
        workspace.documents().map_err(|e| e.to_string())?.is_empty()
            && workspace.reviews().map_err(|e| e.to_string())?.is_empty()
            && fs::read(&file).map_err(|e| e.to_string())? == OFFER,
        "Opening the offer changed its original or saved history.",
    )
}

#[test]
fn tugmaph_offer_is_temporary() -> Result<(), String> {
    offer_checks(tempfile::tempdir().unwrap().path())
}

#[test]
fn one_time_intake_and_explicit_version_history() -> Result<(), String> {
    let temp = tempfile::tempdir().unwrap();
    session_checks(temp.path())
}

#[test]
fn one_time_ocr_failure_and_cancellation_leave_no_history() -> Result<(), String> {
    let temp = tempfile::tempdir().unwrap();
    let paths = WorkspacePaths::under(temp.path().join("data"));
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut app = ComplyApp::new(Ok(paths.clone()));
    let mut h = Harness::new(1440, 1050, 1.);
    app.accept_files(vec![examples.join("Synthetic damaged.docx")], &h.ctx);
    finish_reading(&mut h, &mut app)?;
    assert!(
        !app.reader_view
            .current()
            .is_some_and(|r| r.report.status == complyph_extract::Status::Ready)
    );
    assert!(app.documents.is_empty());
    h.click(&mut app, "End session")?;
    let scan = examples.join("Synthetic OCR policy.pdf");
    app.accept_files(vec![scan.clone()], &h.ctx);
    finish_reading(&mut h, &mut app)?;
    h.click(&mut app, "Run local OCR")?;
    finish_reading(&mut h, &mut app)?;
    require_reading(&app, complyph_extract::Status::Ready, "Private OCR")?;
    assert!(app.reader_view.current().unwrap().report.ocr.is_some());
    h.click(&mut app, "End session")?;
    assert!(!app.active() && app.reader_view.current().is_none());
    app.accept_files(vec![scan], &h.ctx);
    app.end_session();
    h.settle(&mut app);
    assert!(!app.active() && !app.choosing);
    drop(app);
    let w = Workspace::open(&paths).unwrap();
    assert!(w.documents().unwrap().is_empty());
    assert!(w.reviews().unwrap().is_empty());
    Ok(())
}

#[test]
fn one_time_review_is_retained_only_on_confirmation() -> Result<(), String> {
    let temp = tempfile::tempdir().unwrap();
    let paths = WorkspacePaths::under(temp.path().join("data"));
    let file = temp.path().join("Private sample.docx");
    fs::write(&file, REVIEW_SAMPLE).unwrap();
    let mut app = ComplyApp::new(Ok(paths.clone()));
    let mut h = Harness::new(1440, 1050, 1.);
    app.accept_files(vec![file.clone()], &h.ctx);
    finish_reading(&mut h, &mut app)?;
    require_reading(&app, complyph_extract::Status::Ready, "Private Word input")?;
    let read = app.reader_view.current().unwrap().clone();
    h.click(&mut app, "Save review…")?;
    h.click(&mut app,"I verified the extracted text against the original and checked that the terms apply to this document, not examples or quotations.")?;
    fs::write(&file, b"changed").unwrap();
    h.click(&mut app, "Confirm and save")?;
    assert!(
        app.workspace
            .as_ref()
            .unwrap()
            .documents()
            .unwrap()
            .is_empty()
    );
    fs::write(&file, REVIEW_SAMPLE).unwrap();
    h.click(&mut app, "Confirm and save")?;
    assert!(app.reading_kept && app.temporary.is_none());
    assert_eq!(app.documents.len(), 1);
    h.click(&mut app, "End session")?;
    drop(app);
    let w = Workspace::open(&paths).unwrap();
    let reviews = w.reviews().unwrap();
    assert_eq!(reviews.len(), 1);
    assert_eq!(
        w.reading_for_review(reviews[0].id)
            .unwrap()
            .unwrap()
            .saved
            .report,
        read.report
    );
    Ok(())
}

fn run_suite(root: &Path) -> Result<serde_json::Value, String> {
    let (mut app, doc, saved, review) = review_fixture(root)?;
    let bytes = REVIEW_SAMPLE;
    let original = doc.path.clone();
    let mut results = vec![];
    for (width, height) in [(1280, 960), (1920, 1080), (2560, 1440)] {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let mut h = Harness::new(width, height, scale);
            let mut scenarios = 0;
            app.selected = None;
            for page in Page::ALL {
                app.page = page;
                let output = h.settle(&mut app);
                h.inspect(&output, page.label(), true)?;
                scenarios += 1;
            }
            app.page = Page::Settings;
            let output = h.click(&mut app, "Run local AI checks")?;
            h.inspect(&output, "Local AI safeguard results", true)?;
            h.click(&mut app, "Copy safeguard report")?;
            let copied: complyph_ai::validation::Report = serde_json::from_str(
                h.clipboard
                    .as_deref()
                    .ok_or("The local safeguard report was not copied.")?,
            )
            .map_err(|_| "The copied local safeguard report was invalid.")?;
            require(
                copied.passed(),
                "The Settings safeguard check did not pass.",
            )?;
            app.page = Page::Review;
            app.selected = Some(doc.id);
            app.reader_view.open_retained(saved.clone());
            app.check_view.set_review(review.clone());
            for pane in [ReviewPane::Document, ReviewPane::Findings] {
                app.review_pane = pane;
                let output = h.settle(&mut app);
                h.inspect(&output, "Connected review", true)?;
                scenarios += 1;
            }
            let output = h.click(&mut app, "Review or change scope")?;
            h.inspect(&output, "Review applicability form", true)?;
            scenarios += 1;
            app.check_view.set_review(review.clone());
            app.document_versions
                .open(app.workspace.as_ref().unwrap(), doc.id);
            let output = h.settle(&mut app);
            window_present(&output, "Document versions")?;
            h.inspect(&output, "Document versions", true)?;
            scenarios += 1;
            h.click(&mut app, "Close window")
                .map_err(|e| format!("Document versions close at scale {scale}: {e}"))?;
            app.provision_view
                .open(app.catalog.as_ref().unwrap(), &review, 0);
            let output = h.settle(&mut app);
            window_present(&output, "Offline legal library")?;
            h.inspect(&output, "Supporting provision", true)?;
            scenarios += 1;
            h.click(&mut app, "Close window")
                .map_err(|e| format!("Provision close at scale {scale}: {e}"))?;
            app.ai_view = crate::ai_view::AiView::default();
            app.ai_view.open_with_store(
                app.workspace.as_ref().unwrap(),
                app.catalog.as_ref(),
                &doc,
                &saved,
                Some(complyph_ai::credentials::Store::under(
                    root.join("synthetic-ai-connections"),
                )),
            );
            app.ai_view.quality_prepare()?;
            let output = h.settle(&mut app);
            window_present(&output, "AI review · Future preview")?;
            h.inspect(&output, "AI preview", true)?;
            app.ai_view.quality_account()?;
            let output = h.settle(&mut app);
            h.inspect(&output, "AI preview with saved account", true)?;
            check_preview_controls(&output, false)?;
            for matched in [true, false] {
                app.ai_view
                    .quality_history(app.workspace.as_ref().unwrap(), matched)?;
                let output = h.settle(&mut app);
                h.inspect(&output, "AI simulated result", true)?;
            }
            h.click(&mut app, "Close window")
                .map_err(|e| format!("AI preview close at scale {scale}: {e}"))?;
            app.ai_view
                .open_connection_with_store(Some(complyph_ai::credentials::Store::under(
                    root.join("synthetic-ai-connections"),
                )));
            app.ai_view.quality_account()?;
            let output = h.settle(&mut app);
            window_present(&output, "AI review · Future preview")?;
            check_preview_controls(&output, true)?;
            h.inspect(&output, "AI preview account settings", true)?;
            h.click(&mut app, "Close window")
                .map_err(|e| format!("AI settings close at scale {scale}: {e}"))?;
            app.page = Page::Library;
            app.selected = None;
            h.settle(&mut app);
            let output = h.key(&mut app, egui::Key::F1, egui::Modifiers::NONE);
            window_present(&output, "User guide")?;
            h.inspect(&output, "Library guide", true)?;
            h.click(&mut app, "Close window")?;
            let output = h.click(&mut app, "Updates")?;
            h.inspect(&output, "Library updates", true)?;
            let output = h.click(&mut app, "Advanced")?;
            h.inspect(&output, "Advanced library", true)?;
            let output = h.click(&mut app, "Maintain library")?;
            window_present(&output, "Library maintenance")?;
            h.inspect(&output, "Library maintenance", true)?;
            scenarios += 1;
            h.click(&mut app, "Close window")
                .map_err(|e| format!("Maintenance close at scale {scale}: {e}"))?;
            let output = h.click(&mut app, "Add legal source")?;
            h.inspect(&output, "Add legal source", false)?;
            scenarios += 1;
            h.click(&mut app, "Cancel")?;
            h.click(&mut app, "Browse")?;
            app.pending_remove = Some(doc.id);
            let output = h.settle(&mut app);
            h.inspect(&output, "Remove confirmation", false)?;
            scenarios += 1;
            h.key(&mut app, egui::Key::Escape, egui::Modifiers::NONE);
            app.file_dialog =
                std::mem::take(&mut app.file_dialog).initial_directory(root.to_path_buf());
            app.choose_documents(&h.ctx);
            let output = h.settle(&mut app);
            window_present(&output, "Choose documents")?;
            h.inspect(&output, "File picker", false)?;
            scenarios += 1;
            h.key(&mut app, egui::Key::Escape, egui::Modifiers::NONE);
            if app.file_dialog.state() == &egui_file_dialog::DialogState::Open {
                return Err("Escape did not close the file picker.".into());
            }
            results.push(LayoutResult {
                physical_width: width,
                physical_height: height,
                scale,
                logical_width: h.screen.width(),
                logical_height: h.screen.height(),
                scenarios,
                passed: true,
            });
        }
    }
    if fs::read(&original).map_err(|e| e.to_string())? != bytes {
        return Err("The original fixture changed.".into());
    }
    offer_checks(root)?;
    session_checks(root)?;
    storage_checks(root)?;
    let keyboard = keyboard_checks(&mut app, &doc, &saved, &review)?;
    let recovery = recovery_checks(&mut app, &doc, &review, bytes)?;
    require(
        fs::read(&original).map_err(|e| e.to_string())? == bytes,
        "The original synthetic bytes were not restored.",
    )?;
    Ok(
        serde_json::json!({"profile":PROFILE,"one_time_review_passed":true,"tugmaph_offer_passed":true,"storage_cleanup_passed":true,"version":env!("CARGO_PKG_VERSION"),"layout_cases":results,"keyboard_cases":keyboard,"recovery_cases":recovery,"ai_preview_layout_cases":12,"ai_connected_layout_cases":12,"ai_history_layout_cases":24,"ai_safety_settings_cases":12,"ai_safety_settings_passed":true,"ai_local_redaction_passed":true,"ai_preview_edit_invalidation_passed":true,"ai_no_automatic_submission_passed":true,"ai_live_review_enabled":complyph_ai::protocol::LIVE_REVIEW_ENABLED,"ai_live_account_tested":false,"interactive_windows_display_tested":false,"qualified_legal_review":false}),
    )
}

pub fn run_cli(args: Vec<OsString>) -> Result<(), String> {
    if args.len() != 4 || args[0] != "--output" || args[2] != "--data-dir" {
        return Err(
            "Use --desktop-quality-check --output NEW-JSON --data-dir UNUSED-FIXTURE-DIRECTORY"
                .into(),
        );
    }
    let output = std::path::PathBuf::from(&args[1]);
    let root = std::path::PathBuf::from(&args[3]);
    if output.exists() || root.exists() {
        return Err("Choose a new result file and unused fixture directory. Existing workspaces are never used.".into());
    }
    let result = run_suite(&root)?;
    let file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)
        .map_err(|e| e.to_string())?;
    serde_json::to_writer_pretty(file, &result).map_err(|e| e.to_string())
}

#[test]
fn library_guide_preserves_search_and_separates_source_actions() -> Result<(), String> {
    fn has(output: &egui::FullOutput, text: &str) -> bool {
        let tree = nodes(output).unwrap();
        tree.values()
            .any(|n| label(n, &tree) == text || n.value() == Some(text))
    }
    let temp = tempfile::tempdir().unwrap();
    let (mut app, _, _, _) = review_fixture(&temp.path().join("guide"))?;
    let command = egui::Modifiers {
        ctrl: true,
        command: true,
        ..Default::default()
    };
    for (w, hgt, scale) in [(1440, 960, 1.), (1280, 960, 2.)] {
        app.page = Page::Library;
        app.preferences.dark_mode = scale > 1.;
        let mut h = Harness::new(w, hgt, scale);
        let browse = h.settle(&mut app);
        if w == 1440 {
            let tree = nodes(&browse)?;
            let visible = tree
                .values()
                .filter(|n| {
                    n.role() == Role::Button
                        && label(n, &tree) == "Read source"
                        && bounds(n).is_some_and(|r| h.screen.contains_rect(r))
                })
                .count();
            require(
                visible >= 2,
                "Source rows used too much vertical space on desktop.",
            )?;
        }
        for hidden in [
            "Maintain library",
            "Check approved sources now",
            "Add legal source",
            "Approve daily checks",
        ] {
            assert!(!has(&browse, hidden), "{hidden} in Browse");
        }
        let search = h.key(&mut app, egui::Key::F, command);
        assert_eq!(focused_label(&search)?, "Search legal sources");
        h.frame(
            &mut app,
            vec![egui::Event::Text("unlikely-query-789".into())],
        );
        let empty = h.settle(&mut app);
        assert!(has(&empty, "Clear filters"));
        assert!(!has(&empty, "Read source"));
        let updates = h.click(&mut app, "Updates")?;
        assert!(has(&updates, "Check approved sources now"));
        assert!(!has(&updates, "Clear filters"));
        let guide = h.key(&mut app, egui::Key::F1, egui::Modifiers::NONE);
        window_present(&guide, "User guide")?;
        assert!(has(&guide, "1. Read offline or check for changes"));
        h.click(&mut app, "Close window")?;
        let back = h.click(&mut app, "Browse")?;
        assert!(has(&back, "Clear filters"));
        h.click(&mut app, "Clear filters")?;
        h.key(&mut app, egui::Key::F, command);
        h.frame(&mut app, vec![egui::Event::Text("499".into())]);
        let reader = h.click(&mut app, "Read source")?;
        h.inspect(&reader, "Source reader", true)?;
        assert!(!has(&reader, "Source updates and downloaded history"));
        let find = h.key(&mut app, egui::Key::F, command);
        assert_eq!(focused_label(&find)?, "Find in saved legal source");
        let guide = h.key(&mut app, egui::Key::F1, egui::Modifiers::NONE);
        assert!(has(&guide, "1. Search saved references"));
        let guide = h.click(&mut app, "Review a document")?;
        assert!(has(&guide, "1. Open a PDF or Word document"));
        h.click(&mut app, "Close window")?;
        h.click(&mut app, "Back to library")?;
        h.click(&mut app, "Clear filters")?;
        let advanced = h.click(&mut app, "Advanced")?;
        assert!(has(&advanced, "Maintain library") && has(&advanced, "Add legal source"));
        h.click(&mut app, "Browse")?;
    }
    Ok(())
}

#[test]
fn review_card_controls_keep_saved_evidence_and_notes() -> Result<(), String> {
    let temp = tempfile::tempdir().unwrap();
    let (mut app, doc, saved, review) = review_fixture(&temp.path().join("review"))?;
    let mut h = Harness::new(1440, 960, 1.0);
    app.page = Page::Review;
    app.selected = Some(doc.id);
    app.reader_view.open_retained(saved);
    app.check_view.set_review(review.clone());
    let first = review
        .review
        .findings
        .iter()
        .find(|f| f.outcome == complyph_checks::Outcome::PotentialIssue)
        .unwrap();
    let output = h.settle(&mut app);
    h.inspect(&output, "Saved findings", true)?;
    h.click(&mut app, &format!("Collapse {}", first.title))?;
    h.click(&mut app, &format!("Expand {}", first.title))?;
    let output = h.click(&mut app, "Review finding")?;
    let tree = nodes(&output)?;
    assert!(
        tree.values()
            .any(|n| label(n, &tree) == "Reviewer name (self-reported)")
    );
    h.click(&mut app, "Close editor")?;
    let output = h.click(&mut app, "View passage")?;
    let tree = nodes(&output)?;
    assert!(
        tree.values()
            .any(|n| n.value() == Some("Finding passage") || label(n, &tree) == "Finding passage")
    );
    let output = h.click(&mut app, &first.article)?;
    window_present(&output, "Offline legal library")?;
    h.click(&mut app, "Close window")?;
    h.click(&mut app, "Report actions")?;
    let output = h.settle(&mut app);
    h.inspect(&output, "Report actions", true)?;
    h.key(&mut app, egui::Key::Escape, egui::Modifiers::NONE);
    h.click(&mut app, "Filter findings")?;
    let output = h.click(&mut app, "Needs context (15)")?;
    let tree = nodes(&output)?;
    assert!(
        tree.values()
            .any(|n| label(n, &tree) == "Collapse Annual paid service incentive leave")
    );
    assert!(
        !tree
            .values()
            .any(|n| label(n, &tree) == format!("Expand {}", first.title))
    );
    let output = h.click(&mut app, "Document actions")?;
    let tree = nodes(&output)?;
    assert!(
        tree.values()
            .any(|n| label(n, &tree) == "Version history / compare…")
    );
    Ok(())
}

#[test]
fn reader_navigation_returns_to_the_saved_passage() -> Result<(), String> {
    let temp = tempfile::tempdir().unwrap();
    let (mut app, doc, saved, review) = review_fixture(&temp.path().join("reader"))?;
    app.page = Page::Review;
    app.selected = Some(doc.id);
    let evidence = &review
        .review
        .findings
        .iter()
        .find(|f| f.title.contains("Night shift differential"))
        .unwrap()
        .evidence[0];
    for (width, height, scale) in [(1440, 940, 1.), (1280, 960, 2.)] {
        let mut h = Harness::new(width, height, scale);
        app.review_pane = ReviewPane::Document;
        app.reader_view.open_retained(saved.clone());
        app.check_view.set_review(review.clone());
        app.reader_view.jump_to(&saved.sha256, evidence);
        let output = h.settle(&mut app);
        h.inspect(&output, "Document passage", true)?;
        let verify = |output: &egui::FullOutput, text: &str| -> Result<(), String> {
            let tree = nodes(output)?;
            require(
                tree.values()
                    .any(|n| n.value() == Some(text) || label(n, &tree) == text),
                &format!("Missing reader text {text}"),
            )
        };
        verify(&output, "5 of 7 locations")?;
        verify(&h.click(&mut app, "Next")?, "6 of 7 locations")?;
        verify(&h.click(&mut app, "Previous")?, "5 of 7 locations")?;
        let command = egui::Modifiers {
            ctrl: true,
            command: true,
            ..Default::default()
        };
        h.key(&mut app, egui::Key::F, command);
        h.frame(&mut app, vec![egui::Event::Text("overtime".into())]);
        verify(&h.settle(&mut app), "1 of 1 matching location")?;
        let output = h.click(&mut app, "Show selected passage")?;
        verify(&output, "5 of 7 locations")?;
        verify(&output, &evidence.location.label())?;
    }
    Ok(())
}

#[cfg(windows)]
#[test]
fn settings_creates_a_verified_private_backup() -> Result<(), String> {
    let temp = tempfile::tempdir().unwrap();
    let (app, doc, _, _) = review_fixture(&temp.path().join("protected"))?;
    let paths = app.paths.clone().unwrap();
    drop(app);
    complyph_core::protection::protect(&paths).map_err(|e| e.to_string())?;
    let mut app = ComplyApp::new(Ok(paths.clone()));
    app.page = Page::Settings;
    let mut h = Harness::new(1280, 820, 1.);
    let output = h.click(&mut app, "Create encrypted backup")?;
    h.inspect(&output, "Private backup", true)?;
    require(
        app.notice
            .as_ref()
            .is_some_and(|n| !n.error && n.text.contains("backup verified")),
        "The backup was not confirmed.",
    )?;
    let backups = std::fs::read_dir(paths.root.join("backups")).unwrap();
    let mut copies = 0;
    for entry in backups {
        let copy = WorkspacePaths::under(entry.unwrap().path());
        complyph_core::protection::verify(&copy).map_err(|e| e.to_string())?;
        let w = Workspace::open(&copy).map_err(|e| e.to_string())?;
        require(
            w.documents().unwrap()[0].id == doc.id,
            "Saved document missing.",
        )?;
        copies += 1;
    }
    require(copies == 2, "Expected an automatic and a manual backup.")
}

#[test]
fn review_history_opens_the_right_reading_and_keeps_notice_clear() -> Result<(), String> {
    let temp = tempfile::tempdir().unwrap();
    let (mut app, doc, _, review) = review_fixture(&temp.path().join("history"))?;
    for (width, height, scale) in [(1280, 960, 2.), (1440, 960, 1.)] {
        let mut h = Harness::new(width, height, scale);
        app.end_session();
        app.page = Page::Reports;
        let output = h.settle(&mut app);
        let tree = nodes(&output)?;
        let row = tree
            .values()
            .find(|node| {
                node.role() == Role::Button
                    && label(node, &tree).contains(&format!("Review #{} · File", review.id))
            })
            .ok_or("Review history row missing")?;
        h.click(&mut app, &label(row, &tree))?;
        let output = h.click(&mut app, "Open connected review")?;
        h.inspect(&output, "Reopened report", true)?;
        assert_eq!(app.selected, Some(doc.id));
        assert!(app.reader_view.is_retained());
        let tree = nodes(&output)?;
        let message = &app.notice.as_ref().ok_or("Missing reading notice")?.text;
        let rect = |name: &str| {
            tree.values()
                .find(|node| label(node, &tree) == name || node.value() == Some(name))
                .and_then(bounds)
                .ok_or_else(|| format!("Missing bounds for {name}"))
        };
        assert!(rect(message)?.right() < rect("Dismiss")?.left());
        h.click(&mut app, "Dismiss")?;
        assert!(app.notice.is_none());
    }
    Ok(())
}

#[test]
fn dark_workspace_reopens_the_latest_review_and_switches_back() -> Result<(), String> {
    let temp = tempfile::tempdir().unwrap();
    let (mut app, doc, _, review) = review_fixture(&temp.path().join("dark"))?;
    let mut h = Harness::new(1440, 940, 1.);
    app.page = Page::Settings;
    h.click(&mut app, "Dark mode")?;
    require(
        h.ctx.theme() == egui::Theme::Dark
            && app
                .workspace
                .as_ref()
                .unwrap()
                .preferences()
                .map_err(|e| e.to_string())?
                .dark_mode,
        "Theme preference was not saved.",
    )?;
    for (width, height, scale) in [(1440, 940, 1.), (1280, 960, 2.)] {
        let mut h = Harness::new(width, height, scale);
        app.selected = None;
        for page in Page::ALL {
            app.page = page;
            let output = h.settle(&mut app);
            h.inspect(&output, page.label(), true)?;
        }
        app.page = Page::Review;
        let output = h.click(&mut app, "Open saved review")?;
        h.inspect(&output, "Dark review", true)?;
        require(
            app.selected == Some(doc.id)
                && app.reader_view.is_retained()
                && app
                    .reader_view
                    .current()
                    .is_some_and(|s| s.sha256 == review.review.document_sha256),
            "The dashboard opened the wrong reading.",
        )?;
    }
    app.page = Page::Settings;
    h.click(&mut app, "Dark mode")?;
    require(
        h.ctx.theme() == egui::Theme::Light && !app.preferences.dark_mode,
        "Switching to light mode failed.",
    )
}

#[test]
fn new_reading_flags_first_and_only_saves_explicit_hr_decisions() -> Result<(), String> {
    let temp = tempfile::tempdir().unwrap();
    for width in [850, 1440] {
        let (mut app, doc, saved, original) = review_fixture(&temp.path().join(width.to_string()))?;
        let mut h = Harness::new(width, 1050, 1.0);
        app.page = Page::Review;
        app.select_document(doc.id, &h.ctx);
        finish_reading(&mut h, &mut app)?;
        let output = h.settle(&mut app);
        h.inspect(&output, "Automatic flags", true)?;
        assert!(!app.check_view.has_saved_review());
        assert!(app.review_pane == ReviewPane::Findings);
        let tree = nodes(&output)?;
        assert!(tree.values().any(|n| label(n, &tree) == "Legal basis"));
        assert!(!tree.values().any(|n| label(n, &tree) == "Confirm and save"));
        let output = h.click(&mut app, "Legal basis")?;
        window_present(&output, "Offline legal library")?;
        h.click(&mut app, "Close window")?;
        h.click(&mut app, "View passage")?;
        assert!(app.review_pane == ReviewPane::Document);
        if width == 850 {
            h.click(&mut app, "Findings")?;
        }
        h.click(&mut app, "HR review")?;
        h.click(&mut app, "Confirm issue")?;
        h.click(&mut app, "Save review…")?;
        let output = h.settle(&mut app);
        let tree = nodes(&output)?;
        assert!(
            tree.values()
                .any(|n| label(n, &tree) == "Confirm and save" && n.is_disabled())
        );
        assert_eq!(app.workspace.as_ref().unwrap().reviews().unwrap().len(), 1);
        h.click(&mut app, "I verified the extracted text against the original and checked that the terms apply to this document, not examples or quotations.")?;
        fs::write(&doc.path, b"changed synthetic bytes").unwrap();
        h.click(&mut app, "Confirm and save")?;
        assert_eq!(app.workspace.as_ref().unwrap().reviews().unwrap().len(), 1);
        fs::write(&doc.path, REVIEW_SAMPLE).unwrap();
        h.click(&mut app, "Confirm and save")?;
        assert!(app.check_view.has_saved_review());
        let reviews = app.workspace.as_ref().unwrap().reviews().unwrap();
        assert_eq!(reviews.len(), 2);
        let latest = reviews.iter().find(|r| r.id != original.id).unwrap();
        assert_eq!(latest.review.document_sha256, saved.sha256);
        assert_eq!(
            latest
                .review
                .findings
                .iter()
                .filter(|f| f.outcome == complyph_checks::Outcome::PotentialIssue)
                .count(),
            1
        );
        assert_eq!(
            latest
                .review
                .findings
                .iter()
                .filter(|f| f.outcome == complyph_checks::Outcome::NeedsContext)
                .count(),
            19
        );
    }
    Ok(())
}

#[test]
fn storage_preview_confirm_and_cancel_preserve_the_right_history() -> Result<(), String> {
    let temp = tempfile::tempdir().unwrap();
    storage_checks(temp.path())
}

fn storage_checks(root: &Path) -> Result<(), String> {
    use complyph_core::storage::Retention;
    let (app, doc, _, review) = review_fixture(&root.join("storage"))?;
    let original = fs::read(&doc.path).map_err(|e| e.to_string())?;
    let paths = app.paths.clone().ok_or("Storage fixture missing")?;
    drop(app);
    #[cfg(windows)]
    complyph_core::protection::protect(&paths).map_err(|e| e.to_string())?;
    let mut app = ComplyApp::start(Ok(paths.clone()));
    let other = root.join("storage/Second synthetic.pdf");
    fs::write(&other, b"Second synthetic original").map_err(|e| e.to_string())?;
    let workspace = app
        .workspace
        .as_ref()
        .ok_or("Storage fixture did not open")?;
    let second = workspace
        .register_document(&other)
        .map_err(|e| e.to_string())?;
    app.documents = workspace.documents().map_err(|e| e.to_string())?;
    app.page = Page::Settings;
    let mut h = Harness::new(1280, 880, 1.);
    h.click(&mut app, "Manage storage")?;
    for (width, height, scale, dark) in [(1440, 960, 1., false), (1280, 960, 2., true)] {
        app.preferences.dark_mode = dark;
        let mut view = Harness::new(width, height, scale);
        let output = view.settle(&mut app);
        view.inspect(&output, "Storage and privacy", true)?;
    }
    app.preferences.dark_mode = false;
    let retention = |app: &ComplyApp| {
        app.workspace
            .as_ref()
            .ok_or("Storage unavailable")?
            .storage()
            .map(|s| s.retention)
            .map_err(|e| e.to_string())
    };
    h.click(&mut app, "7 days")?;
    h.click(&mut app, "Review schedule…")?;
    h.click(&mut app, "Cancel")?;
    require(
        retention(&app)? == Retention::Keep,
        "Cancel enabled retention",
    )?;
    h.click(&mut app, "Review schedule…")?;
    h.click(&mut app, "Enable cleanup")?;
    require(
        retention(&app)? == Retention::Week && app.documents.len() == 2,
        "Cleanup must wait until startup",
    )?;
    h.click(&mut app, "Keep until removed")?;
    h.click(&mut app, "Turn off cleanup")?;
    require(
        retention(&app)? == Retention::Keep,
        "Retention was not disabled",
    )?;
    h.click(&mut app, &format!("#{}  {}", second.id, second.name))?;
    h.click(&mut app, "Remove selected…")?;
    h.click(&mut app, "Remove history")?;
    require(
        app.documents.len() == 1 && app.documents[0].id == doc.id,
        "Selection removed the wrong history",
    )?;
    h.click(&mut app, "Clear all history…")?;
    h.click(&mut app, "Cancel")?;
    require(
        app.workspace
            .as_ref()
            .unwrap()
            .review_workflow(review.id)
            .is_ok(),
        "Cancelling cleanup removed a review",
    )?;
    app.selected = Some(doc.id);
    h.click(&mut app, "Clear all history…")?;
    h.click(&mut app, "Remove history")?;
    require(
        app.documents.is_empty() && !app.active(),
        "Cleanup left an active entry",
    )?;
    drop(app);
    let reopened = Workspace::open(&paths).map_err(|e| e.to_string())?;
    require(
        reopened.documents().map_err(|e| e.to_string())?.is_empty()
            && reopened.review_workflow(review.id).is_err(),
        "Cleanup did not persist",
    )?;
    require(
        fs::read(doc.path).map_err(|e| e.to_string())? == original
            && fs::read(other).map_err(|e| e.to_string())? == b"Second synthetic original",
        "Cleanup changed an original",
    )?;
    Ok(())
}
