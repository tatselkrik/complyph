//! Exact location and whitespace-tolerant anchors. No fuzzy or cross-document guesses.
use complyph_checks::Evidence;
use complyph_core::SavedExtraction;
use std::ops::Range;

pub fn matching_ranges(text: &str, quote: &str) -> Vec<Range<usize>> {
    fn normalize(text: &str) -> (String, Vec<usize>) {
        let mut folded = String::new();
        let mut positions = Vec::new();
        let mut whitespace = false;
        for (byte, c) in text.char_indices() {
            if c.is_whitespace() {
                if whitespace {
                    continue;
                }
                folded.push(' ');
                positions.push(byte);
                whitespace = true;
            } else {
                folded.push(c);
                positions.extend(std::iter::repeat_n(byte, c.len_utf8()));
                whitespace = false;
            }
        }
        positions.push(text.len());
        (folded, positions)
    }
    let (needle, _) = normalize(quote.trim());
    if needle.is_empty() {
        return vec![];
    }
    let (haystack, positions) = normalize(text);
    haystack
        .match_indices(&needle)
        .map(|(start, _)| positions[start]..positions[start + needle.len()])
        .collect()
}

#[derive(Clone, Debug)]
pub struct Passage {
    pub unit: usize,
    pub ranges: Vec<Range<usize>>,
    pub active: usize,
}
pub fn locate(
    saved: &SavedExtraction,
    expected_hash: &str,
    evidence: &Evidence,
) -> Result<Passage, String> {
    if saved.sha256 != expected_hash {
        return Err("This document differs from the saved review. Passage navigation is disabled; the saved evidence and legal source remain available.".into());
    }
    let units: Vec<_> = saved
        .report
        .units
        .iter()
        .enumerate()
        .filter(|(_, u)| u.location == evidence.location)
        .collect();
    let [(unit, text)] = units.as_slice() else {
        return Err(
            "The saved original location is unavailable or ambiguous. No passage was guessed."
                .into(),
        );
    };
    let ranges = matching_ranges(&text.text, &evidence.text);
    if ranges.is_empty() {
        return Err("The saved passage could not be located in this text. No approximate match was highlighted.".into());
    }
    Ok(Passage {
        unit: *unit,
        ranges,
        active: 0,
    })
}
pub fn chunk_boundaries(text: &str) -> Vec<usize> {
    if text.is_empty() {
        return vec![0, 0];
    }
    text.char_indices()
        .step_by(8_000)
        .map(|(i, _)| i)
        .chain(std::iter::once(text.len()))
        .collect()
}
pub fn chunk_at(boundaries: &[usize], byte: usize) -> usize {
    boundaries
        .windows(2)
        .position(|pair| byte >= pair[0] && byte < pair[1])
        .unwrap_or(0)
}

/// Clip source-byte anchors into a display section. Non-overlapping anchors stay absent.
pub fn clip_ranges(ranges: &[Range<usize>], window: Range<usize>) -> Vec<Range<usize>> {
    ranges
        .iter()
        .filter_map(|range| {
            let start = range.start.max(window.start);
            let end = range.end.min(window.end);
            if start < end {
                Some(start - window.start..end - window.start)
            } else {
                None
            }
        })
        .collect()
}

pub fn highlighted_label(
    ui: &mut eframe::egui::Ui,
    text: &str,
    ranges: &[Range<usize>],
    scroll_to: Option<usize>,
) {
    use crate::theme::palette;
    use eframe::egui::{FontId, TextFormat, text::LayoutJob};
    let base = TextFormat {
        font_id: FontId::proportional(17.0),
        line_height: Some(25.0),
        color: palette(ui).ink,
        ..Default::default()
    };
    let mut job = LayoutJob::default();
    job.wrap.max_width = ui.available_width();
    let mut cursor = 0;
    for range in ranges {
        if range.start < cursor
            || range.end > text.len()
            || !text.is_char_boundary(range.start)
            || !text.is_char_boundary(range.end)
        {
            continue;
        }
        job.append(&text[cursor..range.start], 0.0, base.clone());
        job.append(
            &text[range.clone()],
            0.0,
            TextFormat {
                background: palette(ui).amber_tint,
                ..base.clone()
            },
        );
        cursor = range.end;
    }
    job.append(&text[cursor..], 0.0, base);
    show_job(ui, job, scroll_to);
}

