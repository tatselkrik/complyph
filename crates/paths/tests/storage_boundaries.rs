use complyph_paths::secure_directory;
use std::{fs, path::Path};

#[cfg(unix)]
fn permission_state(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path).unwrap().permissions().mode()
}

#[cfg(windows)]
use self::dacl as permission_state;

#[test]
fn sidecar_changes_during_database_open_are_checked_before_use() {
    use std::{io, thread};
    let temp = tempfile::tempdir().unwrap();
    let sentinel = temp.path().join("SYNTHETIC-unrelated.bin");
    fs::write(&sentinel, b"SYNTHETIC unrelated content").unwrap();
    let permissions = permission_state(&sentinel);
    for catalog in [false, true] {
        let directory = temp
            .path()
            .join(if catalog { "library" } else { "private" });
        let path = directory.join("SYNTHETIC.sqlite3");
        let guard = if catalog {
            complyph_paths::protected_catalog_file(&path)
        } else {
            complyph_paths::protected_file(&path)
        }
        .unwrap();
        for suffix in ["-wal", "-shm", "-journal"] {
            let sidecar = directory.join(format!("SYNTHETIC.sqlite3{suffix}"));
            for _ in 0..8 {
                for replace in [false, true] {
                    if replace {
                        fs::write(&sidecar, b"SYNTHETIC temporary file").unwrap();
                    }
                    // Stand in for the open call. No SQLite code ever sees the test link.
                    let result: io::Result<()> = guard.open_database(|_| {
                        thread::scope(|scope| {
                            scope
                                .spawn(|| {
                                    if replace {
                                        fs::remove_file(&sidecar).unwrap();
                                    }
                                    fs::hard_link(&sentinel, &sidecar).unwrap();
                                })
                                .join()
                                .unwrap()
                        });
                        Ok(())
                    });
                    assert_eq!(result.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
                    // The initial check must still reject the link before calling open.
                    let blocked: io::Result<()> =
                        guard.open_database(|_| panic!("opened linked storage"));
                    assert_eq!(blocked.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
                    assert_eq!(fs::read(&sentinel).unwrap(), b"SYNTHETIC unrelated content");
                    assert_eq!(permission_state(&sentinel), permissions);
                    fs::remove_file(&sidecar).unwrap();
                    // Real SQLite cleanup and recreation are valid transitions.
                    guard
                        .open_database(|_| fs::write(&sidecar, b"SYNTHETIC new"))
                        .unwrap();
                    guard.open_database(|_| fs::remove_file(&sidecar)).unwrap();
                    assert!(!sidecar.try_exists().unwrap());
                }
            }
        }
    }
}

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

#[cfg(windows)]
fn dacl(path: &Path) -> (Vec<u8>, bool) {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::{
            Authorization::*, DACL_SECURITY_INFORMATION, GetSecurityDescriptorControl,
            SE_DACL_PROTECTED,
        },
        Storage::FileSystem::FILE_FLAG_BACKUP_SEMANTICS,
    };
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)
        .unwrap();
    let mut descriptor = std::ptr::null_mut();
    let mut acl = std::ptr::null_mut();
    let status = unsafe {
        GetSecurityInfo(
            file.as_raw_handle(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut acl,
            std::ptr::null_mut(),
            &mut descriptor,
        )
    };
    assert_eq!(status, 0);
    assert!(!acl.is_null());
    let bytes =
        unsafe { std::slice::from_raw_parts(acl.cast::<u8>(), (*acl).AclSize as usize).to_vec() };
    let mut control = 0;
    let mut revision = 0;
    assert_ne!(
        unsafe { GetSecurityDescriptorControl(descriptor, &mut control, &mut revision) },
        0
    );
    unsafe {
        LocalFree(descriptor);
    }
    (bytes, control & SE_DACL_PROTECTED != 0)
}

#[cfg(windows)]
#[test]
fn refusing_a_hardlinked_private_file_preserves_its_unrelated_dacl() {
    let temp = tempfile::tempdir().unwrap();
    let victim = temp.path().join("SYNTHETIC-unrelated.bin");
    fs::write(&victim, b"SYNTHETIC SENTINEL").unwrap();
    let before = dacl(&victim);
    let private = temp.path().join("SYNTHETIC-private");
    secure_directory(&private).unwrap();
    let linked = private.join("connections.bin");
    fs::hard_link(&victim, &linked).unwrap();
    assert!(
        before == dacl(&victim),
        "Creating the fixture link changed its ACL"
    );
    assert!(complyph_paths::protected_file(&linked).is_err());
    assert_eq!(fs::read(&victim).unwrap(), b"SYNTHETIC SENTINEL");
    assert!(
        before == dacl(&victim),
        "Private-directory protection changed a linked unrelated file's ACL"
    );
}

#[cfg(windows)]
#[test]
fn target_only_directories_and_validated_legacy_files_remain_protected() {
    let temp = tempfile::tempdir().unwrap();
    let private = temp.path().join("SYNTHETIC-private");
    secure_directory(&private).unwrap();
    assert!(
        dacl(&private).1,
        "Directory inheritance protection was lost"
    );
    let old = temp.path().join("SYNTHETIC-legacy.bin");
    fs::write(&old, b"SYNTHETIC LEGACY RECORD").unwrap();
    let record = private.join("connections.bin");
    fs::rename(old, &record).unwrap();
    assert!(
        !dacl(&record).1,
        "The synthetic legacy file was already protected"
    );
    complyph_paths::validate_private_file(&record).unwrap();
    assert!(
        dacl(&record).1,
        "Validated record permissions were not protected"
    );
    assert_eq!(fs::read(&record).unwrap(), b"SYNTHETIC LEGACY RECORD");
}

#[test]
fn read_only_recheck_catches_late_links_without_changing_permissions() {
    let temp = tempfile::tempdir().unwrap();
    let main = temp.path().join("SYNTHETIC.sqlite3");
    fs::write(&main, b"main").unwrap();
    let guard = complyph_paths::read_database_file(&main).unwrap();
    let sentinel = temp.path().join("unrelated");
    fs::write(&sentinel, b"unrelated").unwrap();
    let before = permission_state(&sentinel);
    for suffix in ["-wal", "-shm", "-journal"] {
        let sidecar = temp.path().join(format!("SYNTHETIC.sqlite3{suffix}"));
        fs::write(&sidecar, b"normal").unwrap();
        let normal = permission_state(&sidecar);
        guard.check_database_files().unwrap();
        assert_eq!(permission_state(&sidecar), normal);
        fs::remove_file(&sidecar).unwrap();
        fs::hard_link(&sentinel, &sidecar).unwrap();
        assert_eq!(
            guard.check_database_files().unwrap_err().kind(),
            std::io::ErrorKind::PermissionDenied
        );
        assert_eq!(permission_state(&sentinel), before);
        fs::remove_file(&sidecar).unwrap();
        guard.check_database_files().unwrap();
    }
}
