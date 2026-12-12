//! Pure saved-reading validation; no extraction, files, OCR runtime or networking.
use crate::MAX_CASE;
use complyph_extract::{
    Format, Location, OCR_ENGINE, OcrInfo, OcrPageProcessing, OcrProcessing, OcrWord, ReadingInfo,
    Report, reusable_text_cache, valid_ocr,
};

pub fn reading_metadata(data: &[u8]) {
    if data.len() > MAX_CASE {
        return;
    }
    if let Ok(processing) = serde_json::from_slice::<OcrPageProcessing>(data) {
        processing_bounds(&processing);
    }
    // Binary mutations also exercise values close to every processing boundary.
    if data.len() >= 8 {
        processing_bounds(&OcrPageProcessing {
            width: u32::from(u16::from_le_bytes([data[0], data[1]]) % 2802),
            height: u32::from(u16::from_le_bytes([data[2], data[3]]) % 2802),
            deskew_hundredths: i16::from_le_bytes([data[4], data[5]]) % 302,
            contrast_low: data[6],
            contrast_high: data[7],
            ..Default::default()
        });
    }
    let Ok(report) = serde_json::from_slice::<Report>(data) else {
        return;
    };
    // Serialization must preserve the typed provenance, including legacy records.
    let encoded = serde_json::to_vec(&report).unwrap();
    let decoded: Report = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(report, decoded);
    let text_cache = reusable_text_cache(&report);
    let ocr_cache = valid_ocr(&report);
    assert!(!(text_cache && ocr_cache));
    let mut changed = report.clone();
    changed.engine.push_str("-synthetic-invalid");
    assert!(!reusable_text_cache(&changed));
    assert!(!valid_ocr(&changed));
    if text_cache {
        let mut mixed = report.clone();
        mixed.ocr = Some(OcrInfo {
            engine_version: "synthetic".into(),
            renderer: "synthetic".into(),
            language: "synthetic".into(),
            model_sha256: "synthetic".into(),
            confidence_threshold: 0,
            pages: vec![],
            processing: None,
        });
        assert!(
            !reusable_text_cache(&mixed),
            "OCR metadata reused as plain text"
        );
    }
    if text_cache && report.format == Format::Docx {
        let mut changed = report.clone();
        changed.reading = None;
        assert!(!reusable_text_cache(&changed));
        changed.reading = Some(ReadingInfo {
            profile: "word-xml-2".into(),
            details: vec![],
        });
        assert!(!reusable_text_cache(&changed));
    }
    if ocr_cache {
        accepted_ocr(&report);
    }
}

fn processing_bounds(value: &OcrPageProcessing) {
    // Independent numeric contract of the documented complyph-raster-1 profile.
    let dimensions = [value.width, value.height];
    let expected = dimensions.iter().all(|n| (1..2801).contains(n))
        && i32::from(value.deskew_hundredths).abs() <= 300
        && u16::from(value.contrast_high) > u16::from(value.contrast_low);
    assert_eq!(value.valid(), expected);
    let _ = value.label();
}

