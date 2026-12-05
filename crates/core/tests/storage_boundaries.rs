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
