use super::*;

#[test]
fn same_metadata_replacement_cannot_be_accepted_as_the_opened_document() {
    let temp = tempfile::tempdir().unwrap();
    let original = temp.path().join("SYNTHETIC-original.docx");
    let replacement = temp.path().join("SYNTHETIC-replacement.docx");
    fs::write(&original, b"SYNTHETIC-A").unwrap();
    fs::write(&replacement, b"SYNTHETIC-B").unwrap();
    let modified = original.metadata().unwrap().modified().unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(&replacement)
        .unwrap()
        .set_times(std::fs::FileTimes::new().set_modified(modified))
        .unwrap();
    assert_eq!(
        original.metadata().unwrap().len(),
        replacement.metadata().unwrap().len()
    );
    assert_eq!(
        original.metadata().unwrap().modified().unwrap(),
        replacement.metadata().unwrap().modified().unwrap()
    );

    let result = snapshot_after_read(&original, || {
        fs::rename(&original, temp.path().join("SYNTHETIC-retained.docx")).unwrap();
        fs::rename(&replacement, &original).unwrap();
    });
    assert!(
        result.is_err(),
        "A replacement with matching metadata was accepted"
    );
}
