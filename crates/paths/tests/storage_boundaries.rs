use complyph_paths::secure_directory;
use std::{fs, path::Path};

#[cfg(unix)]
fn directory_link(target: &Path, link: &Path) {
    std::os::unix::fs::symlink(target, link).unwrap();
}

#[cfg(windows)]
fn directory_link(target: &Path, link: &Path) {
    let result = std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "New-Item -ItemType Junction -Path $env:COMPLYPH_SYNTHETIC_LINK -Target $env:COMPLYPH_SYNTHETIC_TARGET | Out-Null",
        ])
        .env("COMPLYPH_SYNTHETIC_LINK", link)
        .env("COMPLYPH_SYNTHETIC_TARGET", target)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "Synthetic junction creation failed"
    );
}

#[test]
fn linked_ancestor_cannot_redirect_private_directory_creation() {
    let temp = tempfile::tempdir().unwrap();
    let unrelated = temp.path().join("SYNTHETIC-unrelated");
    fs::create_dir(&unrelated).unwrap();
    let sentinel = unrelated.join("keep.txt");
    fs::write(&sentinel, b"SYNTHETIC SENTINEL").unwrap();
    let link = temp.path().join("SYNTHETIC-redirect");
    directory_link(&unrelated, &link);

    let result = secure_directory(&link.join("connections"));
    let created_outside_requested_directory = unrelated.join("connections").exists();
    assert!(
        result.is_err() && !created_outside_requested_directory,
        "Redirect accepted: {}; directory created through link: {}",
        result.is_ok(),
        created_outside_requested_directory
    );
    assert_eq!(fs::read(sentinel).unwrap(), b"SYNTHETIC SENTINEL");
}

#[test]
fn selected_document_aliases_remain_readable() {
    use std::io::Read;
    let temp = tempfile::tempdir().unwrap();
    let target = temp.path().join("SYNTHETIC-documents");
    fs::create_dir(&target).unwrap();
    fs::write(target.join("input.docx"), b"SYNTHETIC DOCUMENT").unwrap();
    let alias = temp.path().join("SYNTHETIC-selected-alias");
    directory_link(&target, &alias);
    let mut file = complyph_paths::open_input_file(&alias.join("input.docx")).unwrap();
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes, b"SYNTHETIC DOCUMENT");
}

#[cfg(windows)]
#[test]
fn directory_guards_block_replacement_while_allowing_normal_file_creation() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("SYNTHETIC-root");
    let guard = complyph_paths::protected_directory(&root.join("private")).unwrap();
    fs::write(guard.path().join("normal.txt"), b"SYNTHETIC").unwrap();
    assert!(fs::rename(&root, temp.path().join("SYNTHETIC-renamed")).is_err());
    assert!(fs::rename(guard.path(), root.join("replacement")).is_err());
    drop(guard);
    fs::rename(&root, temp.path().join("SYNTHETIC-renamed")).unwrap();
}

#[cfg(windows)]
#[test]
fn read_guards_block_writes_through_aliases_and_allow_cleanup_after_release() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("SYNTHETIC-code.bin");
    let alias = temp.path().join("SYNTHETIC-code-alias.bin");
    fs::write(&source, b"SYNTHETIC CODE").unwrap();
    fs::hard_link(&source, &alias).unwrap();
    let guard = complyph_paths::read_file(&source).unwrap();
    assert!(fs::write(&source, b"CHANGED").is_err());
    assert!(fs::write(&alias, b"CHANGED").is_err());
    assert!(fs::rename(&source, temp.path().join("moved.bin")).is_err());
    drop(guard);
    fs::write(&alias, b"SYNTHETIC UPDATED").unwrap();
    fs::rename(&source, temp.path().join("moved.bin")).unwrap();
}

#[test]
fn verified_copies_refuse_existing_targets_and_preserve_the_original() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("SYNTHETIC-source.bin");
    let destination = temp.path().join("SYNTHETIC-copy.bin");
    fs::write(&source, b"SYNTHETIC CODE").unwrap();
    let guard = complyph_paths::verified_copy(&source, &destination, 1024).unwrap();
    assert_eq!(fs::read(&destination).unwrap(), b"SYNTHETIC CODE");
    assert!(complyph_paths::verified_copy(&source, &destination, 1024).is_err());
    assert_eq!(fs::read(&source).unwrap(), b"SYNTHETIC CODE");
    #[cfg(windows)]
    assert!(fs::write(&destination, b"CHANGED").is_err());
    drop(guard);
}

#[test]
fn existing_private_files_with_the_token_default_owner_remain_usable() {
    let temp = tempfile::tempdir().unwrap();
    let directory = temp.path().join("SYNTHETIC-private");
    secure_directory(&directory).unwrap();
    let path = directory.join("SYNTHETIC-existing.sqlite3");
    fs::write(&path, b"SYNTHETIC EXISTING DATA").unwrap();
    // The Windows elevated CI token's default file owner may be Administrators,
    // unlike the explicit current-user owner of the protected directory.
    let guard = complyph_paths::protected_file(&path).unwrap();
    assert_eq!(fs::read(guard.path()).unwrap(), b"SYNTHETIC EXISTING DATA");
}

#[test]
fn public_catalog_directories_with_the_token_default_owner_remain_usable() {
    let temp = tempfile::tempdir().unwrap();
    let guard =
        complyph_paths::protected_catalog_file(&temp.path().join("catalog.sqlite3")).unwrap();
    assert_eq!(guard.file().metadata().unwrap().len(), 0);
}
