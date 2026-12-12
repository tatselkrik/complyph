//! Real process termination against disposable synthetic SQLite/WAL workspaces.
use complyph_core::{
    ReviewActionRequest, ReviewStatus, Workspace, WorkspacePaths, document_snapshot,
};
use complyph_extract::{Format, Status};
use rusqlite::{Connection, OpenFlags, TransactionBehavior, params};
use serde_json::{Value, json};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const WAIT: Duration = Duration::from_secs(30);
const PENDING: usize = 64;
const ORIGINAL: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/Synthetic labour issues.docx"
));

fn sidecar(database: &Path, suffix: &str) -> PathBuf {
    let mut name = database.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

struct OwnedActor(Child);
impl Drop for OwnedActor {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn wait_for_absence(path: &Path) {
    let start = Instant::now();
    loop {
        match path.try_exists() {
            Ok(false) => return,
            Ok(true) => {}
            #[cfg(windows)]
            Err(error) if error.raw_os_error() == Some(5) => {
                // A deletion-pending observation is unknown, never absence.
            }
            Err(error) => panic!("Unexpected sidecar observation: {error}"),
        }
        assert!(
            start.elapsed() < WAIT,
            "Normal sidecar cleanup did not finish"
        );
        thread::sleep(Duration::from_millis(2));
    }
}

fn wait_for_ready(actor: &mut OwnedActor, root: &Path, nonce: &str) -> Value {
    let started = Instant::now();
    loop {
        if let Some(status) = actor.0.try_wait().unwrap() {
            panic!(
                "Synthetic actor exited before its crash barrier ({status}): {}",
                fs::read_to_string(root.join("SYNTHETIC actor.log")).unwrap_or_default()
            );
        }
        match fs::read(root.join("SYNTHETIC ready.json")) {
            Ok(bytes) => {
                let value: Value = serde_json::from_slice(&bytes).unwrap();
                assert_eq!(value["nonce"].as_str(), Some(nonce));
                return value;
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => panic!("Synthetic crash barrier could not be read: {error}"),
        }
        assert!(
            started.elapsed() < WAIT,
            "Synthetic actor did not reach its barrier"
        );
        thread::sleep(Duration::from_millis(2));
    }
}

fn park_until_terminated() -> ! {
    let mut input = [0];
    std::io::stdin()
        .read_exact(&mut input)
        .expect("The synthetic parent disappeared before terminating its actor");
    panic!("The synthetic actor must be terminated, never released normally");
}

#[test]
fn crash_actor() {
    let Some(root) = std::env::var_os("COMPLYPH_TEST_SQLITE_CRASH_ROOT") else {
        return;
    };
    let root = PathBuf::from(root);
    let nonce = std::env::var("COMPLYPH_TEST_SQLITE_CRASH_NONCE").unwrap();
    assert_eq!(
        fs::read(root.join("SYNTHETIC marker")).unwrap(),
        nonce.as_bytes()
    );
    let config: Value =
        serde_json::from_slice(&fs::read(root.join("SYNTHETIC config.json")).unwrap()).unwrap();
    let mode = config["mode"].as_str().unwrap();
    assert!(matches!(mode, "pending" | "committed" | "mixed"));
    let review_id = config["review_id"].as_i64().unwrap();
    let initial_event = config["initial_event"].as_i64().unwrap();
    let paths = WorkspacePaths::under(root.join("SYNTHETIC workspace"));
    let workspace = Workspace::open(&paths).unwrap();
    let mut connection = Connection::open_with_flags(
        &paths.database,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )
    .unwrap();
    connection.busy_timeout(Duration::from_secs(5)).unwrap();
    connection
        .pragma_update(None, "foreign_keys", true)
        .unwrap();
    connection
        .pragma_update(None, "wal_autocheckpoint", 0)
        .unwrap();
    connection.pragma_update(None, "cache_size", 2).unwrap();
    connection.pragma_update(None, "cache_spill", true).unwrap();
    assert_eq!(
        connection
            .query_row("PRAGMA journal_mode", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "wal"
    );
    let committed = if mode != "pending" {
        Some(
            workspace
                .append_review_action(
                    review_id,
                    &ReviewActionRequest {
                        review_fingerprint: config["fingerprint"].as_str().unwrap().into(),
                        rule_id: Some(config["rule_id"].as_str().unwrap().into()),
                        expected_revision: initial_event,
                        reviewer: "SYNTHETIC committed actor".into(),
                        note: "SYNTHETIC COMMITTED CHILD NOTE".into(),
                        status: None,
                    },
                )
                .unwrap(),
        )
    } else {
        None
    };
    let wal = sidecar(&paths.database, "-wal");
    let before_pending = if wal.try_exists().unwrap() {
        fs::metadata(&wal).unwrap().len()
    } else {
        0
    };
    let transaction = if mode != "committed" {
        let tx = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .unwrap();
        for index in 0..PENDING {
            let note = format!("SYNTHETIC PENDING NOTE {index} {}", "x".repeat(3000));
            assert_eq!(tx.execute(
                "INSERT INTO review_actions(review_id,review_fingerprint,rule_id,created_at,reviewer,note,previous_status,new_status)
                 SELECT review_id,review_fingerprint,rule_id,created_at+1,'SYNTHETIC pending actor',?1,NULL,NULL
                 FROM review_actions WHERE id=?2",
                params![note, initial_event],
            ).unwrap(), 1);
        }
        let count: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM review_actions WHERE review_id=?1",
                [review_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 1 + i64::from(committed.is_some()) + PENDING as i64);
        Some(tx)
    } else {
        None
    };
    // Small cache forces pending pages into the real WAL, rather than testing
    // only discarded application memory. No commit/checkpoint follows this.
    let wal_bytes = fs::metadata(&wal).unwrap().len();
    assert!(wal_bytes > 32, "The crash case did not produce WAL frames");
    if transaction.is_some() {
        assert!(
            wal_bytes > before_pending,
            "Pending writes did not grow the WAL"
        );
    }
    let ready = json!({"nonce":nonce,"committed_event":committed,
                       "pending_rows":if transaction.is_some() {PENDING} else {0},
                       "wal_bytes":wal_bytes});
    fs::write(
        root.join("SYNTHETIC ready.tmp"),
        serde_json::to_vec(&ready).unwrap(),
    )
    .unwrap();
    fs::rename(
        root.join("SYNTHETIC ready.tmp"),
        root.join("SYNTHETIC ready.json"),
    )
    .unwrap();
    park_until_terminated();
}

fn action_count(db: &Connection, review: i64) -> i64 {
    db.query_row(
        "SELECT COUNT(*) FROM review_actions WHERE review_id=?1",
        [review],
        |row| row.get(0),
    )
    .unwrap()
}

#[test]
fn process_crashes_preserve_committed_history_and_discard_pending_wal() {
    let mut crashes = 0;
    for round in 0..4 {
        for mode in ["pending", "committed", "mixed"] {
            let temp = tempfile::tempdir().unwrap();
            let root = temp.path();
            let original = root.join("SYNTHETIC original.docx");
            fs::write(&original, ORIGINAL).unwrap();
            let paths = WorkspacePaths::under(root.join("SYNTHETIC workspace"));
            let workspace = Workspace::open(&paths).unwrap();
            let document = workspace.register_document(&original).unwrap();
            let report = complyph_extract::extract(Format::Docx, ORIGINAL);
            assert_eq!(report.status, Status::Ready);
            let reading = workspace
                .save_extraction(&document, &document_snapshot(&original).unwrap(), report)
                .unwrap();
            let reading_id =
                workspace.document_history(document.id).unwrap().versions[0].readings[0].id;
            let saved = workspace
                .save_review_for_reading(
                    document.id,
                    &reading,
                    complyph_checks::review(&reading.report, &reading.sha256, Default::default()),
                )
                .unwrap();
            let rule_id = saved.review.findings[0].rule_id.clone();
            let fingerprint = workspace
                .review_workflow(saved.id)
                .unwrap()
                .review_fingerprint;
            let initial = workspace
                .append_review_action(
                    saved.id,
                    &ReviewActionRequest {
                        review_fingerprint: fingerprint.clone(),
                        rule_id: Some(rule_id.clone()),
                        expected_revision: 0,
                        reviewer: "SYNTHETIC initial reviewer".into(),
                        note: "SYNTHETIC BASELINE".into(),
                        status: Some(ReviewStatus::Acknowledged),
                    },
                )
                .unwrap();
            let original_review = serde_json::to_value(&saved).unwrap();
            let original_reading =
                serde_json::to_value(workspace.retained_reading(reading_id).unwrap()).unwrap();
            let original_event = serde_json::to_value(&initial).unwrap();
            drop(workspace);
            wait_for_absence(&sidecar(&paths.database, "-wal"));
            wait_for_absence(&sidecar(&paths.database, "-shm"));
            // Keep the original cold-reopen cases. In the other two rounds
            // pin a second reviewer's snapshot before the writer even starts.
            let reader = (round >= 2).then(|| {
                let db = Connection::open_with_flags(
                    &paths.database,
                    OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
                )
                .unwrap();
                db.execute_batch("BEGIN").unwrap();
                assert_eq!(action_count(&db, saved.id), 1);
                db
            });
            let nonce = format!("SYNTHETIC-{}-{round}-{mode}", std::process::id());
            fs::write(root.join("SYNTHETIC marker"), &nonce).unwrap();
            let config = json!({"mode":mode,"review_id":saved.id,"initial_event":initial.id,
                              "fingerprint":fingerprint,"rule_id":rule_id});
            fs::write(
                root.join("SYNTHETIC config.json"),
                serde_json::to_vec(&config).unwrap(),
            )
            .unwrap();
            let log = fs::File::create(root.join("SYNTHETIC actor.log")).unwrap();
            let mut command = Command::new(std::env::current_exe().unwrap());
            command
                .args(["--exact", "crash_actor", "--nocapture", "--test-threads=1"])
                .env("COMPLYPH_TEST_SQLITE_CRASH_ROOT", root)
                .env("COMPLYPH_TEST_SQLITE_CRASH_NONCE", &nonce)
                .stdin(Stdio::piped())
                .stdout(log.try_clone().unwrap())
                .stderr(log);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                command.creation_flags(0x08000000); // CREATE_NO_WINDOW for the test-only actor.
            }
            let mut actor = OwnedActor(command.spawn().unwrap());
            let ready = wait_for_ready(&mut actor, root, &nonce);
            assert_eq!(
                ready["pending_rows"].as_u64().unwrap(),
                if mode == "committed" {
                    0
                } else {
                    PENDING as u64
                }
            );
            assert!(
                fs::metadata(sidecar(&paths.database, "-wal"))
                    .unwrap()
                    .len()
                    > 32
            );
            let visible = Connection::open_with_flags(
                &paths.database,
                OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
            )
            .unwrap();
            assert_eq!(
                action_count(&visible, saved.id),
                1 + i64::from(mode != "pending"),
                "Uncommitted rows leaked to another connection"
            );
            drop(visible);
            assert!(actor.0.try_wait().unwrap().is_none());
            actor.0.kill().unwrap();
            assert!(
                !actor.0.wait().unwrap().success(),
                "Actor exited normally instead of being terminated"
            );
            crashes += 1;
            if let Some(db) = &reader {
                assert_eq!(
                    action_count(db, saved.id),
                    1,
                    "Older reader changed at writer death"
                );
            }
            let reopened = Workspace::open(&paths).unwrap();
            let view = reopened.review_workflow(saved.id).unwrap();
            assert_eq!(serde_json::to_value(&view.saved).unwrap(), original_review);
            assert_eq!(
                serde_json::to_value(&view.events[0]).unwrap(),
                original_event
            );
            assert_eq!(view.events.len(), 1 + usize::from(mode != "pending"));
            if mode != "pending" {
                assert_eq!(
                    serde_json::to_value(&view.events[1]).unwrap(),
                    ready["committed_event"]
                );
            }
            assert!(
                !view
                    .events
                    .iter()
                    .any(|event| event.note.starts_with("SYNTHETIC PENDING"))
            );
            assert_eq!(view.status(&rule_id), ReviewStatus::Acknowledged);
            assert_eq!(
                serde_json::to_value(reopened.retained_reading(reading_id).unwrap()).unwrap(),
                original_reading
            );
            let history = reopened.document_history(document.id).unwrap();
            assert_eq!(history.versions.len(), 1);
            assert_eq!(history.versions[0].readings.len(), 1);
            assert_eq!(reopened.reviews().unwrap().len(), 1);
            assert_eq!(fs::read(&original).unwrap(), ORIGINAL);
            let inspection = Connection::open_with_flags(
                &paths.database,
                OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
            )
            .unwrap();
            assert_eq!(
                inspection
                    .query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
                    .unwrap(),
                "ok"
            );
            assert!(
                !inspection
                    .prepare("PRAGMA foreign_key_check")
                    .unwrap()
                    .exists([])
                    .unwrap()
            );
            drop(inspection);
            let revision = view
                .events
                .iter()
                .rfind(|e| e.rule_id.as_deref() == Some(&rule_id))
                .unwrap()
                .id;
            let recovered = reopened
                .append_review_action(
                    saved.id,
                    &ReviewActionRequest {
                        review_fingerprint: view.review_fingerprint,
                        rule_id: Some(rule_id.clone()),
                        expected_revision: revision,
                        reviewer: "SYNTHETIC recovery reviewer".into(),
                        note: "SYNTHETIC POST-CRASH WRITE".into(),
                        status: None,
                    },
                )
                .unwrap();
            drop(reopened);
            if let Some(db) = reader {
                assert_eq!(
                    action_count(&db, saved.id),
                    1,
                    "Older reader changed during recovery"
                );
                db.execute_batch("COMMIT").unwrap();
                assert_eq!(
                    action_count(&db, saved.id),
                    2 + i64::from(mode != "pending")
                );
                assert_eq!(
                    db.query_row(
                        "SELECT MAX(id) FROM review_actions WHERE review_id=?1",
                        [saved.id],
                        |row| row.get::<_, i64>(0)
                    )
                    .unwrap(),
                    recovered.id
                );
            }
            let second = Workspace::open(&paths)
                .unwrap()
                .review_workflow(saved.id)
                .unwrap();
            assert_eq!(
                serde_json::to_value(second.events.last().unwrap()).unwrap(),
                serde_json::to_value(recovered).unwrap()
            );
            assert_eq!(
                serde_json::to_value(&second.saved).unwrap(),
                original_review
            );
            eprintln!(
                "Synthetic process-crash round {round}, mode {mode}: WAL recovered, history intact, fresh write persisted"
            );
        }
    }
    assert_eq!(crashes, 12);
}
