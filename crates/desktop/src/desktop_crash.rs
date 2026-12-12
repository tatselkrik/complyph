//! Test-only egui processes. No native window, live account or default workspace.
use super::*;
use std::{
    io::Read,
    process::{Child, Command, Stdio},
    thread,
};

const ORIGINAL: &[u8] = include_bytes!("../../../examples/Synthetic labour issues.docx");
const NOTE: &str = "SYNTHETIC reviewer entry";
const AFTER: &str = "SYNTHETIC entry after restart";
const REVIEWER: &str = "SYNTHETIC reviewer";

fn desktop(root: &Path, expected_page: Page) -> (ComplyApp, Harness) {
    let mut app = ComplyApp::new(Ok(WorkspacePaths::under(root.join("data"))));
    assert_eq!(app.startup_error, None);
    assert_eq!(app.library_error, None);
    assert_eq!(app.documents.len(), 1);
    assert_eq!(app.page, expected_page);
    let mut h = Harness::new(1920, 1440, 1.0);
    if app.page != Page::Reports {
        h.click(&mut app, "Reports").unwrap();
    }
    assert_eq!(app.page, Page::Reports);
    let output = h.settle(&mut app);
    let tree = nodes(&output).unwrap();
    let header = tree
        .values()
        .map(|n| label(n, &tree))
        .find(|text| text.contains("SYNTHETIC.docx") && text.contains("Review #"))
        .expect("Missing saved report header");
    h.click(&mut app, &header).unwrap();
    h.click(&mut app, "Document review notes").unwrap();
    (app, h)
}

fn enter(h: &mut Harness, app: &mut ComplyApp, name: &str, value: &str) {
    let output = h.settle(app);
    let tree = nodes(&output).unwrap();
    let target = tree
        .iter()
        .find(|(_, n)| {
            matches!(n.role(), Role::TextInput | Role::MultilineTextInput)
                && label(n, &tree) == name
        })
        .unwrap_or_else(|| panic!("Missing input: {name}"))
        .0;
    h.frame(
        app,
        vec![egui::Event::AccessKitActionRequest(
            egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Focus,
                target_tree: egui::accesskit::TreeId::ROOT,
                target_node: *target,
                data: None,
            },
        )],
    );
    assert_eq!(focused_label(&h.settle(app)).unwrap(), name);
    h.frame(app, vec![egui::Event::Text(value.into())]);
}

fn edit(h: &mut Harness, app: &mut ComplyApp, note: &str, save: bool) {
    enter(h, app, "Review note (required)", note);
    let output = h.settle(app);
    let tree = nodes(&output).unwrap();
    assert!(
        tree.values()
            .any(|n| label(n, &tree) == "Save reviewer update" && !n.is_disabled())
    );
    if save {
        h.click(app, "Save reviewer update").unwrap();
    }
}

#[test]
fn desktop_actor() {
    let Some(token) = std::env::var_os("COMPLYPH_TEST_DESKTOP_ACTOR") else {
        return;
    };
    let root = std::env::current_dir().unwrap();
    assert_eq!(
        fs::read_to_string(root.join("marker")).unwrap(),
        token.to_str().unwrap()
    );
    assert_eq!(fs::read(root.join("SYNTHETIC.docx")).unwrap(), ORIGINAL);
    let mode = std::env::var("COMPLYPH_TEST_DESKTOP_MODE").unwrap();
    assert!(matches!(mode.as_str(), "draft" | "committed" | "mixed"));
    let save = mode != "draft";
    let (mut app, mut h) = desktop(&root, Page::Review);
    enter(&mut h, &mut app, "Reviewer name (self-reported)", REVIEWER);
    edit(&mut h, &mut app, NOTE, save);
    if mode == "mixed" {
        edit(&mut h, &mut app, "SYNTHETIC next draft", false);
    }
    let workspace = app.workspace.as_ref().unwrap();
    let id = workspace.reviews().unwrap()[0].id;
    let events = workspace.review_workflow(id).unwrap().events;
    assert_eq!(events.len(), usize::from(save));
    if save {
        assert_eq!(events[0].note, NOTE);
        assert_eq!(events[0].reviewer, REVIEWER);
    }
    assert_eq!(workspace.preferences().unwrap().last_page, "reports");
    fs::write(root.join("ready.tmp"), token.to_str().unwrap()).unwrap();
    fs::rename(root.join("ready.tmp"), root.join("ready")).unwrap();
    // EOF if the parent itself crashes. Never leave a detached test process.
    std::io::stdin().read_exact(&mut [0]).unwrap();
    panic!("The actor must be terminated while the app is still open");
}