fn show_job(
    ui: &mut eframe::egui::Ui,
    job: eframe::egui::text::LayoutJob,
    scroll_to: Option<usize>,
) {
    use eframe::egui::{self, text::CCursor};
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let text = galley.text();
    let response = ui.add(egui::Label::new(galley.clone()).selectable(true));
    if let Some(byte) = scroll_to.filter(|byte| *byte <= text.len() && text.is_char_boundary(*byte))
    {
        let position = galley.pos_from_cursor(CCursor::new(text[..byte].chars().count()));
        ui.scroll_to_rect(
            position.translate(response.rect.min.to_vec2()),
            Some(egui::Align::Center),
        );
    }
}

/// Keep source byte offsets intact even when a lowercase character expands.
pub fn search_ranges(text: &str, query: &str) -> Vec<Range<usize>> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return vec![];
    }
    let mut normalized = String::new();
    let mut offsets = Vec::new();
    for (pos, ch) in text.char_indices() {
        normalized.extend(ch.to_lowercase());
        offsets.resize(normalized.len(), pos);
    }
    normalized
        .match_indices(&needle)
        .map(|(at, _)| {
            let last = offsets[at + needle.len() - 1];
            offsets[at]..last + text[last..].chars().next().unwrap().len_utf8()
        })
        .collect()
}

/// Style the preserved text in place. Section numbers and hard line breaks
/// stay in the selectable text, and only the supplied byte ranges get a tint.
fn legal_job(
    text: &str,
    ranges: &[Range<usize>],
    colors: &crate::theme::Palette,
) -> eframe::egui::text::LayoutJob {
    use eframe::egui::{FontId, TextFormat, text::LayoutJob};
    let mut job = LayoutJob::default();
    let mut at = 0;
    let mut matches = ranges.iter().peekable();
    for line in text.split_inclusive('\n') {
        let end = at + line.len();
        let trimmed = line.trim();
        let first = trimmed.split_whitespace().next().unwrap_or_default();
        let section = matches!(
            first.to_ascii_uppercase().as_str(),
            "ART."
                | "ARTICLE"
                | "SEC."
                | "SECTION"
                | "TITLE"
                | "CHAPTER"
                | "BOOK"
                | "RULE"
                | "PART"
        );
        let heading_end = if section {
            let prefix = trimmed[first.len()..]
                .find(". ")
                .map(|i| first.len() + i + 1)
                .unwrap_or_else(|| {
                    if trimmed.len() <= 108 {
                        trimmed.len()
                    } else {
                        first.len()
                    }
                });
            at + line.len() - line.trim_start().len() + prefix
        } else {
            at
        };
        let mut indent = if first.starts_with('(') && first.ends_with(')') && first.len() <= 6 {
            22.
        } else {
            0.
        };
        while at < end {
            while matches.peek().is_some_and(|m| m.end <= at) {
                matches.next();
            }
            let mut next = if at < heading_end { heading_end } else { end };
            let mut highlight = false;
            if let Some(m) = matches.peek() {
                highlight = m.start <= at;
                next = next.min(if highlight { m.end } else { m.start });
            }
            let title = at < heading_end;
            job.append(
                &text[at..next],
                indent,
                TextFormat {
                    font_id: if title {
                        crate::theme::heading(18.)
                    } else {
                        FontId::proportional(16.5)
                    },
                    line_height: Some(if title { 31. } else { 25. }),
                    color: if title && !highlight {
                        colors.accent
                    } else {
                        colors.ink
                    },
                    background: if highlight {
                        colors.amber_tint
                    } else {
                        eframe::egui::Color32::TRANSPARENT
                    },
                    ..Default::default()
                },
            );
            at = next;
            indent = 0.;
        }
    }
    job
}

pub fn legal_label(
    ui: &mut eframe::egui::Ui,
    text: &str,
    ranges: &[Range<usize>],
    scroll_to: Option<usize>,
) {
    let mut job = legal_job(text, ranges, crate::theme::palette(ui));
    job.wrap.max_width = ui.available_width().min(815.);
    show_job(ui, job, scroll_to);
}