fn accepted_ocr(report: &Report) {
    for control in 0..10 {
        let mut changed = report.clone();
        match control {
            0 => changed.format = Format::Docx,
            1 => changed.ocr = None,
            2 => changed.ocr.as_mut().unwrap().language.push_str("-invalid"),
            3 => changed
                .ocr
                .as_mut()
                .unwrap()
                .model_sha256
                .push_str("-invalid"),
            4 => changed.ocr.as_mut().unwrap().renderer.push_str("-invalid"),
            5 => changed.ocr.as_mut().unwrap().confidence_threshold = 7999,
            6 => changed.ocr.as_mut().unwrap().pages.clear(),
            7 => changed.units.clear(),
            8 => {
                // Keep mapping equal to isolate the requirement for positive pages.
                changed.ocr.as_mut().unwrap().pages[0].page = 0;
                changed.units[0].location = Location::PdfPage { page: 0 };
            }
            _ => {
                let page = changed.ocr.as_ref().unwrap().pages[0].page;
                changed.units[0].location = Location::PdfPage {
                    page: page.wrapping_add(1),
                };
            }
        }
        assert!(
            !valid_ocr(&changed),
            "OCR provenance control {control} ignored"
        );
    }

    let mut too_many = report.clone();
    let page = too_many.ocr.as_ref().unwrap().pages[0].clone();
    let unit = too_many.units[0].clone();
    too_many.ocr.as_mut().unwrap().pages = vec![page; 21];
    too_many.units = vec![unit; 21];
    assert!(!valid_ocr(&too_many));

    let mut unicode = report.clone();
    unicode.units[0].text = "é₱😀 SYNTHETIC".into();
    let first = &mut unicode.ocr.as_mut().unwrap().pages[0];
    first.words = 1;
    first.uncertain = vec![OcrWord {
        start: 0,
        end: 2,
        confidence: 7999,
    }];
    assert!(valid_ocr(&unicode), "positive multibyte range refused");
    for (start, end, confidence) in [
        (0, 0, 0),
        (1, 2, 0),
        (0, 1, 0),
        (0, usize::MAX, 0),
        (2, 0, 0),
        (usize::MAX - 1, usize::MAX, 0),
        (0, 2, 8000),
    ] {
        let mut changed = unicode.clone();
        changed.ocr.as_mut().unwrap().pages[0].uncertain[0] = OcrWord {
            start,
            end,
            confidence,
        };
        assert!(!valid_ocr(&changed), "unsafe uncertainty range accepted");
    }
    let mut words = unicode.clone();
    words.ocr.as_mut().unwrap().pages[0].words = 0;
    assert!(!valid_ocr(&words));

    if report.engine == OCR_ENGINE {
        for control in 0..4 {
            let mut changed = report.clone();
            let ocr = changed.ocr.as_mut().unwrap();
            match control {
                0 => ocr.processing = None,
                1 => ocr
                    .processing
                    .as_mut()
                    .unwrap()
                    .profile
                    .push_str("-invalid"),
                2 => ocr.pages[0].processing = None,
                _ => ocr.pages[0].processing.as_mut().unwrap().width = 2801,
            }
            assert!(!valid_ocr(&changed), "current processing control ignored");
        }
    } else {
        let mut global = report.clone();
        global.ocr.as_mut().unwrap().processing = Some(OcrProcessing::default());
        assert!(
            !valid_ocr(&global),
            "mixed legacy/current metadata accepted"
        );
        let mut page = report.clone();
        page.ocr.as_mut().unwrap().pages[0].processing = Some(OcrPageProcessing::default());
        assert!(!valid_ocr(&page));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::Path};

    fn seed(name: &str) -> Vec<u8> {
        fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("seeds/reading_metadata")
                .join(name),
        )
        .unwrap()
    }

    #[test]
    fn current_and_legacy_ocr_controls_reach_acceptance() {
        for name in [
            "ocr-current.json",
            "ocr-legacy.json",
            "ocr-twenty-pages.json",
        ] {
            let bytes = seed(name);
            let report: Report = serde_json::from_slice(&bytes).unwrap();
            assert!(valid_ocr(&report));
            assert_eq!(report.text_bytes(), report.units.len() * 19);
            reading_metadata(&bytes);
        }
    }

    #[test]
    fn text_cache_provenance_and_unicode_are_preserved() {
        for (name, expected) in [
            ("text-word-current.json", true),
            ("text-pdf.json", true),
            ("text-word-old.json", false),
            ("text-word-missing-profile.json", false),
        ] {
            let bytes = seed(name);
            let report: Report = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(reusable_text_cache(&report), expected);
            reading_metadata(&bytes);
        }
    }

    #[test]
    fn replay_synthetic_metadata_and_saved_regressions() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        for relative in ["seeds/reading_metadata", "regressions/reading_metadata"] {
            let directory = root.join(relative);
            if !directory.exists() {
                continue;
            }
            for entry in fs::read_dir(directory).unwrap() {
                let bytes = fs::read(entry.unwrap().path()).unwrap();
                assert!(bytes.len() <= MAX_CASE);
                reading_metadata(&bytes);
            }
        }
    }

    #[test]
    fn processing_extremes_and_all_profile_boundaries() {
        for width in [0, 1, 2800, 2801, u32::MAX] {
            for height in [0, 1, 2800, 2801, u32::MAX] {
                for angle in [i16::MIN, -301, -300, 0, 300, 301, i16::MAX] {
                    for (low, high) in [(0, 255), (1, 1), (255, 0)] {
                        processing_bounds(&OcrPageProcessing {
                            width,
                            height,
                            deskew_hundredths: angle,
                            contrast_low: low,
                            contrast_high: high,
                            ..Default::default()
                        });
                    }
                }
            }
        }
    }
}
