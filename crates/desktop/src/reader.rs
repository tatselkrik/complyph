//! Private reader orchestration. Only document bytes cross the child-process pipe.
//! The public catalog/updater never receives a document path, hash, or excerpt.

use complyph_core::{Document, SavedExtraction, Workspace, WorkspacePaths, document_snapshot};
use complyph_extract::{ENGINE, Format, OcrSettings, Report};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

pub type Cancel = Arc<AtomicBool>;

pub fn read_document(
    paths: &WorkspacePaths,
    document: &Document,
    force: bool,
    cancel: &AtomicBool,
) -> Result<SavedExtraction, String> {
    read_document_mode(paths, document, force, None, cancel)
}

pub fn read_document_ocr(
    paths: &WorkspacePaths,
    document: &Document,
    cancel: &AtomicBool,
) -> Result<SavedExtraction, String> {
    read_document_ocr_with_settings(paths, document, OcrSettings::default(), cancel)
}
pub fn read_document_ocr_with_settings(
    paths: &WorkspacePaths,
    document: &Document,
    settings: OcrSettings,
    cancel: &AtomicBool,
) -> Result<SavedExtraction, String> {
    if document.kind.format() != Format::Pdf {
        return Err("Local OCR currently accepts PDF documents.".into());
    }
    read_document_mode(paths, document, true, Some(settings), cancel)
}

fn read_document_mode(
    paths: &WorkspacePaths,
    document: &Document,
    force: bool,
    requested_settings: Option<OcrSettings>,
    cancel: &AtomicBool,
) -> Result<SavedExtraction, String> {
    check_cancel(cancel)?;
    let snapshot = document_snapshot(&document.path).map_err(|error| error.to_string())?;
    let workspace = Workspace::open(paths).map_err(|error| error.to_string())?;
    let cached = workspace
        .extraction(document.id)
        .map_err(|e| e.to_string())?;
    let settings = requested_settings.or_else(|| {
        if force {
            cached
                .as_ref()
                .and_then(|s| s.report.ocr.as_ref())
                .map(|o| {
                    o.processing
                        .as_ref()
                        .map(|p| p.settings.clone())
                        .unwrap_or_default()
                })
        } else {
            None
        }
    });
    if !force
        && let Some(cached) = cached
        && cached.sha256 == snapshot.sha256
        && (complyph_extract::reusable_text_cache(&cached.report)
            || complyph_extract::valid_ocr(&cached.report))
    {
        check_cancel(cancel)?;
        return Ok(cached);
    }
    let report = parse_snapshot(document, &snapshot, settings.as_ref(), cancel)?;
    workspace
        .save_extraction(document, &snapshot, report)
        .map_err(|error| error.to_string())
}

/// Interactive reads have no workspace handle, including OCR and retries.
/// Only an explicit action on the active reading can persist it.
pub fn read_once(
    document: &Document,
    settings: Option<OcrSettings>,
    cancel: &AtomicBool,
) -> Result<SavedExtraction, String> {
    check_cancel(cancel)?;
    if settings.is_some() && document.kind.format() != Format::Pdf {
        return Err("Local OCR currently accepts PDF documents.".into());
    }
    let snapshot = document_snapshot(&document.path).map_err(|e| e.to_string())?;
    let report = parse_snapshot(document, &snapshot, settings.as_ref(), cancel)?;
    Ok(SavedExtraction {
        sha256: snapshot.sha256,
        read_at: complyph_core::now(),
        report,
    })
}

fn parse_snapshot(
    document: &Document,
    snapshot: &complyph_core::DocumentSnapshot,
    settings: Option<&OcrSettings>,
    cancel: &AtomicBool,
) -> Result<Report, String> {
    let ocr = settings.is_some();
    check_cancel(cancel)?;
    let report = if ocr {
        run_worker_with_settings(Format::Pdf, snapshot.bytes.clone(), cancel, settings)?
    } else {
        run_worker(document.kind.format(), snapshot.bytes.clone(), cancel)?
    };
    if ocr && !complyph_extract::valid_ocr(&report) {
        return Err(report.summary.clone());
    }
    check_cancel(cancel)?;
    let current = document_snapshot(&document.path).map_err(|error| error.to_string())?;
    if current.sha256 != snapshot.sha256 {
        return Err("The document changed during reading. Save it and choose Read again.".into());
    }
    check_cancel(cancel)?;
    Ok(report)
}

fn check_cancel(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        Err("Reading cancelled. The original is unchanged.".into())
    } else {
        Ok(())
    }
}

pub(crate) fn run_worker(
    format: Format,
    bytes: Vec<u8>,
    cancel: &AtomicBool,
) -> Result<Report, String> {
    run_worker_with_settings(format, bytes, cancel, None)
}
/// Public-reference candidate OCR retains its explicit, local default action.
pub(crate) fn run_worker_mode(
    format: Format,
    bytes: Vec<u8>,
    cancel: &AtomicBool,
    ocr: bool,
) -> Result<Report, String> {
    let settings = ocr.then(OcrSettings::default);
    run_worker_with_settings(format, bytes, cancel, settings.as_ref())
}
fn run_worker_with_settings(
    format: Format,
    bytes: Vec<u8>,
    cancel: &AtomicBool,
    settings: Option<&OcrSettings>,
) -> Result<Report, String> {
    let ocr = settings.is_some();
    let name = if cfg!(windows) {
        "complyph-reader.exe"
    } else {
        "complyph-reader"
    };
    let executable = std::env::current_exe()
        .map_err(|_| "The reader helper could not be located.")?
        .with_file_name(name);
    #[cfg(debug_assertions)]
    let executable = if executable.is_file() {
        executable
    } else {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/debug")
            .join(name)
    };
    let report = complyph_reader::read(&executable, format, settings.cloned(), bytes, cancel)?;
    if (report.engine != ENGINE
        && !(ocr
            && report.engine == complyph_extract::OCR_ENGINE
            && complyph_extract::valid_ocr(&report)
            && report
                .ocr
                .as_ref()
                .and_then(|o| o.processing.as_ref())
                .is_some_and(|p| Some(&p.settings) == settings)))
        || report.format != format
        || report.units.len() > complyph_extract::MAX_UNITS
        || report.text_bytes() > complyph_extract::MAX_TEXT_BYTES
    {
        return Err("The local reader returned an unsupported result.".into());
    }
    Ok(report)
}
