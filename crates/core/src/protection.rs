//! Windows private workspace. The catalog and original documents are separate.
use crate::{Result, WorkspaceError, WorkspacePaths};
use complyph_paths::{
    FileGuard, protected_file, read_database_file, read_file, secure_directory, verified_copy,
};
use rusqlite::{Connection, OpenFlags, ffi};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};
use zeroize::{Zeroize, Zeroizing};

const KEY: &str = "workspace.key";
const PENDING: &str = "workspace.key.pending";
const SQLITE: &[u8; 16] = b"SQLite format 3\0";
const LIMIT: u64 = 4096;

fn locked() -> WorkspaceError {
    WorkspaceError::InvalidDocument("Cannot unlock this workspace. Keep the database and workspace.key together. Use the original Windows account on this computer or recover a complete backup. No reset was performed.".into())
}

fn exists(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

fn random() -> Result<Zeroizing<[u8; 32]>> {
    let mut data = Zeroizing::new([0; 32]);
    // SAFETY: the system RNG writes exactly the indicated buffer size.
    if unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            data.as_mut_ptr(),
            32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    } != 0
    {
        return Err(locked());
    }
    Ok(data)
}

fn unique() -> Result<String> {
    Ok(random()?[..12].iter().map(|b| format!("{b:02x}")).collect())
}

