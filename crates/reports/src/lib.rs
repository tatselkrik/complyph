//! Offline PDF reports. No browser, printer service, network or original-file access.
mod comparison;
pub use comparison::{export_comparison_json, export_comparison_pdf, render_comparison_pdf};
use complyph_core::{ReviewEvent, ReviewWorkflow};
use lopdf::{
    Dictionary, Document, Object, Stream,
    content::{Content, Operation},
    dictionary,
};
use skrifa::{Font, GlyphId};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Write,
    path::Path,
};
use thiserror::Error;

pub const ENGINE: &str = "complyph-pdf-1";
pub const MAX_PAGES: usize = 200;
const MAX_TEXT_BYTES: usize = 8 * 1024 * 1024;
const WIDTH: f32 = 595.28;
const HEIGHT: f32 = 841.89;
const LEFT: f32 = 48.0;
const INK: [f32; 3] = [0.08, 0.17, 0.29];
const TEAL: [f32; 3] = [0.02, 0.38, 0.35];
const RULE: [f32; 3] = [0.81, 0.85, 0.88];
const RIGHT: f32 = WIDTH - 48.0;
const REGULAR: &[u8] = include_bytes!("../../../assets/fonts/Lato-Regular.ttf");
const BOLD: &[u8] = include_bytes!("../../../assets/fonts/Lato-Bold.ttf");

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("{0}")]
    Invalid(String),
    #[error("The local PDF could not be written: {0}")]
    Io(#[from] std::io::Error),
    #[error("The PDF could not be encoded: {0}")]
    Pdf(#[from] lopdf::Error),
}
type Result<T> = std::result::Result<T, ExportError>;

fn time(value: i64) -> String {
    jiff::Timestamp::from_second(value)
        .ok()
        .map(|d| d.strftime("%Y-%m-%d %H:%M:%S UTC").to_string())
        .unwrap_or_else(|| "Unrecorded time".into())
}
fn face(bytes: &'static [u8]) -> Result<Font> {
    Font::new(bytes, 0)
        .filter(|font| font.metrics().raw_units_per_em > 0 && font.metrics().h_line().is_some())
        .ok_or_else(|| ExportError::Invalid("The bundled PDF font could not be read.".into()))
}
fn glyph_index(font: &Font, c: char) -> Option<GlyphId> {
    font.charmap()
        .map_unicode(c)
        .filter(|glyph| glyph.to_u32() != 0)
}
fn advance(face: &Font, c: char, size: f32) -> Result<f32> {
    let glyph=glyph_index(face,c).ok_or_else(||ExportError::Invalid(format!("The bundled PDF font cannot display U+{:04X}. Copy the full report JSON to retain text in unsupported scripts.",c as u32)))?;
    Ok(face.glyph_metrics().h_advance(glyph) * size / face.units_per_em() as f32)
}
#[derive(Clone)]
struct Line {
    text: String,
    x: f32,
    y: f32,
    size: f32,
    bold: bool,
    color: [f32; 3],
}
struct Block {
    rect: [f32; 4],
    color: [f32; 3],
}
struct Page {
    lines: Vec<Line>,
    blocks: Vec<Block>,
}
struct Layout {
    pages: Vec<Page>,
    y: f32,
    bytes: usize,
    regular: Font,
    bold: Font,
}
impl Layout {
    fn new() -> Result<Self> {
        let mut layout = Self {
            pages: Vec::new(),
            y: 0.0,
            bytes: 0,
            regular: face(REGULAR)?,
            bold: face(BOLD)?,
        };
        layout.page()?;
        Ok(layout)
    }
    fn page(&mut self) -> Result<()> {
        if self.pages.len() >= MAX_PAGES {
            return Err(ExportError::Invalid("This report exceeds the 200-page PDF limit. Copy the full report JSON for its complete history.".into()));
        }
        self.pages.push(Page {
            blocks: vec![
                Block {
                    rect: [0., HEIGHT - 52., WIDTH, 52.],
                    color: INK,
                },
                Block {
                    rect: [0., HEIGHT - 54., WIDTH, 2.],
                    color: [0.24, 0.72, 0.65],
                },
                Block {
                    rect: [LEFT, 48., RIGHT - LEFT, 0.8],
                    color: RULE,
                },
            ],
            lines: vec![
                Line {
                    text: "ComplyPH".into(),
                    x: LEFT,
                    y: HEIGHT - 34.0,
                    size: 16.0,
                    bold: true,
                    color: [0.98, 0.96, 0.91],
                },
                Line {
                    text: "LOCAL DOCUMENT REVIEW".into(),
                    x: RIGHT - 116.0,
                    y: HEIGHT - 32.0,
                    size: 8.5,
                    bold: true,
                    color: [0.98, 0.96, 0.91],
                },
            ],
        });
        self.y = HEIGHT - 86.0;
        Ok(())
    }
    fn ensure(&mut self, height: f32) -> Result<()> {
        if self.y - height < 64.0 {
            self.page()?;
        }
        Ok(())
    }
    fn paragraph(&mut self, text: &str, size: f32, bold: bool, color: [f32; 3]) -> Result<()> {
        self.paragraph_inset(text, size, bold, color, None)
    }

    fn paragraph_inset(
        &mut self,
        text: &str,
        size: f32,
        bold: bool,
        color: [f32; 3],
        bar: Option<[f32; 3]>,
    ) -> Result<()> {
        let left = LEFT + if bar.is_some() { 13. } else { 0. };
        self.bytes = self
            .bytes
            .checked_add(text.len())
            .ok_or_else(|| ExportError::Invalid("The report is too large.".into()))?;
        if self.bytes > MAX_TEXT_BYTES {
            return Err(ExportError::Invalid(
                "This report exceeds the 8 MiB PDF text limit. Copy the full report JSON instead."
                    .into(),
            ));
        }
        let font = if bold { &self.bold } else { &self.regular };
        let normalized = text
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .replace('\t', "    ");
        let mut lines = Vec::new();
        for paragraph in normalized.split('\n') {
            let mut line = String::new();
            let mut width = 0.0;
            for c in paragraph.chars() {
                let next = advance(font, c, size)?;
                if width + next > RIGHT - left - 2.0 && !line.is_empty() {
                    if let Some(space) = line.rfind(' ') {
                        let tail = line[space + 1..].to_owned();
                        lines.push(line[..space].to_owned());
                        line = tail;
                        width = line
                            .chars()
                            .map(|c| advance(font, c, size))
                            .collect::<Result<Vec<_>>>()?
                            .iter()
                            .sum();
                    } else {
                        lines.push(std::mem::take(&mut line));
                        width = 0.0;
                    }
                    if width + next > RIGHT - left - 2.0 && !line.is_empty() {
                        lines.push(std::mem::take(&mut line));
                        width = 0.0;
                    }
                }
                line.push(c);
                width += next;
            }
            lines.push(line);
        }
        for text in lines {
            self.ensure(size * 1.4)?;
            let page = self.pages.last_mut().expect("page");
            if let Some(color) = bar {
                page.blocks.push(Block {
                    rect: [LEFT, self.y - size * 0.4, 2.5, size * 1.4],
                    color,
                });
            }
            page.lines.push(Line {
                text,
                x: left,
                y: self.y,
                size,
                bold,
                color,
            });
            self.y -= size * 1.4;
        }
        self.y -= 5.0;
        Ok(())
    }
    fn body(&mut self, text: &str) -> Result<()> {
        self.paragraph(text, 10.5, false, [0.12, 0.16, 0.20])
    }
    fn muted(&mut self, text: &str) -> Result<()> {
        self.paragraph(text, 9.0, false, [0.28, 0.34, 0.41])
    }
    fn heading(&mut self, text: &str) -> Result<()> {
        self.ensure(86.)?;
        self.pages.last_mut().expect("page").blocks.push(Block {
            rect: [LEFT, self.y + 2., RIGHT - LEFT, 0.8],
            color: RULE,
        });
        self.y -= 18.;
        self.paragraph(text, 14.0, true, INK)
    }
    fn quote(&mut self, text: &str, bar: [f32; 3]) -> Result<()> {
        self.paragraph_inset(text, 10.5, false, INK, Some(bar))
    }
    fn event(&mut self, event: &ReviewEvent) -> Result<()> {
        let change = match (event.previous_status, event.new_status) {
            (Some(a), Some(b)) => format!("{} to {}", a.label(), b.label()),
            _ => "Note added".into(),
        };
        self.muted(&format!(
            "Event #{} | {} | {} | {}",
            event.id,
            time(event.created_at),
            event.reviewer,
            change
        ))?;
        self.body(&event.note)
    }
}

/// Render only the captured historical review and its captured human history.
pub fn render_pdf(workflow: &ReviewWorkflow) -> Result<Vec<u8>> {
    let mut layout = Layout::new()?;
    append_review(&mut layout, workflow)?;
    let count = layout.pages.len();
    for (index, page) in layout.pages.iter_mut().enumerate() {
        page.lines.push(Line {
            text: format!(
                "Review #{} | Page {} of {} | Historical snapshot",
                workflow.saved.id,
                index + 1,
                count
            ),
            x: LEFT,
            y: 32.0,
            size: 8.0,
            bold: false,
            color: [0.32, 0.37, 0.41],
        });
    }
    encode(
        &layout.pages,
        &layout.regular,
        &layout.bold,
        &format!(
            "ComplyPH review #{}: {}",
            workflow.saved.id, workflow.document_name
        ),
        "Historical technical review and separate human follow-up",
    )
}

fn append_review(layout: &mut Layout, workflow: &ReviewWorkflow) -> Result<()> {
    layout.paragraph(&workflow.document_name, 20.0, true, [0.08, 0.17, 0.29])?;
    layout.paragraph(
        &format!(
            "Document review #{}   /   {} automated checks",
            workflow.saved.id,
            workflow.saved.review.findings.len()
        ),
        11.,
        true,
        TEAL,
    )?;
    let mut outcomes = BTreeMap::new();
    for finding in &workflow.saved.review.findings {
        *outcomes.entry(finding.outcome.label()).or_insert(0usize) += 1;
    }
    if !outcomes.is_empty() {
        let summary = outcomes
            .into_iter()
            .map(|(label, n)| format!("{label}  {n}"))
            .collect::<Vec<_>>()
            .join("     /     ");
        layout.paragraph_inset(&summary, 10.5, true, INK, Some(TEAL))?;
    }
    if let Some(version) = &workflow.document_version {
        layout.muted(&format!(
            "Document version #{} | Retained reading: {}",
            version.version_id,
            version
                .reading_id
                .map(|id| format!("#{id}"))
                .unwrap_or_else(|| "not recorded in this historical review".into())
        ))?;
        if let Some(hash) = &version.reading_sha256 {
            layout.muted(&format!("Reading SHA-256: {hash}"))?;
        }
    }
    layout.muted(&format!(
        "Automated review: {}",
        time(workflow.saved.created_at)
    ))?;
    layout.muted(&format!(
        "Export snapshot: {} | Tracking through event #{}",
        time(workflow.captured_at),
        workflow.last_event_id()
    ))?;
    layout.body("This report preserves a saved automated review and separate human follow-up. A resolved follow-up status does not change the automated result or certify legal compliance.")?;
    layout.muted("Contains document excerpts and reviewer notes. Reviewer names are self-reported, not verified identities or digital signatures. Export does not recheck the current original or current law.")?;
    if !workflow.saved.review.hr_prompts.is_empty() {
        layout.heading("Questions for HR")?;
        layout.muted("Topic matches only. Verify the original, current authority and exceptions. These prompts do not count as findings.")?;
        for prompt in &workflow.saved.review.hr_prompts {
            layout.ensure(100.)?;
            layout.body(&format!("{} · {}", prompt.title, prompt.question))?;
            layout.muted(&format!(
                "{} · {} · {}",
                prompt.location.label(),
                prompt.passage,
                prompt.authority
            ))?;
        }
    }
    layout.heading("Document review notes")?;
    let document_notes: Vec<_> = workflow
        .events
        .iter()
        .filter(|e| e.rule_id.is_none())
        .collect();
    if document_notes.is_empty() {
        layout.body("No document review notes recorded.")?;
    }
    for event in document_notes {
        layout.event(event)?;
    }
    for (index, finding) in workflow.saved.review.findings.iter().enumerate() {
        // Keep the result and initial explanation with the finding title.
        layout.ensure(160.)?;
        layout.heading(&format!("{}. {}", index + 1, finding.title))?;
        layout.paragraph(
            &format!("Automated result: {}", finding.outcome.label()),
            11.,
            true,
            INK,
        )?;
        layout.body(&finding.explanation)?;
        if let Some(review) = &finding.library_review {
            layout.body(&format!(
                "Library rule assessment: {} · {}",
                review.status, review.reason
            ))?;
            layout.muted(&format!(
                "Active library source SHA-256: {}",
                review.active_source_sha256
            ))?;
            layout.muted(&format!(
                "Library decision token: {}",
                review.decision_token
            ))?;
            if let Some(id) = review.assessment_id {
                layout.muted(&format!("Rule assessment record: {id}"))?;
            }
            if let Some(actor) = &review.reviewed_by {
                layout.body(&format!(
                    "Library reviewer: {actor} · {}",
                    review.reviewed_on.as_deref().unwrap_or("date not recorded")
                ))?;
            }
            if let Some(basis) = &review.basis {
                layout.body(&format!("Library assessment basis: {basis}"))?;
            }
            if let Some(test) = &review.test_reference {
                layout.body(&format!("Rule evaluation reference: {test}"))?;
            }
        }
        layout.body(&format!(
            "Confirmed scope: {}",
            workflow
                .saved
                .review
                .context
                .applicability(&finding.rule_id)
                .label()
        ))?;
        layout.body(&format!(
            "Human follow-up status: {}",
            workflow.status(&finding.rule_id).label()
        ))?;
        layout.muted(&format!("Rule: {}", finding.rule_id))?;
        if finding.rule_id == "PH-LAB-095-01" {
            for (label, value) in workflow
                .saved
                .review
                .context
                .service_incentive_leave
                .details()
            {
                layout.body(&format!("{label}: {value}"))?;
            }
            let basis = workflow
                .saved
                .review
                .context
                .service_incentive_leave
                .basis
                .trim();
            layout.body(&format!(
                "Reviewer-provided eligibility basis: {}",
                if basis.is_empty() {
                    "Not recorded"
                } else {
                    basis
                }
            ))?;
        }
        if let Some(scope) = workflow
            .saved
            .review
            .context
            .additional_checks
            .get(&finding.rule_id)
        {
            layout.body(&format!(
                "Review-period date: {}",
                if scope.review_on.is_empty() {
                    "Not recorded"
                } else {
                    &scope.review_on
                }
            ))?;
            layout.body(&format!(
                "Exceptions reviewed: {}",
                scope.exceptions_reviewed
            ))?;
            layout.body(&format!(
                "Reviewer-provided basis: {}",
                if scope.basis.trim().is_empty() {
                    "Not recorded"
                } else {
                    scope.basis.trim()
                }
            ))?;
        }
        if let Some(source) = &finding.source {
            layout.muted(&format!("Saved source key: {}", source.key))?;
            layout.muted(&format!("Source SHA-256: {}", source.sha256))?;
            layout.muted(&format!("Reading-text SHA-256: {}", source.text_sha256))?;
            layout.muted(&format!("Recorded source URL: {}", source.url))?;
        }
        if finding.evidence.is_empty() {
            layout.body("No supported document passage was recorded.")?;
        }
        for evidence in &finding.evidence {
            layout.ensure(45.)?;
            layout.muted(&format!(
                "Recorded document passage | {}",
                evidence.location.label()
            ))?;
            layout.quote(&evidence.text, [0.79, 0.51, 0.11])?;
        }
        layout.ensure(56.)?;
        layout.paragraph(
            &format!("Supporting provision: {}", finding.article),
            10.,
            true,
            TEAL,
        )?;
        layout.quote(&finding.legal_quote, TEAL)?;
        let history: Vec<_> = workflow
            .events
            .iter()
            .filter(|e| e.rule_id.as_deref() == Some(&finding.rule_id))
            .collect();
        if history.is_empty() {
            layout.muted("No reviewer actions recorded for this finding.")?;
        }
        for event in history {
            layout.event(event)?;
        }
    }
    layout.heading("Preserved scope and limitations")?;
    if let Some(reading) = &workflow.reading_context {
        layout.body(&format!("Original reading method: {}", reading.engine))?;
        layout.body(&reading.summary)?;
        for warning in &reading.warnings {
            layout.body(&format!("Saved reading warning: {warning}"))?;
        }
        if let Some(info) = &reading.reading {
            for detail in &info.details {
                layout.muted(&format!("{}: {}", detail.location.label(), detail.message))?;
            }
        }
    }
    layout.body(&workflow.saved.review.limitation)?;
    layout.body(&format!(
        "Operative-term accuracy confirmation: {}",
        if workflow.saved.review.context.operative_terms_confirmed {
            "recorded by the original reviewer"
        } else {
            "not established"
        }
    ))?;
    layout.heading("Snapshot and source identifiers")?;
    if let Some(ocr) = &workflow.saved.review.ocr {
        layout.body(&format!(
            "OCR reading: Tesseract {} | {} | {}",
            ocr.engine_version, ocr.renderer, ocr.language
        ))?;
        layout.body(&format!("{} OCR pages; {} low-confidence words. All text still requires comparison with the original.",ocr.pages.len(),ocr.pages.iter().map(|p|p.uncertain.len()).sum::<usize>()))?;
        layout.body(&format!(
            "OCR accuracy confirmation: {}",
            if workflow.saved.review.context.ocr_text_confirmed {
                "recorded by the original reviewer"
            } else {
                "not established"
            }
        ))?;
        layout.muted(&format!("OCR model SHA-256: {}", ocr.model_sha256))?;
        if let Some(processing) = &ocr.processing {
            layout.body(&format!(
                "Local OCR options: {}",
                processing.settings.label()
            ))?;
            layout.muted(&format!("Pixel-processing profile: {}", processing.profile))?;
            for page in &ocr.pages {
                if let Some(p) = &page.processing {
                    layout.muted(&format!("Page {}: {}", page.page, p.label()))?;
                }
            }
        } else {
            layout
                .muted("Earlier OCR reading: rotation/enhancement settings were not recorded.")?;
        }
    }
    if let Some(hash) = &workflow.saved.review.rule_pack_sha256 {
        layout.muted(&format!("Initial rule pack SHA-256: {hash}"))?;
    }
    for line in [
        format!("Rule engine: {}", workflow.saved.review.engine),
        format!(
            "Document SHA-256: {}",
            workflow.saved.review.document_sha256
        ),
        format!("Source key: {}", workflow.saved.review.source_key),
        format!("Source SHA-256: {}", workflow.saved.review.source_sha256),
        format!(
            "Reading-text SHA-256: {}",
            workflow.saved.review.source_text_sha256
        ),
        format!("Recorded source URL: {}", workflow.saved.review.source_url),
        format!(
            "Original review fingerprint: {}",
            workflow.review_fingerprint
        ),
        format!(
            "PDF engine: {ENGINE} | ComplyPH {}",
            env!("CARGO_PKG_VERSION")
        ),
    ] {
        layout.muted(&line)?;
    }
    Ok(())
}

fn unicode(value: &str) -> Object {
    let mut bytes = vec![0xfe, 0xff];
    for unit in value.encode_utf16() {
        bytes.extend(unit.to_be_bytes());
    }
    Object::String(bytes, lopdf::StringFormat::Hexadecimal)
}
fn embed_font(
    doc: &mut Document,
    bytes: &'static [u8],
    face: &Font,
    chars: &BTreeMap<char, u16>,
    name: &str,
) -> Result<lopdf::ObjectId> {
    let scale = 1000.0 / face.units_per_em() as f32;
    let font_file = doc.add_object(Stream::new(
        dictionary! {"Length1"=>bytes.len() as i64},
        bytes.to_vec(),
    ));
    let metrics = face.metrics();
    let bbox = metrics.bounds;
    let line = metrics
        .h_line()
        .ok_or_else(|| ExportError::Invalid("The bundled PDF font has no line metrics.".into()))?;
    let ascent = line.ascender.to_f32();
    let descent = line.descender.to_f32();
    let cap_height = metrics
        .cap_height
        .map(|height| height.to_f32())
        .unwrap_or(ascent);
    let descriptor=doc.add_object(dictionary!{
        "Type"=>"FontDescriptor","FontName"=>Object::Name(name.as_bytes().to_vec()),"Flags"=>32,
        "FontBBox"=>[bbox.x_min.to_f32()*scale,bbox.y_min.to_f32()*scale,bbox.x_max.to_f32()*scale,bbox.y_max.to_f32()*scale].into_iter().map(Object::Real).collect::<Vec<_>>(),
        "ItalicAngle"=>0,"Ascent"=>ascent*scale,"Descent"=>descent*scale,
        "CapHeight"=>cap_height*scale,"StemV"=>80,"FontFile2"=>font_file
    });
    let mut glyphs = vec![0u8; 2 * (chars.len() + 1)];
    let mut widths = Vec::new();
    let mut mappings = Vec::new();
    for (&c, &cid) in chars {
        let glyph = glyph_index(face, c).ok_or_else(|| {
            ExportError::Invalid(format!("The PDF font cannot display U+{:04X}.", c as u32))
        })?;
        let glyph_id = u16::try_from(glyph.to_u32()).map_err(|_| {
            ExportError::Invalid("The bundled PDF glyph exceeds the TrueType glyph range.".into())
        })?;
        glyphs[cid as usize * 2..cid as usize * 2 + 2].copy_from_slice(&glyph_id.to_be_bytes());
        widths.push(Object::Integer(
            (face.glyph_metrics().h_advance(glyph) * scale).round() as i64,
        ));
        let code = c
            .encode_utf16(&mut [0u16; 2])
            .iter()
            .map(|u| format!("{u:04X}"))
            .collect::<String>();
        mappings.push(format!("<{cid:04X}> <{code}>\n"));
    }
    let gid_map = doc.add_object(Stream::new(Dictionary::new(), glyphs));
    let mut cmap = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /ComplyPHUnicode def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
    );
    for chunk in mappings.chunks(100) {
        cmap.push_str(&format!("{} beginbfchar\n", chunk.len()));
        for line in chunk {
            cmap.push_str(line);
        }
        cmap.push_str("endbfchar\n");
    }
    cmap.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    let to_unicode = doc.add_object(Stream::new(Dictionary::new(), cmap.into_bytes()));
    let descendant=doc.add_object(dictionary!{
        "Type"=>"Font","Subtype"=>"CIDFontType2","BaseFont"=>Object::Name(name.as_bytes().to_vec()),
        "CIDSystemInfo"=>dictionary!{"Registry"=>Object::string_literal("Adobe"),"Ordering"=>Object::string_literal("Identity"),"Supplement"=>0},
        "FontDescriptor"=>descriptor,"CIDToGIDMap"=>gid_map,"DW"=>1000,"W"=>vec![Object::Integer(1),Object::Array(widths)]
    });
    Ok(doc.add_object(dictionary!{"Type"=>"Font","Subtype"=>"Type0","BaseFont"=>Object::Name(name.as_bytes().to_vec()),"Encoding"=>"Identity-H","DescendantFonts"=>vec![Object::Reference(descendant)],"ToUnicode"=>to_unicode}))
}
fn encode(
    pages: &[Page],
    regular: &Font,
    bold: &Font,
    title: &str,
    subject: &str,
) -> Result<Vec<u8>> {
    let all: BTreeSet<char> = pages
        .iter()
        .flat_map(|p| p.lines.iter().flat_map(|l| l.text.chars()))
        .collect();
    if all.len() >= u16::MAX as usize {
        return Err(ExportError::Invalid(
            "The PDF contains too many distinct characters.".into(),
        ));
    }
    let chars: BTreeMap<_, _> = all
        .into_iter()
        .enumerate()
        .map(|(i, c)| (c, (i + 1) as u16))
        .collect();
    let mut doc = Document::with_version("1.7");
    let pages_id = doc.new_object_id();
    let f1 = embed_font(&mut doc, REGULAR, regular, &chars, "Lato-Regular")?;
    let f2 = embed_font(&mut doc, BOLD, bold, &chars, "Lato-Bold")?;
    let mut children = Vec::new();
    for page in pages {
        let mut operations = Vec::new();
        for block in &page.blocks {
            operations.extend([
                Operation::new("rg", block.color.into_iter().map(Object::Real).collect()),
                Operation::new("re", block.rect.into_iter().map(Object::Real).collect()),
                Operation::new("f", vec![]),
            ]);
        }
        for line in &page.lines {
            let text: Vec<u8> = line
                .text
                .chars()
                .flat_map(|c| chars[&c].to_be_bytes())
                .collect();
            operations.extend([
                Operation::new("BT", vec![]),
                Operation::new(
                    "Tf",
                    vec![
                        Object::Name(if line.bold { b"F2" } else { b"F1" }.to_vec()),
                        line.size.into(),
                    ],
                ),
                Operation::new("rg", line.color.iter().map(|v| Object::Real(*v)).collect()),
                Operation::new(
                    "Tm",
                    vec![
                        1.into(),
                        0.into(),
                        0.into(),
                        1.into(),
                        line.x.into(),
                        line.y.into(),
                    ],
                ),
                Operation::new(
                    "Tj",
                    vec![Object::String(text, lopdf::StringFormat::Hexadecimal)],
                ),
                Operation::new("ET", vec![]),
            ]);
        }
        let content = doc.add_object(Stream::new(
            Dictionary::new(),
            Content { operations }.encode()?,
        ));
        let id=doc.add_object(dictionary!{"Type"=>"Page","Parent"=>pages_id,"MediaBox"=>vec![0.into(),0.into(),WIDTH.into(),HEIGHT.into()],"Contents"=>content,"Resources"=>dictionary!{"Font"=>dictionary!{"F1"=>f1,"F2"=>f2}}});
        children.push(Object::Reference(id));
    }
    doc.objects.insert(
        pages_id,
        dictionary! {"Type"=>"Pages","Kids"=>children,"Count"=>pages.len() as i64}.into(),
    );
    let root = doc.add_object(
        dictionary! {"Type"=>"Catalog","Pages"=>pages_id,"Lang"=>Object::string_literal("en-PH")},
    );
    let info=doc.add_object(dictionary!{"Title"=>unicode(title),"Creator"=>Object::string_literal(format!("ComplyPH {} / {ENGINE}",env!("CARGO_PKG_VERSION"))),"Subject"=>unicode(subject),"FontLicense"=>Object::string_literal("Lato fonts: SIL Open Font License 1.1")});
    doc.trailer.set("Root", root);
    doc.trailer.set("Info", info);
    doc.compress();
    let mut output = Vec::new();
    doc.save_to(&mut output)?;
    Ok(output)
}

