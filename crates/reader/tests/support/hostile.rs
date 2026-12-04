//! Finite, deterministic fictional inputs. Never load documents from a user's folder.
use complyph_extract::{Format, Status};
use lopdf::{Document, Object, Stream, dictionary};
use std::io::{Cursor, Write};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

pub const PUBLIC_TEXT: &str = "SYNTHETIC PUBLIC CHECK TEXT";
pub struct Case {
    pub name: &'static str,
    pub format: Format,
    pub bytes: Vec<u8>,
    pub expected: Status,
}
impl Case {
    fn new(name: &'static str, format: Format, bytes: Vec<u8>, expected: Status) -> Self {
        Self {
            name,
            format,
            bytes,
            expected,
        }
    }
}
fn options() -> SimpleFileOptions {
    SimpleFileOptions::default().compression_method(CompressionMethod::Deflated)
}
pub fn xml(text: &str) -> String {
    format!(
        "<w:document xmlns:w='http://schemas.openxmlformats.org/wordprocessingml/2006/main'><w:body><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:body></w:document>"
    )
}
pub fn docx(xml: &str) -> Vec<u8> {
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    archive
        .start_file("[Content_Types].xml", options())
        .unwrap();
    archive.write_all(b"<Types/>").unwrap();
    archive.start_file("word/document.xml", options()).unwrap();
    archive.write_all(xml.as_bytes()).unwrap();
    archive.finish().unwrap().into_inner()
}
fn extra_entries(count: usize, bytes_each: usize) -> Vec<u8> {
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    archive
        .start_file("[Content_Types].xml", options())
        .unwrap();
    archive.write_all(b"<Types/>").unwrap();
    archive.start_file("word/document.xml", options()).unwrap();
    archive.write_all(xml(PUBLIC_TEXT).as_bytes()).unwrap();
    let chunk = [0u8; 4096];
    for index in 0..count {
        archive
            .start_file(format!("word/media/SYNTHETIC-{index}.bin"), options())
            .unwrap();
        let mut remaining = bytes_each;
        while remaining != 0 {
            let used = remaining.min(chunk.len());
            archive.write_all(&chunk[..used]).unwrap();
            remaining -= used;
        }
    }
    archive.finish().unwrap().into_inner()
}
fn duplicate_part() -> Vec<u8> {
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, contents) in [
        ("[Content_Types].xml", "<Types/>".to_owned()),
        ("word/document.xml", xml(PUBLIC_TEXT)),
        ("word/d0cument.xml", xml("SYNTHETIC CONFLICTING PART")),
    ] {
        archive.start_file(name, options()).unwrap();
        archive.write_all(contents.as_bytes()).unwrap();
    }
    let mut bytes = archive.finish().unwrap().into_inner();
    let old = b"word/d0cument.xml";
    let positions: Vec<_> = bytes
        .windows(old.len())
        .enumerate()
        .filter_map(|(i, value)| (value == old).then_some(i))
        .collect();
    assert_eq!(
        positions.len(),
        2,
        "Both local and central names must be replaced."
    );
    for i in positions {
        bytes[i..i + old.len()].copy_from_slice(b"word/document.xml");
    }
    let archive = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
    assert!(archive.has_duplicate_names());
    assert_eq!(
        archive.len(),
        2,
        "Exercise the library's duplicate-name collapse."
    );
    bytes
}
fn bad_crc() -> Vec<u8> {
    let mut bytes = docx(&xml(PUBLIC_TEXT));
    let headers: Vec<_> = bytes
        .windows(4)
        .enumerate()
        .filter_map(|(i, value)| (value == b"PK\x01\x02").then_some(i))
        .collect();
    assert_eq!(headers.len(), 2);
    // Corrupt only the document entry's central CRC, keeping its ZIP structure valid.
    bytes[headers[1] + 16] ^= 0x80;
    bytes
}
pub fn pdf(content: &[u8], count: usize, recursive: bool, action: Option<&str>) -> Vec<u8> {
    let mut doc = Document::with_version("1.7");
    let pages = doc.new_object_id();
    let font = doc.add_object(
        dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" },
    );
    let mut resources = dictionary! { "Font" => dictionary! { "F1" => font } };
    if recursive {
        let form = doc.new_object_id();
        resources.set("XObject", dictionary! { "Loop" => form });
        doc.objects.insert(form, Stream::new(dictionary! {
            "Type" => "XObject", "Subtype" => "Form", "BBox" => vec![0.into(), 0.into(), 100.into(), 100.into()],
            "Resources" => resources.clone(),
        }, b"/Loop Do".to_vec()).into());
    }
    let mut stream = Stream::new(dictionary! {}, content.to_vec());
    stream.compress().unwrap();
    let stream = doc.add_object(stream);
    let kids: Vec<Object> = (0..count).map(|_| {
        doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages, "Contents" => stream,
            "Resources" => resources.clone(), "MediaBox" => vec![0.into(), 0.into(), 300.into(), 200.into()],
        }).into()
    }).collect();
    doc.objects.insert(
        pages,
        dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count as i64 }.into(),
    );
    let mut catalog = dictionary! { "Type" => "Catalog", "Pages" => pages };
    if let Some(uri) = action {
        catalog.set(
            "OpenAction",
            dictionary! { "S" => "URI", "URI" => Object::string_literal(uri) },
        );
    }
    let catalog = doc.add_object(catalog);
    doc.trailer.set("Root", catalog);
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();
    bytes
}
pub fn valid_pdf() -> Vec<u8> {
    pdf(
        b"BT /F1 12 Tf 20 100 Td (SYNTHETIC PUBLIC CHECK TEXT) Tj ET",
        1,
        false,
        None,
    )
}
pub fn cases(file_uri: &str, network_uri: &str) -> Vec<Case> {
    use Format::{Docx, Pdf};
    use Status::{LimitExceeded, Ready, Unreadable};
    let mut truncated = docx(&xml(PUBLIC_TEXT));
    truncated.truncate(truncated.len() - 32);
    let expansion = docx(&xml(&"X".repeat(16 * 1024 * 1024 + 1)));
    assert!(
        expansion.len() < 128 * 1024,
        "Exercise a real small compressed/large expanded input."
    );
    let aggregate = extra_entries(5, 13 * 1024 * 1024);
    assert!(aggregate.len() < 128 * 1024);
    let external = |uri: &str| {
        docx(&format!(
            "<!DOCTYPE w:document [<!ENTITY canary SYSTEM '{uri}'>]>{}",
            xml("&canary;")
        ))
    };
    let mut cases = vec![
        Case::new(
            "docx-not-a-zip",
            Docx,
            b"SYNTHETIC broken ZIP".to_vec(),
            Unreadable,
        ),
        Case::new("docx-truncated-directory", Docx, truncated, Unreadable),
        Case::new("docx-crc-mismatch", Docx, bad_crc(), Unreadable),
        Case::new("docx-duplicate-parts", Docx, duplicate_part(), Unreadable),
        Case::new(
            "docx-unclosed-xml",
            Docx,
            docx(
                "<w:document xmlns:w='http://schemas.openxmlformats.org/wordprocessingml/2006/main'><w:body><w:p><w:r><w:t>unfinished",
            ),
            Unreadable,
        ),
        Case::new(
            "docx-unknown-entity",
            Docx,
            docx(&xml("&SYNTHETIC_UNDECLARED;")),
            Unreadable,
        ),
        Case::new(
            "docx-external-file-entity",
            Docx,
            external(file_uri),
            Unreadable,
        ),
        Case::new(
            "docx-external-network-entity",
            Docx,
            external(network_uri),
            Unreadable,
        ),
        Case::new(
            "docx-internal-entity-expansion",
            Docx,
            docx(&format!(
                "<!DOCTYPE w:document [<!ENTITY a 'SYNTHETIC'><!ENTITY b '&a;&a;&a;&a;'>]>{}",
                xml("&b;&b;&b;&b;")
            )),
            Unreadable,
        ),
        Case::new(
            "docx-depth-limit",
            Docx,
            docx(&format!(
                "<w:document xmlns:w='http://schemas.openxmlformats.org/wordprocessingml/2006/main'>{}{}{}</w:document>",
                "<w:r>".repeat(129),
                PUBLIC_TEXT,
                "</w:r>".repeat(129)
            )),
            LimitExceeded,
        ),
        Case::new(
            "docx-paragraph-limit",
            Docx,
            docx(&format!(
                "<w:document xmlns:w='http://schemas.openxmlformats.org/wordprocessingml/2006/main'>{}</w:document>",
                "<w:p><w:r><w:t>SYNTHETIC</w:t></w:r></w:p>".repeat(12001)
            )),
            LimitExceeded,
        ),
        Case::new(
            "docx-text-limit",
            Docx,
            docx(&xml(&"X".repeat(4 * 1024 * 1024 + 1))),
            LimitExceeded,
        ),
        Case::new(
            "docx-entry-count-limit",
            Docx,
            extra_entries(2047, 0),
            LimitExceeded,
        ),
        Case::new("docx-compressed-part-limit", Docx, expansion, LimitExceeded),
        Case::new("docx-total-expansion-limit", Docx, aggregate, LimitExceeded),
        Case::new(
            "pdf-invalid-header",
            Pdf,
            b"SYNTHETIC not a PDF".to_vec(),
            Unreadable,
        ),
        Case::new(
            "pdf-truncated-object",
            Pdf,
            b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog".to_vec(),
            Unreadable,
        ),
        Case::new(
            "pdf-page-limit",
            Pdf,
            pdf(b"", 301, false, None),
            LimitExceeded,
        ),
        Case::new(
            "pdf-recursive-form",
            Pdf,
            pdf(b"/Loop Do", 1, true, None),
            Unreadable,
        ),
        Case::new(
            "pdf-operation-limit",
            Pdf,
            pdf("q Q ".repeat(50001).as_bytes(), 1, false, None),
            Unreadable,
        ),
        Case::new(
            "pdf-expanded-stream-limit",
            Pdf,
            pdf(&vec![b' '; 16 * 1024 * 1024 + 1], 1, false, None),
            Unreadable,
        ),
        Case::new(
            "pdf-external-action-not-fetched",
            Pdf,
            pdf(
                b"BT /F1 12 Tf 20 100 Td (SYNTHETIC PUBLIC CHECK TEXT) Tj ET",
                1,
                false,
                Some(network_uri),
            ),
            Ready,
        ),
    ];
    assert_eq!(cases.len(), 22);
    for case in &cases {
        assert!(
            case.bytes.len() < 512 * 1024,
            "{}: {} compressed bytes",
            case.name,
            case.bytes.len()
        );
    }
    cases.shrink_to_fit();
    cases
}
