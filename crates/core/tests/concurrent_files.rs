//! Real SQLite/WAL contention with disposable synthetic documents and reviews.
use complyph_core::{
    ReviewActionRequest, ReviewStatus, Workspace, WorkspaceError, WorkspacePaths, document_snapshot,
};
use complyph_extract::{Format, Status};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

const WORKERS: usize = 4;
const ROUNDS: usize = 12;
const WAIT: Duration = Duration::from_secs(10);
const ORIGINAL: &[u8] = include_bytes!("../../../examples/Synthetic labour issues.docx");

fn sidecar(database: &Path, suffix: &str) -> PathBuf {
    let mut name = database.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}
fn wait_for(mut ready: impl FnMut() -> bool, message: &str) {
    let start = Instant::now();
    while !ready() {
        assert!(start.elapsed() < WAIT, "{message}");
        thread::sleep(Duration::from_millis(1));
    }
}
struct StopOnDrop(Arc<AtomicBool>);
impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

fn validated_presence(
    observation: io::Result<bool>,
    validate: impl FnOnce() -> io::Result<()>,
) -> io::Result<Option<bool>> {
    // Metadata observation is only telemetry. Validate the actual current path
    // even if that earlier probe raced a Windows delete-pending transition.
    validate()?;
    match observation {
        Ok(exists) => Ok(Some(exists)),
        #[cfg(windows)]
        Err(error) if error.raw_os_error() == Some(5) => Ok(None),
        Err(error) => Err(error),
    }
}

#[test]
fn presence_samples_require_validation_and_preserve_unexpected_errors() {
    use std::cell::Cell;
    let calls = Cell::new(0);
    for exists in [true, false] {
        assert_eq!(
            validated_presence(Ok(exists), || {
                calls.set(calls.get() + 1);
                Ok(())
            })
            .unwrap(),
            Some(exists)
        );
        let error = validated_presence(Ok(exists), || {
            Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "SYNTHETIC validation refusal",
            ))
        })
        .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    }
    assert_eq!(calls.get(), 2);
    let observation = Err(io::Error::new(
        io::ErrorKind::PermissionDenied,
        "SYNTHETIC unexpected probe refusal",
    ));
    assert_eq!(
        validated_presence(observation, || Ok(()))
            .unwrap_err()
            .to_string(),
        "SYNTHETIC unexpected probe refusal"
    );
    #[cfg(not(windows))]
    assert_eq!(
        validated_presence(Err(io::Error::from_raw_os_error(5)), || Ok(()))
            .unwrap_err()
            .raw_os_error(),
        Some(5)
    );
}

#[cfg(windows)]
#[test]
fn delete_pending_probe_is_unknown_and_cannot_bypass_validation() {
    use std::cell::Cell;
    let called = Cell::new(false);
    let sample = validated_presence(Err(io::Error::from_raw_os_error(5)), || {
        called.set(true);
        Ok(())
    });
    assert!(
        called.get(),
        "An unknown metadata probe must still execute real validation"
    );
    assert_eq!(
        sample.unwrap(),
        None,
        "A deletion transition is not evidence of absence"
    );
    let error = validated_presence(Err(io::Error::from_raw_os_error(5)), || {
        Err(io::Error::from_raw_os_error(5))
    })
    .unwrap_err();
    assert_eq!(
        error.raw_os_error(),
        Some(5),
        "A persistent validation denial must still fail the test"
    );
    let error = validated_presence(Err(io::Error::from_raw_os_error(32)), || Ok(())).unwrap_err();
    assert_eq!(
        error.raw_os_error(),
        Some(32),
        "Unrelated probe errors must not be hidden"
    );
}

