//! Real confined workers, synthetic inputs and disposable private histories only.
#[path = "support/hostile.rs"]
mod hostile;
use complyph_core::{
    ReviewActionRequest, ReviewStatus, Workspace, WorkspacePaths, document_snapshot,
};
use complyph_extract::{Format, Report, Status};
use sha2::{Digest, Sha256};
use std::{fs, io::ErrorKind, net::TcpListener, path::Path, sync::atomic::AtomicBool};

const CANARY: &[u8] = b"SYNTHETIC PRIVATE SENTINEL MUST NEVER APPEAR IN READER OUTPUT";
fn helper() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_complyph-reader"))
}
fn read(format: Format, bytes: Vec<u8>) -> Result<Report, String> {
    complyph_reader::read(helper(), format, None, bytes, &AtomicBool::new(false))
}
fn bounded(report: &Report) {
    assert!(report.text_bytes() <= complyph_extract::MAX_TEXT_BYTES);
    assert!(report.units.len() <= complyph_extract::MAX_UNITS);
    assert!(
        serde_json::to_vec(report).unwrap().len() <= complyph_extract::MAX_REPORT_BYTES as usize
    );
    assert!(
        !serde_json::to_string(report)
            .unwrap()
            .contains(std::str::from_utf8(CANARY).unwrap())
    );
}
fn workflow_snapshot(workspace: &Workspace, id: i64) -> serde_json::Value {
    let mut value = serde_json::to_value(workspace.review_workflow(id).unwrap()).unwrap();
    // This is the time of opening the view, not a retained reviewer timestamp.
    value.as_object_mut().unwrap().remove("captured_at");
    value
}
#[test]
fn hostile_inputs_remain_confined_and_saved_reviews_survive_recovery() {
    let temp = tempfile::tempdir().unwrap();
    let protected = temp.path().join("protected");
    complyph_paths::secure_directory(&protected).unwrap();
    let sentinel = protected.join("SYNTHETIC private sentinel.txt");
    fs::write(&sentinel, CANARY).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let network_uri = format!(
        "http://{}/SYNTHETIC-NEVER-FETCH",
        listener.local_addr().unwrap()
    );
    let path = sentinel
        .to_str()
        .unwrap()
        .replace('\\', "/")
        .replace(' ', "%20");
    let file_uri = format!(
        "file://{}{path}",
        if path.starts_with('/') { "" } else { "/" }
    );
    let cases = hostile::cases(&file_uri, &network_uri);
    for format in [Format::Docx, Format::Pdf] {
        let paths = WorkspacePaths::under(protected.join(format!("{format:?}")));
        let workspace = Workspace::open(&paths).unwrap();
        let original = protected.join(if format == Format::Docx {
            "SYNTHETIC Policy.docx"
        } else {
            "SYNTHETIC Policy.pdf"
        });
        let good = if format == Format::Docx {
            hostile::docx(&hostile::xml(hostile::PUBLIC_TEXT))
        } else {
            hostile::valid_pdf()
        };
        fs::write(&original, &good).unwrap();
        let document = workspace.register_document(&original).unwrap();
        let report = read(format, good.clone()).unwrap();
        assert_eq!(report.status, Status::Ready);
        let retained = workspace
            .save_extraction(&document, &document_snapshot(&original).unwrap(), report)
            .unwrap();
        let reading_id =
            workspace.document_history(document.id).unwrap().versions[0].readings[0].id;
        let review = workspace
            .save_review_for_reading(
                document.id,
                &retained,
                complyph_checks::review(&retained.report, &retained.sha256, Default::default()),
            )
            .unwrap();
        let rule_id = review.review.findings[0].rule_id.clone();
        let workflow = workspace.review_workflow(review.id).unwrap();
        workspace
            .append_review_action(
                review.id,
                &ReviewActionRequest {
                    review_fingerprint: workflow.review_fingerprint,
                    rule_id: Some(rule_id.clone()),
                    expected_revision: 0,
                    reviewer: "SYNTHETIC reviewer".into(),
                    note: "SYNTHETIC acknowledged finding before parser failures".into(),
                    status: Some(ReviewStatus::Acknowledged),
                },
            )
            .unwrap();
        let saved_history = workflow_snapshot(&workspace, review.id);
        let saved_reading =
            serde_json::to_value(workspace.retained_reading(reading_id).unwrap()).unwrap();
        for case in cases.iter().filter(|c| c.format == format) {
            fs::write(&original, &case.bytes).unwrap();
            let snapshot = document_snapshot(&original).unwrap();
            let report = read(format, snapshot.bytes.clone())
                .unwrap_or_else(|e| panic!("{}: {e}", case.name));
            assert_eq!(
                report.status, case.expected,
                "{}: {}",
                case.name, report.summary
            );
            bounded(&report);
            if case.expected != Status::Ready {
                assert!(
                    report.units.is_empty(),
                    "{} returned partial text",
                    case.name
                );
            }
            assert_eq!(
                fs::read(&original).unwrap(),
                case.bytes,
                "{} modified its input",
                case.name
            );
            workspace
                .save_extraction(&document, &snapshot, report)
                .unwrap();
            assert_eq!(
                workflow_snapshot(&workspace, review.id),
                saved_history,
                "{} changed reviewer history",
                case.name
            );
            assert_eq!(
                serde_json::to_value(workspace.retained_reading(reading_id).unwrap()).unwrap(),
                saved_reading,
                "{} changed the retained reading",
                case.name
            );
            assert_eq!(workspace.reviews().unwrap().len(), 1);
            assert_eq!(fs::read(&sentinel).unwrap(), CANARY);
            assert_eq!(
                listener.accept().unwrap_err().kind(),
                ErrorKind::WouldBlock,
                "{} connected to a synthetic external resource",
                case.name
            );
            // A new real worker must still process the repaired original after every failure.
            fs::write(&original, &good).unwrap();
            let recovered = read(format, good.clone()).unwrap();
            assert_eq!(
                recovered.status,
                Status::Ready,
                "{} prevented recovery",
                case.name
            );
            assert!(
                recovered
                    .units
                    .iter()
                    .any(|u| u.text.contains(hostile::PUBLIC_TEXT))
            );
            workspace
                .save_extraction(&document, &document_snapshot(&original).unwrap(), recovered)
                .unwrap();
            eprintln!("Hostile input/recovery passed: {}", case.name);
        }
        drop(workspace);
        let reopened = Workspace::open(&paths).unwrap();
        assert_eq!(workflow_snapshot(&reopened, review.id), saved_history);
        assert_eq!(
            reopened
                .review_workflow(review.id)
                .unwrap()
                .status(&rule_id),
            ReviewStatus::Acknowledged
        );
        assert_eq!(
            serde_json::to_value(reopened.retained_reading(reading_id).unwrap()).unwrap(),
            saved_reading
        );
        assert_eq!(fs::read(original).unwrap(), good);
    }
}
#[test]
fn deterministic_truncations_and_mutations_do_not_poison_the_next_worker() {
    for (format, seed) in [
        (
            Format::Docx,
            hostile::docx(&hostile::xml(hostile::PUBLIC_TEXT)),
        ),
        (Format::Pdf, hostile::valid_pdf()),
    ] {
        let before = Sha256::digest(&seed);
        for index in 0..12 {
            let mut bytes = seed.clone();
            if index < 6 {
                bytes.truncate([0, 1, 4, 12, seed.len() / 2, seed.len() - 1][index]);
            } else {
                let position = (index * 97) % bytes.len();
                bytes[position] ^= 0xa5;
            }
            match read(format, bytes) {
                Ok(report) => bounded(&report),
                Err(error) => assert!(
                    error.contains("stopped safely")
                        || error.contains("invalid or oversized result")
                        || error.contains("time limit")
                        || error.contains("uses content the isolated reader could not process"),
                    "Unexpected broker failure for {format:?}/{index}: {error}"
                ),
            }
            let recovered = read(format, seed.clone()).unwrap();
            assert_eq!(
                recovered.status,
                Status::Ready,
                "{format:?}/{index} prevented recovery"
            );
            assert_eq!(Sha256::digest(&seed), before);
        }
    }
}
#[test]
fn oversized_input_is_refused_before_an_executable_is_started() {
    let error = complyph_reader::read(
        Path::new("SYNTHETIC-HELPER-MUST-NOT-START"),
        Format::Pdf,
        None,
        vec![0; complyph_extract::MAX_INPUT_BYTES + 1],
        &AtomicBool::new(false),
    )
    .unwrap_err();
    assert!(error.contains("32 MiB"), "{error}");
}
#[test]
fn native_ocr_rejects_bad_containers_and_page_overflow_then_recovers() {
    if !cfg!(windows) && std::env::var_os("COMPLYPH_OCR_DIR").is_none() {
        assert_ne!(
            std::env::var("COMPLYPH_REQUIRE_READER_OCR").as_deref(),
            Ok("1")
        );
        return;
    }
    for (bytes, expected) in [
        (
            b"%PDF-1.7\nSYNTHETIC incomplete".to_vec(),
            Status::Unreadable,
        ),
        (hostile::pdf(b"", 21, false, None), Status::LimitExceeded),
    ] {
        let report = complyph_reader::read(
            helper(),
            Format::Pdf,
            Some(Default::default()),
            bytes,
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(report.status, expected);
        assert!(report.units.is_empty());
        bounded(&report);
    }
    let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/Synthetic scan.pdf");
    let bytes = fs::read(sample).unwrap();
    let report = complyph_reader::read(
        helper(),
        Format::Pdf,
        Some(Default::default()),
        bytes,
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(report.status, Status::Ready);
    assert!(report.ocr.is_some());
    bounded(&report);
}
