//! Unconfined synthetic workers exercise real broker framing and Windows job
//! cleanup. Simulated readiness is deliberately NOT evidence of LPAC isolation.
use super::*;
use crate::protocol::{self, Handshake, Ready, Reply, Stage};
use complyph_core::{
    ReviewActionRequest, ReviewStatus, Workspace, WorkspacePaths, document_snapshot,
};
use complyph_extract::{Format, Report, Status};
use std::{
    io::{self, Write},
    os::windows::{io::AsHandle, process::CommandExt},
    process::{Child, Command, Stdio},
    sync::{Arc, atomic::AtomicUsize},
};

struct Fixture {
    directory: tempfile::TempDir,
    executable: PathBuf,
    report: Report,
}
impl Fixture {
    fn new() -> Self {
        let directory = tempfile::Builder::new()
            .prefix("ComplyPH-SYNTHETIC-faults-")
            .tempdir()
            .unwrap();
        let executable = directory.path().join("synthetic-fault-worker.exe");
        let result = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
            .args([
                "--edition=2024",
                "--crate-name=complyph_protocol_fault_worker",
                "-Dwarnings",
            ])
            .arg(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("tests/support/protocol_fault_worker.rs"),
            )
            .arg("-o")
            .arg(&executable)
            .output()
            .expect("Compile the std-only test actor with the pinned Rust toolchain");
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let report = complyph_extract::extract(Format::Docx, ORIGINAL);
        assert_eq!(report.status, Status::Ready);
        Self {
            directory,
            executable,
            report,
        }
    }
    fn start(&self, name: &str, mode: &str, header: &[u8]) -> Actor {
        let directory = self.directory.path().join(name);
        fs::create_dir(&directory).unwrap();
        let header_path = directory.join("header.frame");
        let reply_path = directory.join("reply.frame");
        let oversized_path = directory.join("oversized.frame");
        let marker = directory.join("received.marker");
        fs::write(&header_path, header).unwrap();
        let reply = if mode == "reader_failed" {
            Reply::Failed {
                message: "SYNTHETIC reader refusal".into(),
            }
        } else {
            Reply::Read {
                report: Box::new(self.report.clone()),
            }
        };
        fs::write(
            &reply_path,
            if mode == "invalid_reply" {
                frame(
                    &serde_json::json!({"type":"unknown_synthetic_reply"}),
                    protocol::MAX_REPLY,
                )
            } else {
                frame(&reply, protocol::MAX_REPLY)
            },
        )
        .unwrap();
        fs::write(
            &oversized_path,
            ((protocol::MAX_REPLY + 1) as u32).to_le_bytes(),
        )
        .unwrap();
        let mut child = Command::new(&self.executable)
            .arg(mode)
            .arg(header_path)
            .arg(reply_path)
            .arg(oversized_path)
            .arg(&marker)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .unwrap();
        let process = child.as_handle().try_clone_to_owned().unwrap();
        let job = job(false, 1).unwrap();
        // The actor blocks on the public bootstrap, so assignment precedes all
        // simulated readiness, document processing and fault injection.
        if unsafe { AssignProcessToJobObject(job.as_raw_handle(), process.as_raw_handle()) } == 0 {
            let reason = error("assign the synthetic actor to its job");
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("{reason}");
        }
        let written = Arc::new(AtomicUsize::new(0));
        Actor {
            process: Some(Process {
                input: Some(Box::new(CountedInput {
                    input: child.stdin.take().unwrap(),
                    written: written.clone(),
                })),
                output: Some(Box::new(child.stdout.take().unwrap())),
                control: Box::new(WorkerControl { process, job }),
            }),
            child,
            marker,
            written,
        }
    }
    fn recover(&self, name: &str, payload: &[u8]) -> Report {
        let mut actor = self.start(&format!("recovery-{name}"), "healthy", &readiness());
        let result = actor
            .exchange(payload.to_vec(), None, Duration::from_secs(5))
            .unwrap();
        actor.assert_finished();
        assert_eq!(
            fs::read(actor.marker.with_extension("input")).unwrap(),
            payload
        );
        assert_eq!(actor.written.load(Ordering::Acquire), payload.len() + 5);
        let Reply::Read { report } = result else {
            panic!("Expected complete synthetic reading")
        };
        assert_eq!(*report, self.report);
        *report
    }
}
struct CountedInput<W> {
    input: W,
    written: Arc<AtomicUsize>,
}
impl<W: Write> Write for CountedInput<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let count = self.input.write(bytes)?;
        self.written.fetch_add(count, Ordering::Release);
        Ok(count)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.input.flush()
    }
}
struct Actor {
    process: Option<Process>,
    child: Child,
    marker: PathBuf,
    written: Arc<AtomicUsize>,
}
enum CancelAt {
    Bootstrap,
    CompleteInput,
    BlockedInput,
}
impl Actor {
    fn exchange(
        &mut self,
        payload: Vec<u8>,
        cancel_at: Option<CancelAt>,
        timeout: Duration,
    ) -> Result<Reply, String> {
        let cancel = Arc::new(AtomicBool::new(false));
        let setter = cancel_at.map(|boundary| {
            let started = self.marker.with_extension("started");
            let complete = self.marker.clone();
            let written = self.written.clone();
            let cancel = cancel.clone();
            std::thread::spawn(move || {
                let start = Instant::now();
                let reached = || match boundary {
                    CancelAt::Bootstrap => started.exists(),
                    CancelAt::CompleteInput => complete.exists(),
                    // Bootstrap and length are written separately. A complete
                    // 1 MiB payload cannot fit the actor's unread stdin pipe.
                    CancelAt::BlockedInput => written.load(Ordering::Acquire) >= 5,
                };
                while !reached() && start.elapsed() < Duration::from_secs(5) {
                    std::thread::sleep(Duration::from_millis(5));
                }
                assert!(
                    reached(),
                    "Synthetic worker never reached cancellation boundary"
                );
                cancel.store(true, Ordering::Release);
            })
        });
        let start = Instant::now();
        let result = crate::exchange(
            self.process.take().unwrap(),
            payload,
            &cancel,
            timeout,
            false,
        );
        if let Some(setter) = setter {
            setter.join().unwrap();
        }
        assert!(
            start.elapsed() < timeout + Duration::from_secs(3),
            "Broker did not finish within its bounded cleanup allowance"
        );
        result
    }
    fn assert_finished(&mut self) {
        assert!(
            self.child.try_wait().unwrap().is_some(),
            "Worker survived broker cleanup"
        );
    }
}
impl Drop for Actor {
    fn drop(&mut self) {
        // Also cover assertion failures without leaving a fixture process behind.
        drop(self.process.take());
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}
fn frame(value: &impl serde::Serialize, max: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    protocol::write_json(value, max, &mut bytes).unwrap();
    bytes
}
fn proof() -> Ready {
    Ready {
        profile: protocol::PROFILE.into(),
        version: env!("CARGO_PKG_VERSION").into(),
        mechanism: "windows_lpac_no_capabilities".into(),
        private_read_denied: true,
        private_write_denied: true,
        file_creation_denied: true,
        tcp_denied: true,
        udp_denied: true,
        network_probe: "windows_socket_permission_denied".into(),
        child_process_denied: true,
        ocr_prepared: false,
        additional_landlock: false,
        parent_impersonation_denied: true,
        lpac_all_packages_denied: true,
        private_desktop_verified: true,
    }
}
fn readiness() -> Vec<u8> {
    frame(&Handshake::Ready { proof: proof() }, protocol::MAX_READY)
}
const ORIGINAL: &[u8] = include_bytes!("../../../../examples/Synthetic labour issues.docx");

#[test]
fn invalid_readiness_never_receives_document_bytes_and_fresh_workers_recover() {
    let fixture = Fixture::new();
    let mut denied = proof();
    denied.private_read_denied = false;
    let mut old = proof();
    old.version = "0.0.0".into();
    let stage = frame(
        &Handshake::Stage {
            stage: Stage::Token,
        },
        protocol::MAX_READY,
    );
    let cases = [
        (
            "denied",
            "pre_ready_invalid",
            frame(&Handshake::Ready { proof: denied }, protocol::MAX_READY),
        ),
        (
            "version",
            "pre_ready_invalid",
            frame(&Handshake::Ready { proof: old }, protocol::MAX_READY),
        ),
        (
            "stage",
            "pre_ready_invalid",
            [stage.clone(), stage].concat(),
        ),
        (
            "unknown",
            "pre_ready_invalid",
            frame(
                &serde_json::json!({"type":"ready","unexpected":true}),
                protocol::MAX_READY,
            ),
        ),
        (
            "oversized",
            "pre_ready_invalid",
            ((protocol::MAX_READY + 1) as u32).to_le_bytes().to_vec(),
        ),
        ("exit", "pre_ready_exit", vec![]),
        ("timeout", "pre_ready_timeout", vec![]),
        ("cancel", "pre_ready_cancel", vec![]),
    ];
    let payload = b"SYNTHETIC DOCUMENT MUST NOT BE SENT";
    for (name, mode, header) in cases {
        let mut actor = fixture.start(name, mode, &header);
        let error = actor
            .exchange(
                payload.to_vec(),
                (mode == "pre_ready_cancel").then_some(CancelAt::Bootstrap),
                Duration::from_secs(2),
            )
            .unwrap_err();
        assert!(!error.contains(std::str::from_utf8(payload).unwrap()));
        if mode == "pre_ready_timeout" {
            assert!(error.contains("startup deadline"), "{error}");
        }
        if mode == "pre_ready_cancel" {
            assert!(error.contains("cancelled"), "{error}");
        }
        if mode == "pre_ready_exit" {
            assert!(error.contains("0x00000046"), "{error}");
        }
        actor.assert_finished();
        assert_eq!(
            actor.written.load(Ordering::Acquire),
            1,
            "{name}: private length/content sent before readiness"
        );
        assert!(!actor.marker.exists());
        fixture.recover(name, payload);
        eprintln!("Windows synthetic pre-readiness fault/recovery passed: {name}");
    }
}

fn workflow(workspace: &Workspace, review: i64) -> serde_json::Value {
    let mut value = serde_json::to_value(workspace.review_workflow(review).unwrap()).unwrap();
    value.as_object_mut().unwrap().remove("captured_at");
    value
}

#[test]
fn post_readiness_faults_preserve_saved_reviews_and_recover() {
    let fixture = Fixture::new();
    let original = fixture.directory.path().join("SYNTHETIC original.docx");
    fs::write(&original, ORIGINAL).unwrap();
    let paths = WorkspacePaths::under(fixture.directory.path().join("SYNTHETIC workspace"));
    let workspace = Workspace::open(&paths).unwrap();
    let document = workspace.register_document(&original).unwrap();
    let retained = workspace
        .save_extraction(
            &document,
            &document_snapshot(&original).unwrap(),
            fixture.report.clone(),
        )
        .unwrap();
    let reading = workspace.document_history(document.id).unwrap().versions[0].readings[0].id;
    let review = workspace
        .save_review_for_reading(
            document.id,
            &retained,
            complyph_checks::review(&retained.report, &retained.sha256, Default::default()),
        )
        .unwrap();
    assert!(!review.review.findings.is_empty());
    let view = workspace.review_workflow(review.id).unwrap();
    workspace
        .append_review_action(
            review.id,
            &ReviewActionRequest {
                review_fingerprint: view.review_fingerprint,
                rule_id: Some(review.review.findings[0].rule_id.clone()),
                expected_revision: 0,
                reviewer: "SYNTHETIC reviewer".into(),
                note: "SYNTHETIC retained note before forced worker faults".into(),
                status: Some(ReviewStatus::Acknowledged),
            },
        )
        .unwrap();
    let saved_workflow = workflow(&workspace, review.id);
    let saved_reading = serde_json::to_value(workspace.retained_reading(reading).unwrap()).unwrap();
    for mode in [
        "exit",
        "terminated",
        "panic",
        "empty",
        "truncated",
        "oversized",
        "trailing",
        "invalid_reply",
        "reader_failed",
        "reply_nonzero",
        "reply_hang",
        "stall_timeout",
        "stall_cancel",
        "blocked_input_timeout",
        "blocked_input_cancel",
    ] {
        let mut actor = fixture.start(mode, mode, &readiness());
        let blocked = mode.starts_with("blocked_input_");
        let payload = if blocked {
            vec![b'S'; 1024 * 1024]
        } else {
            ORIGINAL.to_vec()
        };
        let cancel_at = match mode {
            "blocked_input_cancel" => Some(CancelAt::BlockedInput),
            "stall_cancel" => Some(CancelAt::CompleteInput),
            _ => None,
        };
        let error = actor
            .exchange(payload.clone(), cancel_at, Duration::from_secs(2))
            .unwrap_err();
        actor.assert_finished();
        let code = actor.child.try_wait().unwrap().unwrap().code().unwrap() as u32;
        match mode {
            "exit" => assert_eq!(code, 70),
            "terminated" => assert_eq!(code, 0xdead0001),
            "panic" => assert_eq!(code, 101),
            "empty" => assert_eq!(code, 0),
            "reply_nonzero" => assert_eq!(code, 73),
            _ => {}
        }
        if mode.ends_with("cancel") {
            assert!(error.contains("cancelled"), "{mode}: {error}");
        }
        if mode.ends_with("timeout") || mode == "reply_hang" {
            assert!(error.contains("time limit"), "{mode}: {error}");
        }
        if mode == "reply_nonzero" {
            assert!(error.contains("0x00000049"), "{error}");
        }
        if mode == "reader_failed" {
            assert_eq!(error, "SYNTHETIC reader refusal");
        }
        if blocked {
            assert!(
                actor.written.load(Ordering::Acquire) < payload.len() + 5,
                "Pipe writer was not blocked"
            );
            assert!(!actor.marker.exists());
        } else {
            assert_eq!(
                fs::read(actor.marker.with_extension("input")).unwrap(),
                payload,
                "{mode}"
            );
            assert_eq!(actor.written.load(Ordering::Acquire), payload.len() + 5);
        }
        assert_eq!(workflow(&workspace, review.id), saved_workflow, "{mode}");
        assert_eq!(
            serde_json::to_value(workspace.retained_reading(reading).unwrap()).unwrap(),
            saved_reading,
            "{mode}"
        );
        let report = fixture.recover(mode, ORIGINAL);
        workspace
            .save_extraction(&document, &document_snapshot(&original).unwrap(), report)
            .unwrap();
        assert_eq!(fs::read(&original).unwrap(), ORIGINAL);
        assert_eq!(workspace.reviews().unwrap().len(), 1);
        eprintln!("Windows synthetic post-readiness fault/recovery passed: {mode}");
    }
    drop(workspace);
    let reopened = Workspace::open(&paths).unwrap();
    assert_eq!(workflow(&reopened, review.id), saved_workflow);
    assert_eq!(
        serde_json::to_value(reopened.retained_reading(reading).unwrap()).unwrap(),
        saved_reading
    );
    assert_eq!(reopened.reviews().unwrap().len(), 1);
}

#[test]
fn dropping_an_unstarted_exchange_terminates_the_job_worker() {
    let fixture = Fixture::new();
    let mut actor = fixture.start("dropped", "pre_ready_timeout", &[]);
    drop(actor.process.take());
    actor.assert_finished();
    assert_eq!(actor.written.load(Ordering::Acquire), 0);
    fixture.recover("dropped", b"SYNTHETIC recovery after dropped process");
}