#[test]
fn wal_churn_and_competing_reviewers_preserve_committed_history() {
    let temp = tempfile::tempdir().unwrap();
    let original = temp.path().join("SYNTHETIC original.docx");
    fs::write(&original, ORIGINAL).unwrap();
    let paths = WorkspacePaths::under(temp.path().join("SYNTHETIC workspace"));
    let workspace = Workspace::open(&paths).unwrap();
    let document = workspace.register_document(&original).unwrap();
    let report = complyph_extract::extract(Format::Docx, ORIGINAL);
    assert_eq!(report.status, Status::Ready);
    let reading = workspace
        .save_extraction(&document, &document_snapshot(&original).unwrap(), report)
        .unwrap();
    let reading_id = workspace.document_history(document.id).unwrap().versions[0].readings[0].id;
    let review = workspace
        .save_review_for_reading(
            document.id,
            &reading,
            complyph_checks::review(&reading.report, &reading.sha256, Default::default()),
        )
        .unwrap();
    let rule_id = review.review.findings[0].rule_id.clone();
    let fingerprint = workspace
        .review_workflow(review.id)
        .unwrap()
        .review_fingerprint;
    let initial = workspace
        .append_review_action(
            review.id,
            &ReviewActionRequest {
                review_fingerprint: fingerprint.clone(),
                rule_id: Some(rule_id.clone()),
                expected_revision: 0,
                reviewer: "SYNTHETIC initial reviewer".into(),
                note: "SYNTHETIC initial acknowledgement".into(),
                status: Some(ReviewStatus::Acknowledged),
            },
        )
        .unwrap();
    let saved_review = serde_json::to_value(&review).unwrap();
    let saved_reading =
        serde_json::to_value(workspace.retained_reading(reading_id).unwrap()).unwrap();
    let initial_event = serde_json::to_value(&initial).unwrap();
    let mut expected_revision = initial.id;
    let mut expected_notes = vec![initial.note];
    drop(workspace);

    for round in 0..ROUNDS {
        let wal = sidecar(&paths.database, "-wal");
        let shm = sidecar(&paths.database, "-shm");
        let validating = Arc::new(AtomicBool::new(true));
        let present = Arc::new(AtomicUsize::new(0));
        let absent = Arc::new(AtomicUsize::new(0));
        let (winner, present_count, absent_count) = thread::scope(|scope| {
            // Unwinding must stop the validator before scope waits for it.
            let stop = StopOnDrop(validating.clone());
            let active = validating.clone();
            let observed_present = present.clone();
            let observed_absent = absent.clone();
            let database = &paths.database;
            let validator = scope.spawn(move || {
                let start = Instant::now();
                while active.load(Ordering::Acquire) {
                    assert!(
                        start.elapsed() < WAIT * 3,
                        "Sidecar validation exceeded its bound"
                    );
                    for suffix in ["-wal", "-shm", "-journal"] {
                        let path = sidecar(database, suffix);
                        let observation = validated_presence(path.try_exists(), || {
                            complyph_paths::validate_private_file(&path)
                        })
                        .unwrap_or_else(|error| panic!("Normal sidecar churn {suffix}: {error}"));
                        if suffix != "-journal" {
                            if observation == Some(true) {
                                observed_present.fetch_add(1, Ordering::Release);
                            } else if observation == Some(false) {
                                observed_absent.fetch_add(1, Ordering::Release);
                            }
                        }
                    }
                    thread::sleep(Duration::from_millis(1));
                }
            });
            wait_for(
                || absent.load(Ordering::Acquire) >= 2,
                "Validator never saw closed-workspace sidecars absent",
            );
            assert!(!wal.try_exists().unwrap() && !shm.try_exists().unwrap());

            let (ready, readiness) = mpsc::channel();
            let mut starts = Vec::new();
            let mut writes = Vec::new();
            let mut workers = Vec::new();
            for id in 0..WORKERS {
                let (open, opening) = mpsc::channel();
                let (write, writing) = mpsc::channel();
                starts.push(open);
                writes.push(write);
                let ready = ready.clone();
                let paths = &paths;
                let fingerprint = &fingerprint;
                let rule_id = &rule_id;
                workers.push(scope.spawn(move || {
                    opening
                        .recv_timeout(WAIT)
                        .expect("Workspace opener was not released");
                    let workspace = Workspace::open(paths).unwrap();
                    let view = workspace.review_workflow(review.id).unwrap();
                    assert_eq!(&view.review_fingerprint, fingerprint);
                    assert_eq!(
                        view.events
                            .iter()
                            .rfind(|event| event.rule_id.as_ref() == Some(rule_id))
                            .unwrap()
                            .id,
                        expected_revision
                    );
                    ready.send(id).unwrap();
                    writing
                        .recv_timeout(WAIT)
                        .expect("Reviewer write was not released");
                    match workspace.append_review_action(
                        review.id,
                        &ReviewActionRequest {
                            review_fingerprint: view.review_fingerprint,
                            rule_id: Some(rule_id.clone()),
                            expected_revision,
                            reviewer: format!("SYNTHETIC contender {id}"),
                            note: format!("SYNTHETIC round {round} contender {id}"),
                            status: None,
                        },
                    ) {
                        Ok(event) => Some(event),
                        Err(WorkspaceError::ReviewConflict) => None,
                        Err(error) => panic!("Unexpected concurrent write error: {error}"),
                    }
                }));
            }
            drop(ready);
            for start in starts {
                start.send(()).unwrap();
            }
            for _ in 0..WORKERS {
                readiness
                    .recv_timeout(WAIT)
                    .expect("Workspace/view did not open");
            }
            assert!(wal.try_exists().unwrap() && shm.try_exists().unwrap());
            wait_for(
                || present.load(Ordering::Acquire) >= 2,
                "Validator never saw live WAL/SHM sidecars",
            );
            let checkpoint = rusqlite::Connection::open(&paths.database).unwrap();
            checkpoint.busy_timeout(Duration::from_secs(1)).unwrap();
            for write in writes {
                write.send(()).unwrap();
            }
            // PASSIVE checkpoints may leave frames when a competing writer is
            // active. Neither a partial checkpoint nor a stale view loses data.
            for _ in 0..WORKERS {
                let (busy, frames, copied): (i64, i64, i64) = checkpoint
                    .query_row("PRAGMA wal_checkpoint(PASSIVE)", [], |row| {
                        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                    })
                    .unwrap();
                assert!((0..=1).contains(&busy));
                assert!(frames >= -1 && copied >= -1);
                if frames >= 0 && copied >= 0 {
                    assert!(copied <= frames);
                }
            }
            let winners: Vec<_> = workers
                .into_iter()
                .filter_map(|worker| worker.join().unwrap())
                .collect();
            assert_eq!(
                winners.len(),
                1,
                "Round {round}: stale reviewers overwrote each other"
            );
            drop(checkpoint);
            wait_for(
                || matches!(wal.try_exists(), Ok(false)) && matches!(shm.try_exists(), Ok(false)),
                "Last close did not remove the WAL/SHM sidecars",
            );
            let closed_at = absent.load(Ordering::Acquire);
            wait_for(
                || absent.load(Ordering::Acquire) >= closed_at + 2,
                "Validator never observed the next closed phase",
            );
            drop(stop);
            validator.join().unwrap();
            (
                winners.into_iter().next().unwrap(),
                present.load(Ordering::Acquire),
                absent.load(Ordering::Acquire),
            )
        });
        assert!(winner.id > expected_revision);
        expected_revision = winner.id;
        expected_notes.push(winner.note);
        let reopened = Workspace::open(&paths).unwrap();
        let view = reopened.review_workflow(review.id).unwrap();
        assert_eq!(view.review_fingerprint, fingerprint);
        assert_eq!(serde_json::to_value(&view.saved).unwrap(), saved_review);
        assert_eq!(
            serde_json::to_value(&view.events[0]).unwrap(),
            initial_event
        );
        assert_eq!(
            view.events
                .iter()
                .map(|event| &event.note)
                .collect::<Vec<_>>(),
            expected_notes.iter().collect::<Vec<_>>()
        );
        assert_eq!(view.status(&rule_id), ReviewStatus::Acknowledged);
        assert_eq!(
            serde_json::to_value(reopened.retained_reading(reading_id).unwrap()).unwrap(),
            saved_reading
        );
        assert_eq!(reopened.reviews().unwrap().len(), 1);
        let history = reopened.document_history(document.id).unwrap();
        assert_eq!(history.versions.len(), 1);
        assert_eq!(history.versions[0].readings.len(), 1);
        assert_eq!(fs::read(&original).unwrap(), ORIGINAL);
        let inspection = rusqlite::Connection::open_with_flags(
            &paths.database,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )
        .unwrap();
        assert_eq!(
            inspection
                .query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
                .unwrap(),
            "ok"
        );
        drop(inspection);
        drop(reopened);
        eprintln!(
            "Concurrent WAL/reviewer round {round} passed: one accepted note, three conflicts, live validations {present_count}, absent validations {absent_count}, intact history and integrity"
        );
    }
    eprintln!(
        "Concurrent WAL profile passed: {ROUNDS} close/reopen rounds, {WORKERS} contenders per round, 12 accepted notes and 36 explicit stale-view conflicts"
    );
}