struct Actor(Child);
impl Drop for Actor {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn terminate_at_barrier(root: &Path, mode: &str) {
    let token = format!("SYNTHETIC-{}-{mode}", std::process::id());
    fs::write(root.join("marker"), &token).unwrap();
    let log = fs::File::create(root.join("actor.log")).unwrap();
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .current_dir(root)
        .args([
            "--exact",
            "app::quality::crash::desktop_actor",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("COMPLYPH_TEST_DESKTOP_ACTOR", &token)
        .env("COMPLYPH_TEST_DESKTOP_MODE", mode)
        .stdin(Stdio::piped())
        .stdout(log.try_clone().unwrap())
        .stderr(log);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = Actor(command.spawn().unwrap());
    let start = Instant::now();
    while !root.join("ready").try_exists().unwrap() {
        if child.0.try_wait().unwrap().is_some() || start.elapsed() > Duration::from_secs(90) {
            panic!(
                "Desktop did not reach {mode} barrier: {}",
                fs::read_to_string(root.join("actor.log")).unwrap()
            );
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(fs::read_to_string(root.join("ready")).unwrap(), token);
    assert!(child.0.try_wait().unwrap().is_none());
    child.0.kill().unwrap();
    assert!(!child.0.wait().unwrap().success());
}

#[test]
fn desktop_restart_keeps_saved_notes_and_reopens_the_exact_reading() {
    for mode in ["draft", "committed", "mixed"] {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let path = root.join("SYNTHETIC.docx");
        fs::write(&path, ORIGINAL).unwrap();
        let paths = WorkspacePaths::under(root.join("data"));
        let workspace = Workspace::open(&paths).unwrap();
        let doc = workspace.register_document(&path).unwrap();
        let saved = workspace
            .save_extraction(
                &doc,
                &complyph_core::document_snapshot(&path).unwrap(),
                complyph_extract::extract(complyph_extract::Format::Docx, ORIGINAL),
            )
            .unwrap();
        let review = workspace
            .save_review_for_reading(
                doc.id,
                &saved,
                complyph_checks::review(&saved.report, &saved.sha256, Default::default()),
            )
            .unwrap();
        let fingerprint = workspace
            .review_workflow(review.id)
            .unwrap()
            .review_fingerprint;
        drop(workspace);
        terminate_at_barrier(root, mode);
        let moved = root.join("SYNTHETIC moved.docx");
        fs::rename(&path, &moved).unwrap();
        let (mut app, mut h) = desktop(root, Page::Reports);
        let state = app
            .workspace
            .as_ref()
            .unwrap()
            .review_workflow(review.id)
            .unwrap();
        assert_eq!(state.review_fingerprint, fingerprint);
        assert_eq!(state.events.len(), usize::from(mode != "draft"));
        if mode != "draft" {
            assert_eq!(state.events[0].note, NOTE);
            assert_eq!(state.events[0].reviewer, REVIEWER);
        }
        enter(&mut h, &mut app, "Reviewer name (self-reported)", REVIEWER);
        edit(&mut h, &mut app, AFTER, true);
        h.click(&mut app, "Open connected review").unwrap();
        assert_eq!(app.page, Page::Review);
        assert_eq!(app.selected, Some(doc.id));
        assert!(app.check_view.visible && app.reader_view.is_retained());
        assert_eq!(
            serde_json::to_value(app.reader_view.current().unwrap()).unwrap(),
            serde_json::to_value(&saved).unwrap()
        );
        drop(app);
        let reopened = Workspace::open(&paths).unwrap();
        assert_eq!(reopened.reviews().unwrap().len(), 1);
        let final_state = reopened.review_workflow(review.id).unwrap();
        assert_eq!(final_state.review_fingerprint, fingerprint);
        assert_eq!(final_state.events.len(), state.events.len() + 1);
        assert_eq!(final_state.events.last().unwrap().note, AFTER);
        assert_eq!(final_state.events.last().unwrap().reviewer, REVIEWER);
        assert_eq!(
            serde_json::to_value(&final_state.events[..state.events.len()]).unwrap(),
            serde_json::to_value(&state.events).unwrap()
        );
        assert_eq!(fs::read(&moved).unwrap(), ORIGINAL);
        assert!(!path.try_exists().unwrap());
        eprintln!("Desktop recovery passed at {mode} barrier");
    }
}
