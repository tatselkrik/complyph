//! Actual helper boundaries using fictional files and documents only.
use complyph_extract::{Format, Status};
use std::{
    fs,
    path::Path,
    process::Command,
    sync::{Mutex, MutexGuard, atomic::AtomicBool},
};

fn scenario_lock() -> MutexGuard<'static, ()> {
    // These scenarios share the Windows per-user profile queue. Isolate their
    // workloads; the four-way thread/process probes inside each stay concurrent.
    static SCENARIO: Mutex<()> = Mutex::new(());
    SCENARIO
        .lock()
        .expect("A reader isolation scenario panicked")
}
fn helper() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_complyph-reader"))
}
fn examples() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}
#[test]
fn canaries_are_denied_and_selectable_text_matches_the_pure_reader() {
    let _scenario = scenario_lock();
    let temp = tempfile::tempdir().unwrap();
    let protected = temp.path().join("protected");
    complyph_paths::secure_directory(&protected).unwrap();
    let files = [
        "workspace.sqlite3",
        "catalog.sqlite3",
        "Fictional original.docx",
        "connections.bin",
    ]
    .map(|name| protected.join(name));
    for file in &files {
        fs::write(file, b"SYNTHETIC PRIVATE DENIAL CANARY").unwrap();
    }
    let proof =
        complyph_reader::probe(helper(), files.to_vec(), false, &AtomicBool::new(false)).unwrap();
    assert!(proof.all_files_denied);
    assert_eq!(proof.files_tested, 4);
    assert!(proof.proof.valid(false));
    for (name, format) in [
        ("Synthetic employment.pdf", Format::Pdf),
        ("Synthetic workplace policy.docx", Format::Docx),
    ] {
        let bytes = fs::read(examples().join(name)).unwrap();
        let expected = complyph_extract::extract(format, &bytes);
        let report = complyph_reader::read(
            helper(),
            format,
            None,
            bytes.clone(),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(report.status, Status::Ready, "{name}: {}", report.summary);
        assert_eq!(
            serde_json::to_value(&report).unwrap(),
            serde_json::to_value(&expected).unwrap(),
            "{name}"
        );
        assert_eq!(fs::read(examples().join(name)).unwrap(), bytes);
    }
    for file in files {
        assert_eq!(fs::read(file).unwrap(), b"SYNTHETIC PRIVATE DENIAL CANARY");
    }
}
#[test]
fn confined_ocr_uses_prepared_code_and_model_and_preserves_originals() {
    let _scenario = scenario_lock();
    if !cfg!(windows) && std::env::var_os("COMPLYPH_OCR_DIR").is_none() {
        assert_ne!(
            std::env::var("COMPLYPH_REQUIRE_READER_OCR").as_deref(),
            Ok("1"),
            "The release runner must prepare its public OCR runtime."
        );
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    let protected = temp.path().join("protected");
    complyph_paths::secure_directory(&protected).unwrap();
    let file = protected.join("Fictional private.docx");
    fs::write(&file, b"SYNTHETIC ONLY").unwrap();
    let proof =
        complyph_reader::probe(helper(), vec![file], true, &AtomicBool::new(false)).unwrap();
    assert!(proof.proof.valid(true));
    let expected: serde_json::Value =
        serde_json::from_slice(&fs::read(examples().join("expected-ocr.json")).unwrap()).unwrap();
    for (name, case) in expected.as_object().unwrap() {
        let bytes = fs::read(examples().join(name)).unwrap();
        let report = complyph_reader::read(
            helper(),
            Format::Pdf,
            Some(Default::default()),
            bytes.clone(),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(report.status, Status::Ready, "{name}: {}", report.summary);
        assert_eq!(
            report.ocr.as_ref().unwrap().renderer,
            complyph_ocr::RENDERER
        );
        let text = report
            .units
            .iter()
            .map(|u| u.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        for term in case["contains"].as_array().unwrap() {
            assert!(
                text.contains(term.as_str().unwrap()),
                "{name}: missing {term}: {text}"
            );
        }
        assert_eq!(fs::read(examples().join(name)).unwrap(), bytes);
    }
}

#[cfg(windows)]
#[test]
fn concurrent_readers_keep_public_runtimes_and_denials_isolated() {
    let _scenario = scenario_lock();
    let temp = tempfile::tempdir().unwrap();
    let protected = temp.path().join("protected");
    complyph_paths::secure_directory(&protected).unwrap();
    let files = ["workspace.sqlite3", "Fictional original.docx"].map(|name| protected.join(name));
    for file in &files {
        fs::write(file, b"SYNTHETIC CONCURRENT READER CANARY").unwrap();
    }
    // Every launch must succeed and prove the same denials. This deliberately
    // overlaps public-runtime preparation and per-container creation/cleanup;
    // it never retries a failed launch or sends an actual private document.
    for round in 0..3 {
        let barrier = std::sync::Barrier::new(4);
        std::thread::scope(|scope| {
            let handles: Vec<_> = (0..4)
                .map(|index| {
                    let barrier = &barrier;
                    let files = &files;
                    scope.spawn(move || {
                        let ocr = index % 2 != 0;
                        barrier.wait();
                        let proof = complyph_reader::probe(
                            helper(),
                            files.to_vec(),
                            ocr,
                            &AtomicBool::new(false),
                        )
                        .unwrap_or_else(|error| {
                            panic!(
                                "Concurrent reader round {round}, index {index}, OCR {ocr}: {error}"
                            )
                        });
                        assert!(proof.all_files_denied && proof.proof.valid(ocr));
                        assert_eq!(proof.files_tested, files.len());
                    })
                })
                .collect();
            for handle in handles {
                handle.join().unwrap();
            }
        });
    }
    for file in &files {
        assert_eq!(
            fs::read(file).unwrap(),
            b"SYNTHETIC CONCURRENT READER CANARY"
        );
    }
    assert_eq!(fs::read_dir(protected).unwrap().count(), files.len());
}

#[cfg(windows)]
#[test]
fn separate_broker_processes_coordinate_profiles_and_preserve_denials() {
    let _scenario = scenario_lock();
    let temp = tempfile::tempdir().unwrap();
    let protected = temp.path().join("protected");
    complyph_paths::secure_directory(&protected).unwrap();
    let canary = protected.join("Fictional private.docx");
    fs::write(&canary, b"SYNTHETIC CROSS-PROCESS CANARY").unwrap();
    let barrier = std::sync::Barrier::new(4);
    std::thread::scope(|scope| {
        let mut callers = Vec::new();
        for index in 0..4 {
            let canary = &canary;
            let barrier = &barrier;
            callers.push(scope.spawn(move || {
                let mut command = Command::new(helper());
                command
                    .args(["--self-test-isolation", "--probe-file"])
                    .arg(canary);
                if index % 2 != 0 {
                    command.arg("--with-ocr");
                }
                barrier.wait();
                let output = command.output().unwrap();
                assert!(
                    output.status.success(),
                    "Separate broker {index}: {}",
                    String::from_utf8_lossy(&output.stderr)
                );
                let proof: complyph_reader::IsolationReport =
                    serde_json::from_slice(&output.stdout).unwrap();
                assert!(proof.all_files_denied && proof.proof.valid(index % 2 != 0));
            }));
        }
        for caller in callers {
            caller.join().unwrap();
        }
    });
    assert_eq!(
        fs::read(&canary).unwrap(),
        b"SYNTHETIC CROSS-PROCESS CANARY"
    );
    assert_eq!(fs::read_dir(protected).unwrap().count(), 1);
}
#[test]
fn missing_or_cancelled_helper_cannot_receive_document_bytes() {
    let _scenario = scenario_lock();
    let cancelled = AtomicBool::new(true);
    let missing = Path::new("this-reader-helper-does-not-exist");
    let error = complyph_reader::read(
        missing,
        Format::Docx,
        None,
        b"SYNTHETIC MUST NEVER BE SENT".to_vec(),
        &cancelled,
    )
    .unwrap_err();
    assert!(error.contains("cancelled"));
    assert!(
        complyph_reader::read(missing, Format::Docx, None, vec![], &AtomicBool::new(false))
            .is_err()
    );
}
#[test]
fn direct_worker_without_valid_broker_metadata_never_opens_a_workspace() {
    let _scenario = scenario_lock();
    let output = Command::new(helper())
        .args(["--worker", "{}"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let message: complyph_reader::protocol::Handshake = complyph_reader::protocol::read_json(
        complyph_reader::protocol::MAX_READY,
        &output.stdout[..],
    )
    .unwrap();
    assert!(matches!(
        message,
        complyph_reader::protocol::Handshake::Failed { .. }
    ));
}