#[cfg(test)]
mod tests {
    use super::*;
    use complyph_extract::{Format, Location, Report, Status, TextUnit};
    #[test]
    fn legal_sections_keep_original_bytes_and_exact_highlights() {
        let text = "ARTICLE 5. José\n(a) İloílo\nSECTION 2. José";
        let ranges = search_ranges(text, "JOSÉ");
        assert_eq!(ranges.len(), 2);
        assert_eq!(&text[search_ranges(text, "loílo")[0].clone()], "loílo");
        let ctx = eframe::egui::Context::default();
        let mut output = ctx.run_ui(Default::default(), |ui| {
            let colors = crate::theme::palette(ui);
            let job = legal_job(text, &ranges, colors);
            assert_eq!(job.text, text);
            assert!(job.sections.iter().any(|s| s.leading_space > 0.));
            assert_eq!(
                job.sections
                    .iter()
                    .filter(|s| s.format.background == colors.amber_tint)
                    .map(|s| &text[s.byte_range.start.0..s.byte_range.end.0])
                    .collect::<Vec<_>>(),
                ["José", "José"]
            );
        });
        output.textures_delta.clear();
    }

    fn fixture() -> (SavedExtraction, Evidence) {
        let location = Location::PdfPage { page: 2 };
        (SavedExtraction{sha256:"original".into(),read_at:0,report:Report{
reading: None,ocr:None,engine:complyph_extract::ENGINE.into(),format:Format::Pdf,status:Status::Ready,summary:String::new(),units:vec![TextUnit{location:location.clone(),text:"José’s normal daily\nworking  hours are 9 hours.\nJosé’s normal daily working hours are 9 hours.".into()}],warnings:vec![]}},Evidence{location,text:"José’s normal daily working hours are 9 hours".into(),hundredths:Some(900)})
    }
    #[test]
    fn unicode_wrapped_and_duplicate_passages_preserve_actual_byte_spans() {
        let (saved, evidence) = fixture();
        let result = locate(&saved, "original", &evidence).unwrap();
        assert_eq!(result.ranges.len(), 2);
        assert_eq!(
            &saved.report.units[0].text[result.ranges[0].clone()],
            "José’s normal daily\nworking  hours are 9 hours"
        );
        assert_eq!(
            &saved.report.units[0].text[result.ranges[1].clone()],
            evidence.text
        );
    }
    #[test]
    fn changed_hash_wrong_location_and_absent_passage_never_guess() {
        let (saved, mut evidence) = fixture();
        assert!(locate(&saved, "changed", &evidence).is_err());
        evidence.location = Location::PdfPage { page: 1 };
        assert!(locate(&saved, "original", &evidence).is_err());
        evidence.location = Location::PdfPage { page: 2 };
        evidence.text = "working hours are 8".into();
        assert!(locate(&saved, "original", &evidence).is_err());
        assert!(matching_ranges("", "").is_empty());
    }
    #[test]
    fn word_tables_and_parts_are_distinct_and_late_unicode_chunks_are_safe() {
        let (mut saved, mut evidence) = fixture();
        evidence.location = Location::WordParagraph {
            part: "word/header1.xml".into(),
            paragraph: 1,
            table_cell: None,
        };
        saved.report.units[0].location = Location::WordParagraph {
            part: "word/document.xml".into(),
            paragraph: 1,
            table_cell: None,
        };
        assert!(locate(&saved, "original", &evidence).is_err());
        let text = format!("{}target", "é".repeat(8_100));
        let boundaries = chunk_boundaries(&text);
        let found = matching_ranges(&text, "target");
        assert_eq!(chunk_at(&boundaries, found[0].start), 1);
        assert!(boundaries.iter().all(|&b| text.is_char_boundary(b)));
    }
    #[test]
    fn highlighting_does_not_underflow_in_related_sections_or_later_display_chunks() {
        let anchors = vec![10..20, 100..120];
        assert_eq!(clip_ranges(&anchors, 30..90), Vec::<Range<usize>>::new());
        assert_eq!(clip_ranges(&anchors, 110..200), vec![0..10]);
        assert_eq!(clip_ranges(&anchors, 0..15), vec![10..15]);
        assert_eq!(clip_ranges(&anchors, 200..300), Vec::<Range<usize>>::new());
    }
}