/// Complete the PDF before atomically creating a new destination. Never overwrite originals.
pub fn export_pdf(workflow: &ReviewWorkflow, destination: &Path) -> Result<()> {
    if destination.exists() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "Choose a new PDF filename; the destination already exists.",
        )
        .into());
    }
    let bytes = render_pdf(workflow)?;
    let parent = destination
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    temporary.write_all(&bytes)?;
    temporary.as_file().sync_all()?;
    temporary
        .persist_noclobber(destination)
        .map_err(|e| ExportError::Io(e.error))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maintained_parser_preserves_displayable_bundled_glyphs_and_metrics() {
        // Captured from the previous renderer, independently of this parser.
        let reference: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/lato-metrics.json")).unwrap();
        for (name, bytes) in [("Lato-Regular.ttf", REGULAR), ("Lato-Bold.ttf", BOLD)] {
            let expected = &reference["fonts"][name];
            let font = face(bytes).unwrap();
            let metrics = font.metrics();
            let line = metrics.h_line().unwrap();
            assert_eq!(
                font.units_per_em() as u64,
                expected["units_per_em"].as_u64().unwrap()
            );
            assert_eq!(
                line.ascender.to_f32(),
                expected["ascent"].as_f64().unwrap() as f32
            );
            assert_eq!(
                line.descender.to_f32(),
                expected["descent"].as_f64().unwrap() as f32
            );
            assert_eq!(
                metrics.cap_height.unwrap().to_f32(),
                expected["cap_height"].as_f64().unwrap() as f32
            );
            let bounds = metrics.bounds;
            for (actual, expected) in [bounds.x_min, bounds.y_min, bounds.x_max, bounds.y_max]
                .iter()
                .zip(expected["bounds"].as_array().unwrap())
            {
                assert_eq!(actual.to_f32(), expected.as_f64().unwrap() as f32);
            }
            let mappings: BTreeMap<u32, (u32, f32)> = expected["mappings"]
                .as_array()
                .unwrap()
                .iter()
                .map(|m| {
                    (
                        m[0].as_u64().unwrap() as u32,
                        (m[1].as_u64().unwrap() as u32, m[2].as_u64().unwrap() as f32),
                    )
                })
                .collect();
            for code in 0..=0x10ffff {
                let Some(character) = char::from_u32(code) else {
                    continue;
                };
                let actual = glyph_index(&font, character)
                    .map(|glyph| (glyph.to_u32(), font.glyph_metrics().h_advance(glyph)));
                // The previous parser exposed the format-4 U+FFFF sentinel as
                // glyph zero. Missing-glyph mappings are now rejected instead
                // of silently emitting the font's .notdef symbol.
                let expected = mappings
                    .get(&code)
                    .copied()
                    .filter(|(glyph, _)| *glyph != 0);
                assert_eq!(actual, expected, "{name} U+{code:04X}");
            }
            assert!(advance(&font, '\u{ffff}', 10.0).is_err());
        }
    }
    use complyph_core::{ReviewActionRequest, ReviewStatus, Workspace, WorkspacePaths};
    use std::fs;

    fn setup() -> (tempfile::TempDir, Workspace, ReviewWorkflow) {
        let temp = tempfile::tempdir().unwrap();
        let workspace =
            Workspace::open(&WorkspacePaths::under(temp.path().join("private data"))).unwrap();
        let original = temp.path().join("Fictional José policy.docx");
        let bytes = include_bytes!("../../../examples/Synthetic labour issues.docx");
        fs::write(&original, bytes).unwrap();
        let document = workspace.register_document(&original).unwrap();
        let report = complyph_extract::extract(complyph_extract::Format::Docx, bytes);
        use complyph_checks::Applicability::Covered;
        let review = complyph_checks::review(
            &report,
            "synthetic-document-hash",
            complyph_checks::Context {
                operative_terms_confirmed: true,
                ocr_text_confirmed: false,
                normal_hours: Covered,
                ordinary_overtime: Covered,
                night_differential: Covered,
                meal_period: Covered,
                weekly_rest: Covered,
                service_incentive_leave: Default::default(),
                additional_checks: Default::default(),
            },
        );
        assert!(
            review.findings[..5]
                .iter()
                .all(|f| f.outcome == complyph_checks::Outcome::PotentialIssue)
        );
        let saved = workspace.save_review(document.id, review).unwrap();
        let state = workspace.review_workflow(saved.id).unwrap();
        (temp, workspace, state)
    }
    fn add(
        workspace: &Workspace,
        state: &ReviewWorkflow,
        rule: Option<&str>,
        status: Option<ReviewStatus>,
        note: &str,
    ) -> ReviewWorkflow {
        workspace
            .append_review_action(
                state.saved.id,
                &ReviewActionRequest {
                    review_fingerprint: state.review_fingerprint.clone(),
                    rule_id: rule.map(str::to_owned),
                    expected_revision: state.revision(rule),
                    reviewer: "José Example".into(),
                    note: note.into(),
                    status,
                },
            )
            .unwrap();
        workspace.review_workflow(state.saved.id).unwrap()
    }
    fn text(bytes: &[u8]) -> String {
        pdf_extract::extract_text_from_mem(bytes)
            .unwrap()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn pdf_preserves_findings_evidence_citations_unicode_and_complete_separate_history() {
        let (temp, workspace, state) = setup();
        let original = serde_json::to_string(&state.saved).unwrap();
        let state = add(
            &workspace,
            &state,
            None,
            None,
            "Fictional ₱500 example; private notes remain local.",
        );
        let state = add(
            &workspace,
            &state,
            Some("PH-LAB-083-01"),
            Some(ReviewStatus::Acknowledged),
            "Assigned for manual follow-up.",
        );
        let state = add(
            &workspace,
            &state,
            Some("PH-LAB-083-01"),
            Some(ReviewStatus::Resolved),
            "Follow-up complete. Original evidence is retained.",
        );
        let output = temp.path().join("report.pdf");
        export_pdf(&state, &output).unwrap();
        let bytes = fs::read(output).unwrap();
        let rendered = text(&bytes);
        for expected in [
            "José",
            "₱500",
            "Unresolved to Acknowledged",
            "Acknowledged to Resolved",
            "Human follow-up status: Resolved",
            "Automated result: Potential issue",
            "Original evidence is retained.",
            "complyph-rules-1",
            "complyph-pdf-1",
            "Document review notes",
            "does not change the automated result",
        ] {
            assert!(
                rendered.contains(expected),
                "missing {expected}: {rendered}"
            );
        }
        for finding in &state.saved.review.findings {
            assert!(rendered.contains(&finding.rule_id));
            assert!(rendered.contains(&finding.article));
            assert!(
                rendered.contains(
                    &finding
                        .legal_quote
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ")
                )
            );
            for evidence in &finding.evidence {
                assert!(
                    rendered.contains(
                        &evidence
                            .text
                            .split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" ")
                    )
                );
            }
        }
        assert!(!rendered.contains(temp.path().to_str().unwrap()));
        assert_eq!(
            serde_json::to_string(&workspace.review_workflow(state.saved.id).unwrap().saved)
                .unwrap(),
            original
        );
    }

    #[test]
    fn long_history_paginates_without_clipping_and_note_content_cannot_create_pdf_actions() {
        let (_temp, workspace, mut state) = setup();
        for i in 0..8 {
            state = add(
                &workspace,
                &state,
                None,
                None,
                &format!(
                    "Entry {i}: {} END-{i}",
                    "A note with q /JS (untrusted) Q /OpenAction text. ".repeat(80)
                ),
            );
        }
        state.saved.review.source_url = format!("https://example.gov.ph/{}", "x".repeat(300));
        let bytes = render_pdf(&state).unwrap();
        let rendered = text(&bytes);
        for i in 0..8 {
            assert!(rendered.contains(&format!("END-{i}")));
        }
        let document = Document::load_mem(&bytes).unwrap();
        assert!(document.get_pages().len() >= 8);
        let mut font_files = 0;
        for object in document.objects.values() {
            if let Ok(dictionary) = object.as_dict() {
                for forbidden in [
                    b"OpenAction".as_slice(),
                    b"AA",
                    b"JS",
                    b"JavaScript",
                    b"EmbeddedFiles",
                    b"Annots",
                ] {
                    assert!(!dictionary.has(forbidden));
                }
                if dictionary.has(b"FontFile2") {
                    font_files += 1;
                }
            }
        }
        assert_eq!(font_files, 2);
        let mut layout = Layout::new().unwrap();
        layout.body(&format!("A {} END", "x".repeat(500))).unwrap();
        for line in layout
            .pages
            .iter()
            .flat_map(|p| &p.lines)
            .filter(|l| l.y < HEIGHT - 52.0)
        {
            let width: f32 = line
                .text
                .chars()
                .map(|c| advance(&layout.regular, c, line.size).unwrap())
                .sum();
            assert!(line.x + width <= RIGHT, "line extends past margin");
            assert!(line.y >= 64.0);
        }
    }

    #[test]
    fn exports_are_atomic_never_overwrite_and_explicitly_reject_unsupported_or_oversize_text() {
        let (temp, workspace, state) = setup();
        let original = temp.path().join("Fictional José policy.docx");
        let before = fs::read(&original).unwrap();
        assert!(export_pdf(&state, &original).is_err());
        assert_eq!(fs::read(&original).unwrap(), before);
        let mut unsupported = state.clone();
        unsupported.document_name = "Unsupported 🧪 script".into();
        let failed = temp.path().join("failed.pdf");
        assert!(
            export_pdf(&unsupported, &failed)
                .unwrap_err()
                .to_string()
                .contains("U+1F9EA")
        );
        assert!(!failed.exists());
        let mut huge = state.clone();
        huge.document_name = "Word ".repeat(300_000);
        assert!(
            export_pdf(&huge, &failed)
                .unwrap_err()
                .to_string()
                .contains("200-page")
        );
        assert!(!failed.exists());
        fs::remove_file(&original).unwrap();
        let historical = workspace.review_workflow(state.saved.id).unwrap();
        export_pdf(&historical, &temp.path().join("historical.pdf")).unwrap();
        // A historical three-rule report is preserved without manufacturing newer findings.
        let mut old = historical;
        old.saved.review.findings.truncate(3);
        old.saved.review.engine = "complyph-labor-1".into();
        let text = text(&render_pdf(&old).unwrap());
        assert!(text.contains("complyph-labor-1"));
        assert!(!text.contains("PH-LAB-085-01"));
    }
}
