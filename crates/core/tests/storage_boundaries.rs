use complyph_core::{Workspace, WorkspacePaths};
use std::fs;

#[test]
fn an_existing_hard_link_cannot_redirect_workspace_migrations() {
    let temp = tempfile::tempdir().unwrap();
    let unrelated = temp.path().join("SYNTHETIC-unrelated.sqlite3");
    let connection = rusqlite::Connection::open(&unrelated).unwrap();
    connection
        .execute_batch(
            "CREATE TABLE unrelated (value TEXT); INSERT INTO unrelated VALUES ('SYNTHETIC');",
        )
        .unwrap();
    drop(connection);
    let before = fs::read(&unrelated).unwrap();
    let paths = WorkspacePaths::under(temp.path().join("SYNTHETIC-workspace"));
    complyph_paths::secure_directory(&paths.private_dir).unwrap();
    fs::hard_link(&unrelated, &paths.database).unwrap();

    let workspace = Workspace::open(&paths);
    let accepted = workspace.is_ok();
    drop(workspace);
    let original_preserved = fs::read(&unrelated).unwrap() == before;
    assert!(
        !accepted && original_preserved,
        "Linked database accepted: {accepted}; unrelated database preserved: {original_preserved}"
    );
}

#[test]
fn linked_sqlite_sidecars_are_refused_before_the_unrelated_file_is_changed() {
    for suffix in ["-wal", "-shm", "-journal"] {
        let temp = tempfile::tempdir().unwrap();
        let sentinel = temp.path().join("SYNTHETIC-unrelated.bin");
        fs::write(&sentinel, b"SYNTHETIC SENTINEL").unwrap();
        let paths = WorkspacePaths::under(temp.path().join("SYNTHETIC-workspace"));
        complyph_paths::secure_directory(&paths.private_dir).unwrap();
        let mut sidecar = paths.database.as_os_str().to_os_string();
        sidecar.push(suffix);
        fs::hard_link(&sentinel, std::path::Path::new(&sidecar)).unwrap();
        assert!(
            Workspace::open(&paths).is_err(),
            "Linked sidecar was accepted: {suffix}"
        );
        assert_eq!(fs::read(&sentinel).unwrap(), b"SYNTHETIC SENTINEL");
    }
}

#[test]
fn migration_cannot_create_destination_parents_through_a_link() {
    let temp = tempfile::tempdir().unwrap();
    let source = WorkspacePaths::under(temp.path().join("SYNTHETIC-source"));
    drop(Workspace::open(&source).unwrap());
    let unrelated = temp.path().join("SYNTHETIC-unrelated");
    fs::create_dir(&unrelated).unwrap();
    let alias = temp.path().join("SYNTHETIC-alias");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&unrelated, &alias).unwrap();
    #[cfg(windows)]
    {
        let output = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command",
                "New-Item -ItemType Junction -Path $env:COMPLYPH_SYNTHETIC_LINK -Target $env:COMPLYPH_SYNTHETIC_TARGET | Out-Null"])
            .env("COMPLYPH_SYNTHETIC_LINK", &alias)
            .env("COMPLYPH_SYNTHETIC_TARGET", &unrelated)
            .output().unwrap();
        assert!(
            output.status.success(),
            "Synthetic junction creation failed"
        );
    }
    let result =
        complyph_core::migration::import(&source.root, &alias.join("new-parent/workspace"));
    assert!(result.is_err());
    assert_eq!(
        fs::read_dir(&unrelated).unwrap().count(),
        0,
        "Migration created a parent through a linked ancestor before rejecting the stage"
    );
}

#[test]
fn migration_rejects_linked_sidecars_and_retries_with_a_current_catalog() {
    use complyph_core::migration::import_into_empty;
    for (root, relative) in [
        ("source", "private/workspace.sqlite3"),
        ("source", "library/catalog.sqlite3"),
        ("target", "private/workspace.sqlite3"),
    ] {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        let target = temp.path().join("target");
        for folder in [&source, &target] {
            let paths = WorkspacePaths::under(folder);
            drop(Workspace::open(&paths).unwrap());
            // Keep all three names free between read-only attempts. Live WAL
            // copying is covered by copies_committed_wal_preferences_refs_and_keeps_source.
            rusqlite::Connection::open(&paths.database)
                .unwrap()
                .execute_batch("PRAGMA journal_mode=DELETE;")
                .unwrap();
        }
        let catalog = "library/catalog.sqlite3";
        fs::create_dir(source.join("library")).unwrap();
        let db = rusqlite::Connection::open(source.join(catalog)).unwrap();
        db.execute_batch("CREATE TABLE sample(id INTEGER); INSERT INTO sample VALUES (37);")
            .unwrap();
        let version = complyph_paths::CATALOG_SCHEMA_VERSION;
        db.pragma_update(None, "user_version", version + 1).unwrap();
        assert!(matches!(
            import_into_empty(&source, &target),
            Err(complyph_core::WorkspaceError::NewerDatabase)
        ));
        db.pragma_update(None, "user_version", version).unwrap();
        drop(db);
        let sentinel = temp.path().join("SYNTHETIC-only.bin");
        fs::write(&sentinel, b"SYNTHETIC unrelated").unwrap();
        let database = temp.path().join(root).join(relative);
        let before = fs::read(&database).unwrap();
        for suffix in ["-wal", "-shm", "-journal"] {
            let link = temp.path().join(root).join(format!("{relative}{suffix}"));
            fs::hard_link(&sentinel, &link).unwrap();
            let result = import_into_empty(&source, &target);
            assert!(
                matches!(result, Err(complyph_core::WorkspaceError::Io(ref e)) if e.kind() == std::io::ErrorKind::PermissionDenied),
                "{root} {relative}{suffix}: {result:?}"
            );
            assert_eq!(fs::read(&sentinel).unwrap(), b"SYNTHETIC unrelated");
            assert_eq!(fs::read(&database).unwrap(), before);
            assert!(target.join("private/workspace.sqlite3").is_file());
            fs::remove_file(link).unwrap();
        }
        import_into_empty(&source, &target).unwrap();
        let copy = rusqlite::Connection::open(target.join(catalog)).unwrap();
        assert_eq!(
            copy.query_row("SELECT id FROM sample", [], |r| r.get::<_, i32>(0))
                .unwrap(),
            37
        );
        if root == "source" {
            assert_eq!(fs::read(&database).unwrap(), before);
        }
    }
}
