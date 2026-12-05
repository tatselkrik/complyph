//! Local memory-only PDF rendering/recognition. Call only inside the bounded worker.
//! No URL/path is passed to the renderer or recognizer: the input and model are bytes.
mod native;
mod raster;
use complyph_extract::{Format, Location, OcrInfo, OcrPage, OcrWord, Report, Status, TextUnit};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub const MAX_PAGES: usize = 20;
pub const MAX_SIDE: u32 = 2800;
pub const THRESHOLD: u16 = 8000;
pub const MODEL_SHA256: &str = "7d4322bd2a7749724879683fc3912cb542f19906c83bcc1a52132556427170b2";
pub const RENDERER: &str = "pdfium-8165";

#[cfg(windows)]
pub const WINDOWS_RUNTIME_FILES: &[&str] = &[
    "gif.dll",
    "leptonica-1.87.0.dll",
    "liblzma.dll",
    "libpng16.dll",
    "libsharpyuv.dll",
    "libwebp.dll",
    "libwebpdecoder.dll",
    "libwebpdemux.dll",
    "libwebpmux.dll",
    "libz.dll",
    "openjp2.dll",
    "pdfium.dll",
    "tesseract.dll",
    "tiff.dll",
    "eng.traineddata",
];

pub fn runtime_directory() -> Result<PathBuf, String> {
    // Developer override is a local directory, never a URL or document-derived value.
    #[cfg(debug_assertions)]
    if let Some(path) = std::env::var_os("COMPLYPH_OCR_DIR") {
        return Ok(PathBuf::from(path));
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.join("OCR")))
        .ok_or_else(|| {
            "The bundled OCR folder could not be located. Reinstall the complete app.".into()
        })
}

/// Trusted code/model prepared before the worker receives any document input.
pub struct Runtime {
    native: native::Runtime,
    model: Vec<u8>,
}
impl Runtime {
    pub fn prepare(directory: &Path) -> Result<Self, String> {
        use std::io::Read;
        let mut model = Vec::new();
        std::fs::File::open(directory.join("eng.traineddata"))
            .map_err(|_| "The bundled English OCR data is missing. Reinstall the complete app; no data is downloaded automatically.")?
            .take(16 * 1024 * 1024 + 1).read_to_end(&mut model)
            .map_err(|_| "The bundled OCR model could not be read.")?;
        if model.len() > 16 * 1024 * 1024 || format!("{:x}", Sha256::digest(&model)) != MODEL_SHA256
        {
            return Err(
                "The OCR model does not match the packaged version. Reinstall the complete app."
                    .into(),
            );
        }
        let native = native::Runtime::prepare(directory, &model)?;
        Ok(Self { native, model })
    }
    pub fn recognize(&mut self, bytes: &[u8], settings: &complyph_extract::OcrSettings) -> Report {
        recognize_prepared(bytes, self, settings)
    }
}
pub fn recognize(bytes: &[u8], directory: &Path) -> Report {
    recognize_with_settings(bytes, directory, &complyph_extract::OcrSettings::default())
}
pub fn recognize_with_settings(
    bytes: &[u8],
    directory: &Path,
    settings: &complyph_extract::OcrSettings,
) -> Report {
    match Runtime::prepare(directory) {
        Ok(mut runtime) => runtime.recognize(bytes, settings),
        Err(error) => Report::failure(Format::Pdf, Status::Unreadable, &error),
    }
}
fn recognize_prepared(
    bytes: &[u8],
    runtime: &mut Runtime,
    settings: &complyph_extract::OcrSettings,
) -> Report {
    // Rendering must remain available when a selectable-text font/parser is unsupported.
    // Preflight checks the container/encryption/page limit without decoding text.
    if bytes.len() > complyph_extract::MAX_INPUT_BYTES {
        return Report::failure(
            Format::Pdf,
            Status::LimitExceeded,
            "Choose a document of 32 MiB or less.",
        );
    }
    let Ok(document) = lopdf::Document::load_mem(bytes) else {
        return Report::failure(
            Format::Pdf,
            Status::Unreadable,
            "This PDF container could not be opened for local OCR.",
        );
    };
    if document.is_encrypted() {
        return Report::failure(
            Format::Pdf,
            Status::PasswordProtected,
            "Open a local copy without password protection. ComplyPH does not request or store passwords.",
        );
    }
    let count = document.get_pages().len();
    if count == 0 || count > MAX_PAGES {
        return Report::failure(
            Format::Pdf,
            Status::LimitExceeded,
            "Local OCR supports up to 20 PDF pages per run. Split a longer scanned document locally first.",
        );
    }
    let cautions = complyph_extract::pdf_content_cautions(&document);
    drop(document);
    let result = recognize_inner(bytes, runtime, settings);
    match result {
        Ok(mut report) => {
            report.warnings.extend(cautions);
            report
        }
        Err(message) => Report::failure(Format::Pdf, Status::Unreadable, &message),
    }
}
fn recognize_inner(
    bytes: &[u8],
    runtime: &mut Runtime,
    settings: &complyph_extract::OcrSettings,
) -> Result<Report, String> {
    let mut engine = native::Engine::new(&mut runtime.native, bytes, &runtime.model)?;
    let count = engine.pages();
    if count == 0 || count > MAX_PAGES {
        return Ok(Report::failure(
            Format::Pdf,
            Status::LimitExceeded,
            "Local OCR supports up to 20 PDF pages per run. Split a longer scanned document locally before using OCR.",
        ));
    }
    let mut units = Vec::new();
    let mut pages = Vec::new();
    let mut used = 0;
    let mut warnings = vec![complyph_extract::OCR_WARNING.into()];
    for index in 0..count {
        let (tsv, processing) = engine.page(index, settings)?;
        let (text, mut quality) = parse_tsv(&tsv, index as u32 + 1)?;
        if processing.skew_limit_reached {
            warnings.push(format!("Page {}: skew appears outside the tested ±3° straightening range. Use a corrected local copy or manual review.",index+1));
        }
        if processing.table_lines_detected {
            warnings.push(format!("Page {}: table-like lines were detected. OCR text does not establish cell/header relationships; inspect the original manually before numeric conclusions.",index+1));
        }
        if quality.words >= 5 && quality.uncertain.len() * 2 > quality.words {
            warnings.push(format!("Page {}: more than half the recognized words have low confidence. Improve the scan or review manually; numeric conclusions are blocked.",index+1));
        }
        quality.processing = Some(processing);
        used += text.len();
        if used > complyph_extract::MAX_TEXT_BYTES {
            return Err("The OCR text exceeds the 4 MiB reading limit.".into());
        }
        units.push(TextUnit {
            location: Location::PdfPage {
                page: index as u32 + 1,
            },
            text,
        });
        pages.push(quality);
    }
    let any_text = units.iter().any(|u| !u.text.is_empty());
    let empty = units.iter().any(|u| u.text.is_empty());
    if settings.layout == complyph_extract::OcrLayout::SparseText {
        warnings.push("Scattered-text OCR does not establish reading order or relationships. Use manual review rather than automatic numeric conclusions.".into());
    }
    if empty {
        warnings.push("One or more pages produced no OCR text. Their contents are unestablished; automatic numeric conclusions are blocked.".into());
    }
    Ok(Report {
        engine: complyph_extract::OCR_ENGINE.into(),
        format: Format::Pdf,
        status: if any_text {
            Status::Ready
        } else {
            Status::NeedsOcr
        },
        summary: format!(
            "Pages recognized locally with English OCR. Physical PDF page numbers are preserved. {}. Confirm all text against the original before checking.",
            settings.label()
        ),
        units,
        warnings,
        reading: None,
        ocr: Some(OcrInfo {
            engine_version: engine.version(),
            renderer: RENDERER.into(),
            language: "eng".into(),
            model_sha256: MODEL_SHA256.into(),
            confidence_threshold: THRESHOLD,
            pages,
            processing: Some(complyph_extract::OcrProcessing {
                profile: complyph_extract::OCR_PROCESSING_PROFILE.into(),
                settings: settings.clone(),
            }),
        }),
    })
}