// Current-user DPAPI only. The plaintext never goes into a command line or SQL string.
fn dpapi(bytes: &[u8], decrypt: bool) -> Result<Zeroizing<Vec<u8>>> {
    if bytes.is_empty() || bytes.len() > LIMIT as usize {
        return Err(locked());
    }
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    // SAFETY: input lives across the call, optional pointers are null, output is freed below.
    let ok = unsafe {
        if decrypt {
            CryptUnprotectData(
                &input,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptProtectData(
                &input,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        }
    };
    if ok == 0 || output.pbData.is_null() {
        return Err(locked());
    }
    // SAFETY: DPAPI returns cbData writable bytes allocated by LocalAlloc.
    unsafe {
        let buffer = std::slice::from_raw_parts_mut(output.pbData, output.cbData as usize);
        let data = Zeroizing::new(buffer.to_vec());
        buffer.zeroize();
        LocalFree(output.pbData.cast());
        Ok(data)
    }
}

fn create_key(path: &Path) -> Result<()> {
    if exists(path)? {
        return Err(locked());
    }
    let wrapped = dpapi(random()?.as_slice(), false)?;
    let guard = protected_file(path)?;
    if guard.file().metadata()?.len() != 0 {
        return Err(locked());
    }
    guard.file().write_all(&wrapped)?;
    guard.file().sync_all()?;
    Ok(())
}

fn load_key(path: &Path) -> Result<Zeroizing<String>> {
    let file = read_file(path).map_err(|_| locked())?;
    let mut bytes = Vec::new();
    file.file().take(LIMIT + 1).read_to_end(&mut bytes)?;
    let raw = dpapi(&bytes, true)?;
    if raw.len() != 32 {
        return Err(locked());
    }
    use std::fmt::Write;
    let mut encoded = Zeroizing::new(String::with_capacity(67));
    encoded.push_str("x'");
    for b in raw.iter() {
        write!(encoded, "{b:02x}").unwrap();
    }
    encoded.push('\'');
    Ok(encoded)
}

fn apply_key(connection: &Connection, path: &Path) -> Result<()> {
    let key = load_key(path)?;
    // SAFETY: exclusive use of this connection during setup. SQLCipher copies the key.
    let rc =
        unsafe { ffi::sqlite3_key(connection.handle(), key.as_ptr().cast(), key.len() as i32) };
    if rc != ffi::SQLITE_OK {
        return Err(locked());
    }
    connection.execute_batch("PRAGMA temp_store=MEMORY; PRAGMA trusted_schema=OFF;")?;
    connection.query_row("PRAGMA cipher_version", [], |r| r.get::<_, String>(0))?;
    connection
        .query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(()))
        .map_err(|_| locked())?;
    Ok(())
}

pub(crate) fn check_pair(path: &Path) -> Result<()> {
    if exists(&path.with_file_name(PENDING))?
        || (exists(&path.with_file_name(KEY))? && !exists(path)?)
    {
        return Err(locked());
    }
    Ok(())
}

fn plaintext(file: &FileGuard) -> Result<bool> {
    let mut header = [0; 16];
    file.file().read_exact(&mut header).map_err(|_| locked())?;
    Ok(&header == SQLITE)
}

pub(crate) fn unlock(connection: &Connection, file: &FileGuard) -> Result<()> {
    check_pair(file.path())?;
    let key = file.path().with_file_name(KEY);
    if exists(&key)? {
        if file.file().metadata()?.len() < 4096 {
            return Err(locked());
        }
        apply_key(connection, &key)?;
    } else if file.file().metadata()?.len() != 0 && !plaintext(file)? {
        return Err(locked());
    }
    Ok(())
}

fn integrity(db: &Connection) -> Result<()> {
    let version: i32 = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version > crate::SCHEMA_VERSION {
        return Err(WorkspaceError::NewerDatabase);
    }
    let check: String = db.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    if check != "ok" || db.prepare("PRAGMA cipher_integrity_check")?.exists([])? {
        return Err(locked());
    }
    Ok(())
}

fn open(file: &FileGuard, flags: OpenFlags) -> Result<Connection> {
    file.check_database_files()?;
    let db = Connection::open_with_flags(
        file.path(),
        flags | OpenFlags::SQLITE_OPEN_NOFOLLOW | OpenFlags::SQLITE_OPEN_URI,
    )?;
    file.check_database_files()?;
    Ok(db)
}

fn verify_pair(database: &Path, key: &Path) -> Result<()> {
    let guard = read_database_file(database)?;
    if plaintext(&guard)? {
        return Err(locked());
    }
    let db = open(&guard, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    apply_key(&db, key)?;
    integrity(&db)?;
    // An interrupted first start may have sealed a new file before schema creation.
    if db.query_row("PRAGMA user_version", [], |row| row.get::<_, i32>(0))? != 0 {
        db.query_row("SELECT count(*) FROM documents", [], |_| Ok(()))?;
    }
    guard.check_database_files()?;
    Ok(())
}

pub fn verify(paths: &WorkspacePaths) -> Result<()> {
    check_pair(&paths.database)?;
    verify_pair(&paths.database, &paths.private_dir.join(KEY))
}

// Backup via SQLCipher's export API. Never write private rows to a plaintext staging DB.
// The destination has its own random key. Compare both directions in the same snapshot.
pub(crate) fn export(source: &FileGuard, destination: &FileGuard) -> Result<Connection> {
    let key = destination.path().with_file_name(KEY);
    if destination.file().metadata()?.len() != 0 {
        return Err(locked());
    }
    create_key(&key)?;
    let db = open(destination, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    apply_key(&db, &key)?;
    let mut uri = url::Url::from_file_path(source.path()).map_err(|_| locked())?;
    uri.set_query(Some("mode=ro"));
    let original = source.path().with_file_name(KEY);
    let secret = if exists(&original)? {
        load_key(&original)?
    } else {
        Zeroizing::new(String::new())
    };
    db.execute(
        "ATTACH DATABASE ?1 AS previous KEY ?2",
        [uri.as_str(), secret.as_str()],
    )?;
    drop(secret);
    db.execute_batch("BEGIN")?;
    let version: i32 = db.query_row("PRAGMA previous.user_version", [], |row| row.get(0))?;
    if version > crate::SCHEMA_VERSION {
        return Err(WorkspaceError::NewerDatabase);
    }
    db.query_row("SELECT sqlcipher_export('main','previous')", [], |_| Ok(()))?;
    db.pragma_update(None, "user_version", version)?;
    let mut tables = db.prepare(
        "SELECT name FROM previous.sqlite_schema WHERE type='table' AND (name NOT LIKE 'sqlite_%' OR name='sqlite_sequence')",
    )?;
    for name in tables.query_map([], |r| r.get::<_, String>(0))? {
        let name = name?.replace('"', "\"\"");
        for (a, b) in [("main", "previous"), ("previous", "main")] {
            let sql = format!("SELECT * FROM {a}.\"{name}\" EXCEPT SELECT * FROM {b}.\"{name}\"");
            if db.prepare(&sql)?.exists([])? {
                return Err(locked());
            }
        }
    }
    drop(tables);
    db.execute_batch("COMMIT; DETACH DATABASE previous")?;
    drop(db);
    destination.file().sync_all()?;
    verify_pair(destination.path(), &key)?;
    let db = open(destination, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    apply_key(&db, &key)?;
    Ok(db)
}

// A backup is itself a workspace that the existing import UI can restore.
// It deliberately excludes the separately managed public catalog.
pub fn backup(paths: &WorkspacePaths) -> Result<PathBuf> {
    verify(paths)?;
    let file = read_database_file(&paths.database)?;
    snapshot(paths, &file)
}

fn snapshot(paths: &WorkspacePaths, file: &FileGuard) -> Result<PathBuf> {
    let base = paths.root.join("backups");
    secure_directory(&base)?;
    let directory = base.join(format!("private-{}-{}", crate::now(), unique()?));
    let backup = WorkspacePaths::under(&directory);
    let guard = complyph_paths::protected_directory(&backup.private_dir)?;
    let dest = protected_file(&backup.database)?;
    drop(export(file, &dest)?);
    drop(dest);
    drop(guard);
    verify(&backup)?;
    Ok(directory)
}

fn no_sidecars(path: &Path) -> Result<()> {
    for suffix in ["-wal", "-shm", "-journal"] {
        let mut name = path.as_os_str().to_owned();
        name.push(suffix);
        if exists(Path::new(&name))? {
            return Err(locked());
        }
    }
    Ok(())
}

// The pinned legacy file denies other writers while we take and validate its snapshot.
// Publish the pending key before replacing the database. Both interruption points
// can be resolved by inspecting the still-active database on the next launch.
pub fn protect(paths: &WorkspacePaths) -> Result<Option<PathBuf>> {
    complyph_paths::require_local_storage(&paths.root)?;
    secure_directory(&paths.root)?;
    secure_directory(&paths.private_dir)?;
    let lock = protected_file(&paths.private_dir.join("protection.lock"))?;
    lock.file().try_lock().map_err(|_| {
        WorkspaceError::InvalidDocument(
            "Workspace protection is already in progress. Close other windows and retry.".into(),
        )
    })?;
    let key = paths.private_dir.join(KEY);
    let pending = paths.private_dir.join(PENDING);
    if exists(&key)? {
        check_pair(&paths.database)?;
        let guard = read_database_file(&paths.database)?;
        let db = open(&guard, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        unlock(&db, &guard)?;
        return Ok(None);
    }
    if exists(&pending)? {
        if exists(&paths.database)? && !plaintext(&read_database_file(&paths.database)?)? {
            verify_pair(&paths.database, &pending)?;
            fs::rename(&pending, &key)?;
            drop(crate::Workspace::open(paths)?);
            return Ok(None);
        }
        // The old database is still active, or initialization stopped before activation.
        let pin = read_file(&pending)?;
        drop(pin);
        fs::rename(
            &pending,
            paths.private_dir.join(format!("unused-{}.key", unique()?)),
        )?;
    }
    let fresh = !exists(&paths.database)?;
    if fresh {
        no_sidecars(&paths.database)?;
    } else {
        let source = protected_file(&paths.database)?;
        if !plaintext(&source)? {
            return Err(locked());
        }
        let db = source.open_database(|_| open(&source, OpenFlags::SQLITE_OPEN_READ_WRITE))?;
        let version: i32 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version > crate::SCHEMA_VERSION {
            return Err(WorkspaceError::NewerDatabase);
        }
        db.query_row("SELECT count(*) FROM documents", [], |_| Ok(()))?;
        let check: String = db.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        if check != "ok" {
            return Err(locked());
        }
        let mode: String = db.query_row("PRAGMA journal_mode=DELETE", [], |r| r.get(0))?;
        if !mode.eq_ignore_ascii_case("delete") {
            return Err(locked());
        }
        drop(db);
    }
    let staged = paths
        .private_dir
        .join(format!("sealed-{}.sqlite3", unique()?));
    let original = if fresh {
        None
    } else {
        Some(read_file(&paths.database)?)
    };
    no_sidecars(&paths.database)?;
    let backup = if let Some(source) = &original {
        let saved = snapshot(paths, source)?;
        let copy = WorkspacePaths::under(&saved);
        let file = verified_copy(&copy.database, &staged, fs::metadata(&copy.database)?.len())?;
        drop(file);
        protected_file(&staged)?.file().sync_all()?;
        let key_file = verified_copy(&copy.private_dir.join(KEY), &pending, LIMIT)?;
        drop(key_file);
        protected_file(&pending)?.file().sync_all()?;
        verify_pair(&staged, &pending)?;
        Some(saved)
    } else {
        create_key(&pending)?;
        let guard = protected_file(&staged)?;
        let db = open(&guard, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        apply_key(&db, &pending)?;
        db.pragma_update(None, "user_version", 0)?;
        drop(db);
        guard.file().sync_all()?;
        None
    };
    no_sidecars(&paths.database)?;
    no_sidecars(&staged)?;
    drop(original);
    fs::rename(&staged, &paths.database)?;
    fs::rename(&pending, &key)?;
    drop(crate::Workspace::open(paths)?);
    verify(paths)?;
    Ok(backup)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Preferences, Workspace, migration};
    fn save(paths: &WorkspacePaths) {
        let w = Workspace::open(paths).unwrap();
        let sample = paths.root.join("synthetic-payroll-marker.pdf");
        fs::write(&sample, b"fixture").unwrap();
        w.register_document(&sample).unwrap();
        w.save_preferences(&Preferences {
            show_full_paths: true,
            ..Default::default()
        })
        .unwrap();
    }
    fn check(paths: &WorkspacePaths) {
        verify(paths).unwrap();
        let bytes = fs::read(&paths.database).unwrap();
        assert!(!bytes.starts_with(SQLITE));
        assert!(!bytes.windows(17).any(|w| w == b"synthetic-payroll"));
        let w = Workspace::open(paths).unwrap();
        assert_eq!(
            w.documents().unwrap()[0].name,
            "synthetic-payroll-marker.pdf"
        );
        assert!(w.preferences().unwrap().show_full_paths);
    }

    #[test]
    fn legacy_backup_restore_and_wal() {
        let temp = tempfile::tempdir().unwrap();
        let paths = WorkspacePaths::under(temp.path().join("test #1"));
        save(&paths);
        let copy = protect(&paths).unwrap().unwrap();
        check(&paths);
        check(&WorkspacePaths::under(&copy));
        assert!(protect(&paths).unwrap().is_none());
        let w = Workspace::open(&paths).unwrap();
        let other = paths.root.join("second-private-marker.pdf");
        fs::write(&other, b"fixture").unwrap();
        w.register_document(&other).unwrap();
        let wal = fs::read(paths.private_dir.join("workspace.sqlite3-wal")).unwrap();
        let marker = b"second-private-marker";
        assert!(!wal.is_empty() && !wal.windows(marker.len()).any(|w| w == marker));
        let backup = backup(&paths).unwrap();
        let restored = WorkspacePaths::under(temp.path().join("restored"));
        protect(&restored).unwrap();
        migration::import_into_empty(&backup, &restored.root).unwrap();
        verify(&restored).unwrap();
        assert_eq!(
            Workspace::open(&restored)
                .unwrap()
                .documents()
                .unwrap()
                .len(),
            2
        );
        assert_ne!(
            fs::read(paths.private_dir.join(KEY)).unwrap(),
            fs::read(restored.private_dir.join(KEY)).unwrap()
        );
        assert!(migration::import_into_empty(&copy, &restored.root).is_err());
    }
    #[test]
    fn interrupted_activation_recovers_on_either_side_of_switch() {
        let temp = tempfile::tempdir().unwrap();
        let paths = WorkspacePaths::under(temp.path().join("active"));
        save(&paths);
        let pending = paths.private_dir.join(PENDING);
        create_key(&pending).unwrap();
        assert!(Workspace::open(&paths).is_err());
        protect(&paths).unwrap();
        check(&paths);
        fs::rename(paths.private_dir.join(KEY), pending).unwrap();
        assert!(Workspace::open(&paths).is_err());
        protect(&paths).unwrap();
        check(&paths);
    }
    #[test]
    fn no_reset_on_wrong_missing_or_corrupt_key_or_database() {
        let temp = tempfile::tempdir().unwrap();
        let paths = WorkspacePaths::under(temp.path().join("active"));
        protect(&paths).unwrap();
        save(&paths);
        let before = fs::read(&paths.database).unwrap();
        let key = paths.private_dir.join(KEY);
        let good = fs::read(&key).unwrap();
        fs::remove_file(&key).unwrap();
        for i in 0..3 {
            if i == 1 {
                create_key(&key).unwrap();
            }
            if i == 2 {
                fs::write(&key, b"broken").unwrap()
            }
            assert!(protect(&paths).is_err());
            assert!(Workspace::open(&paths).is_err());
            assert!(verify(&paths).is_err());
            assert_eq!(fs::read(&paths.database).unwrap(), before);
        }
        fs::write(&key, good).unwrap();
        check(&paths);
        let mut damaged = before.clone();
        *damaged.last_mut().unwrap() ^= 1;
        fs::write(&paths.database, &damaged).unwrap();
        assert!(verify(&paths).is_err());
        assert!(backup(&paths).is_err());
        fs::remove_file(&paths.database).unwrap();
        assert!(protect(&paths).is_err());
        assert!(Workspace::open(&paths).is_err());
        assert!(!paths.database.exists());
    }
    #[test]
    fn local_backup_import_keeps_public_library_and_original_copy() {
        let temp = tempfile::tempdir().unwrap();
        let paths = WorkspacePaths::under(temp.path().join("active"));
        protect(&paths).unwrap();
        save(&paths);
        let copy = backup(&paths).unwrap();
        let before = fs::read(copy.join("private/workspace.sqlite3")).unwrap();
        fs::create_dir_all(&paths.library_dir).unwrap();
        let catalog = paths.library_dir.join("catalog.sqlite3");
        fs::write(&catalog, b"public fixture").unwrap();
        let w = Workspace::open(&paths).unwrap();
        let id = w.documents().unwrap()[0].id;
        w.remove_document(id).unwrap();
        drop(w);
        migration::import_into_empty(&copy, &paths.root).unwrap();
        check(&paths);
        assert_eq!(fs::read(catalog).unwrap(), b"public fixture");
        assert_eq!(
            fs::read(copy.join("private/workspace.sqlite3")).unwrap(),
            before
        );
    }

    #[test]
    fn refuses_busy_invalid_and_newer_plaintext() {
        let temp = tempfile::tempdir().unwrap();
        let paths = WorkspacePaths::under(temp.path().join("active"));
        save(&paths);
        let w = Workspace::open(&paths).unwrap();
        assert!(protect(&paths).is_err());
        assert_eq!(w.documents().unwrap().len(), 1);
        drop(w);
        Connection::open(&paths.database)
            .unwrap()
            .pragma_update(None, "user_version", 999)
            .unwrap();
        assert!(matches!(
            protect(&paths),
            Err(WorkspaceError::NewerDatabase)
        ));
        fs::write(&paths.database, b"not a database").unwrap();
        assert!(protect(&paths).is_err());
        assert_eq!(fs::read(&paths.database).unwrap(), b"not a database");
        assert!(!paths.private_dir.join(KEY).exists());
    }
}