fn parse_tsv(tsv: &str, page: u32) -> Result<(String, OcrPage), String> {
    let mut text = String::new();
    let mut uncertain = Vec::new();
    let mut previous = None;
    let mut words = 0;
    for row in tsv.lines().skip(1) {
        let fields: Vec<_> = row.splitn(12, '\t').collect();
        if fields.len() != 12 {
            return Err("The local OCR engine returned invalid word locations.".into());
        }
        if fields[0] != "5" {
            continue;
        }
        let word = fields[11].trim();
        if word.is_empty() {
            continue;
        }
        let line = (
            fields[2].to_owned(),
            fields[3].to_owned(),
            fields[4].to_owned(),
        );
        if !text.is_empty() {
            let same_paragraph = previous
                .as_ref()
                .is_some_and(|p: &(String, String, String)| p.0 == line.0 && p.1 == line.1);
            let soft_wrap = same_paragraph && !text.ends_with(['.', '!', '?', ';', ':']);
            text.push(if previous.as_ref() == Some(&line) || soft_wrap {
                ' '
            } else {
                '\n'
            });
        }
        let start = text.len();
        text.push_str(word);
        words += 1;
        let score: f64 = fields[10]
            .parse()
            .map_err(|_| "The local OCR confidence could not be read.")?;
        if !score.is_finite() || !(0.0..=100.0).contains(&score) {
            return Err("The local OCR confidence is out of range.".into());
        }
        let confidence = (score * 100.0).round() as u16;
        if confidence < THRESHOLD {
            uncertain.push(OcrWord {
                start,
                end: text.len(),
                confidence,
            });
        }
        if text.len() > complyph_extract::MAX_TEXT_BYTES || uncertain.len() > 20_000 {
            return Err("This OCR page exceeds its safe text or uncertainty limit.".into());
        }
        previous = Some(line);
    }
    Ok((
        text,
        OcrPage {
            page,
            words,
            uncertain,
            processing: None,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tsv_preserves_lines_utf8_and_flags_recognition_estimates_without_certifying_numbers() {
        let (text, page) = parse_tsv("header\n5\t1\t1\t1\t1\t1\t0\t0\t5\t5\t95.1\tJosé\n5\t1\t1\t1\t1\t2\t0\t0\t5\t5\t42\t8.01\n5\t1\t1\t1\t2\t1\t0\t0\t5\t5\t99\thours", 7).unwrap();
        assert_eq!(text, "José 8.01 hours");
        assert_eq!(page.page, 7);
        assert_eq!(page.words, 3);
        assert_eq!(
            &text[page.uncertain[0].start..page.uncertain[0].end],
            "8.01"
        );
        assert_eq!(page.uncertain[0].confidence, 4200);
        assert!(parse_tsv("header\ninvalid", 1).is_err());
        assert!(parse_tsv("header\n5\t1\t1\t1\t1\t1\t0\t0\t5\t5\tNaN\tx", 1).is_err());
    }
}
