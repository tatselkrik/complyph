//! Private, local workspace data. This crate has no networking dependencies.

pub mod ai_review;
pub mod document_comparison;
pub mod document_history;
pub mod folder_watch;
pub mod migration;
#[cfg(windows)]
pub mod protection;
pub mod review_workflow;
#[cfg(test)]
mod snapshot_tests;
pub mod storage;
pub use review_workflow::{ReviewActionRequest, ReviewEvent, ReviewStatus, ReviewWorkflow};

use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use thiserror::Error;

const SCHEMA_VERSION: i32 = 7;

#[derive(Debug, Error)]
pub enum WorkspaceError {
    #[error("Local storage could not be accessed: {0}")]
    Io(#[from] std::io::Error),
    #[error("The local workspace database could not be read: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("The saved workspace settings could not be read: {0}")]
    Settings(#[from] serde_json::Error),
    #[error("{0}")]
    InvalidDocument(String),
    #[error("{0}")]
    InvalidReview(String),
    #[error(
        "This review or its tracking history changed. Refresh the history, check the latest status and submit again."
    )]
    ReviewConflict,
    #[error("This document history changed. Refresh it and choose the revision again.")]
    RevisionConflict,
    #[error("This workspace uses a newer database version. Open it with a newer ComplyPH release.")]
    NewerDatabase,
    #[error("The operating system did not provide a local application-data directory.")]
    MissingDataDirectory,
    #[error("{0}")]
    Location(#[from] complyph_paths::LocationError),
}

pub type Result<T> = std::result::Result<T, WorkspaceError>;

pub fn default_workspace_target() -> Result<PathBuf> {
    Ok(complyph_paths::storage_plan()?.preferred)
}

#[derive(Clone, Debug)]
pub struct WorkspacePaths {
    pub root: PathBuf,
    pub private_dir: PathBuf,
    pub database: PathBuf,
    pub library_dir: PathBuf,
}

impl WorkspacePaths {
    pub fn default_location() -> Result<Self> {
        migration::prepare(&complyph_paths::storage_plan()?)
    }

    pub fn under(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        let private_dir = root.join("private");
        Self {
            database: private_dir.join("workspace.sqlite3"),
            library_dir: root.join("library"),
            root,
            private_dir,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocumentKind {
    Pdf,
    Docx,
}

impl DocumentKind {
    pub fn format(self) -> complyph_extract::Format {
        match self {
            Self::Pdf => complyph_extract::Format::Pdf,
            Self::Docx => complyph_extract::Format::Docx,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Pdf => "PDF",
            Self::Docx => "DOCX",
        }
    }

    pub fn from_path(path: &Path) -> Option<Self> {
        match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "pdf" => Some(Self::Pdf),
            "docx" => Some(Self::Docx),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Document {
    pub id: i64,
    pub name: String,
    pub path: PathBuf,
    pub kind: DocumentKind,
    pub bytes: u64,
    pub added_at: i64,
    pub modified_at: Option<i64>,
}

impl Document {
    /// Inspect the original without registering it. SQLite assigns positive IDs on save.
    pub fn for_review(path: &Path) -> Result<Self> {
        let kind = DocumentKind::from_path(path).ok_or_else(|| {
            WorkspaceError::InvalidDocument("Choose a PDF or DOCX document.".to_owned())
        })?;
        let canonical = path.canonicalize()?;
        let metadata = canonical.metadata()?;
        if !metadata.is_file() {
            return Err(WorkspaceError::InvalidDocument(
                "Choose a document file, rather than a folder.".to_owned(),
            ));
        }
        canonical.to_str().ok_or_else(|| {
            WorkspaceError::InvalidDocument("This file path is not valid Unicode.".to_owned())
        })?;
        let name = path.file_name().and_then(|s| s.to_str()).ok_or_else(|| {
            WorkspaceError::InvalidDocument("The file name is not valid Unicode.".to_owned())
        })?;
        let modified_at = metadata.modified().ok().and_then(unix_seconds);
        Ok(Self {
            id: 0,
            name: name.to_owned(),
            path: canonical,
            kind,
            bytes: metadata.len(),
            added_at: 0,
            modified_at,
        })
    }

    pub fn is_unregistered(&self) -> bool {
        self.id == 0
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedExtraction {
    pub sha256: String,
    pub read_at: i64,
    pub report: complyph_extract::Report,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedReview {
    pub id: i64,
    pub document_id: i64,
    pub created_at: i64,
    pub review: complyph_checks::Review,
}

pub struct DocumentSnapshot {
    pub bytes: Vec<u8>,
    pub sha256: String,
    pub modified_at: Option<i64>,
}

/// Read a bounded snapshot locally. Hashes and private bytes never go to the updater.
pub fn document_snapshot(path: &Path) -> Result<DocumentSnapshot> {
    snapshot_with_observer(path, || {}, |_| {})
}

#[cfg(test)]
fn snapshot_after_read(path: &Path, after_read: impl FnOnce()) -> Result<DocumentSnapshot> {
    snapshot_with_observer(path, after_read, |_| {})
}

fn snapshot_with_observer(
    path: &Path,
    after_read: impl FnOnce(),
    after_chunk: impl FnMut(usize),
) -> Result<DocumentSnapshot> {
    snapshot_with_clock(path, after_read, after_chunk, change_time)
}

fn snapshot_with_clock<T: Eq>(
    path: &Path,
    after_read: impl FnOnce(),
    mut after_chunk: impl FnMut(usize),
    change_time: impl Fn(&fs::File) -> std::io::Result<T>,
) -> Result<DocumentSnapshot> {
    let mut file = complyph_paths::open_input_file(path)?;
    let identity = complyph_paths::FileIdentity::of(&file)?;
    let before = file.metadata()?;
    if !before.is_file() || before.len() > complyph_extract::MAX_INPUT_BYTES as u64 {
        return Err(WorkspaceError::InvalidDocument(
            "Choose a PDF or DOCX file of 32 MiB or less.".into(),
        ));
    }
    let original_change = change_time(&file)?;
    let mut bytes = Vec::new();
    file.by_ref()
        .take(complyph_extract::MAX_INPUT_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    after_read();
    // A same-length in-place save can restore the original timestamp. Compare
    // against the same open file before the final metadata and pathname checks.
    let changed = || {
        WorkspaceError::InvalidDocument(
            "The document changed while being read. Save it and try again.".into(),
        )
    };
    if bytes.len() as u64 != before.len() {
        return Err(changed());
    }
    file.rewind()?;
    let mut buffer = [0; 32 * 1024];
    for (index, chunk) in bytes.chunks(buffer.len()).enumerate() {
        let actual = &mut buffer[..chunk.len()];
        match file.read_exact(actual) {
            Ok(()) if actual == chunk => {}
            Ok(()) => return Err(changed()),
            Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => {
                return Err(changed());
            }
            Err(error) => return Err(error.into()),
        }
        after_chunk(index);
    }
    let after = file.metadata()?;
    if complyph_paths::FileIdentity::at(path)? != identity
        || after.len() != before.len()
        || before.modified().ok() != after.modified().ok()
        || change_time(&file)? != original_change
    {
        return Err(changed());
    }
    Ok(DocumentSnapshot {
        sha256: format!("{:x}", Sha256::digest(&bytes)),
        bytes,
        modified_at: after.modified().ok().and_then(unix_seconds),
    })
}

// A writer can restore mtime after editing a chunk we already compared.
// Query the same handle's change time, never creation time or last access.
// Filesystem timestamp granularity still limits this extra check.
#[cfg(unix)]
fn change_time(file: &fs::File) -> std::io::Result<(i64, i64)> {
    use std::os::unix::fs::MetadataExt;
    let metadata = file.metadata()?;
    Ok((metadata.ctime(), metadata.ctime_nsec()))
}

#[cfg(windows)]
fn change_time(file: &fs::File) -> std::io::Result<i64> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_BASIC_INFO, FileBasicInfo, GetFileInformationByHandleEx,
    };
    let mut info = FILE_BASIC_INFO::default();
    // SAFETY: the file is live and FileBasicInfo writes a FILE_BASIC_INFO of this size.
    if unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileBasicInfo,
            (&mut info as *mut FILE_BASIC_INFO).cast(),
            std::mem::size_of::<FILE_BASIC_INFO>() as u32,
        )
    } == 0
    {
        return Err(std::io::Error::last_os_error());
    }
    Ok(info.ChangeTime)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub remember_page: bool,
    pub last_page: String,
    pub show_full_paths: bool,
    #[serde(default)]
    pub dark_mode: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            remember_page: true,
            last_page: "review".to_owned(),
            show_full_paths: false,
            dark_mode: false,
        }
    }
}

pub struct Workspace {
    connection: Connection,
    reading_context_cache: review_workflow::ReadingContextCache,
    _database: complyph_paths::FileGuard,
}

fn enable_wal(connection: &Connection) -> rusqlite::Result<()> {
    let started = Instant::now();
    loop {
        match connection.pragma_update(None, "journal_mode", "WAL") {
            // SQLite can skip its busy handler when a journal-mode lock upgrade
            // would deadlock another connection. Retry this idempotent pragma
            // after releasing its statement; never replay schema migrations.
            Err(rusqlite::Error::SqliteFailure(error, _))
                if error.code == rusqlite::ErrorCode::DatabaseBusy
                    && started.elapsed() < Duration::from_secs(5) =>
            {
                std::thread::sleep(Duration::from_millis(10));
            }
            result => return result,
        }
    }
}

impl Workspace {
    pub fn open(paths: &WorkspacePaths) -> Result<Self> {
        complyph_paths::require_local_storage(&paths.root)?;
        complyph_paths::require_local_storage(&paths.database)?;
        complyph_paths::secure_directory(&paths.root)?;
        #[cfg(windows)]
        protection::check_pair(&paths.database)?;
        let database = complyph_paths::protected_file(&paths.database)?;
        let mut connection = database.open_database(|path| -> Result<_> {
            Ok(Connection::open_with_flags(
                path,
                OpenFlags::default() | OpenFlags::SQLITE_OPEN_NOFOLLOW,
            )?)
        })?;
        #[cfg(windows)]
        protection::unlock(&connection, &database)?;
        connection.busy_timeout(Duration::from_secs(5))?;
        // Serialize schema inspection with migrations, including concurrent first opens.
        let transaction =
            connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let version: i32 = transaction.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version > SCHEMA_VERSION {
            return Err(WorkspaceError::NewerDatabase);
        }
        if version == 0 {
            transaction.execute_batch(
                "CREATE TABLE documents (
                    id INTEGER PRIMARY KEY,
                    path TEXT NOT NULL UNIQUE,
                    name TEXT NOT NULL,
                    kind TEXT NOT NULL CHECK(kind IN ('PDF', 'DOCX')),
                    bytes INTEGER NOT NULL CHECK(bytes >= 0),
                    added_at INTEGER NOT NULL,
                    modified_at INTEGER
                );
                CREATE TABLE preferences (
                    id INTEGER PRIMARY KEY CHECK(id = 1),
                    value TEXT NOT NULL
                );
                CREATE INDEX documents_by_added ON documents(added_at DESC, id DESC);
                PRAGMA user_version = 1;",
            )?;
        }
        if version < 2 {
            transaction.execute_batch(
                "CREATE TABLE document_extractions (
                    document_id INTEGER PRIMARY KEY REFERENCES documents(id) ON DELETE CASCADE,
                    value TEXT NOT NULL
                );
                PRAGMA user_version = 2;",
            )?;
        }
        if version < 3 {
            transaction.execute_batch(
                "CREATE TABLE review_runs (
                id INTEGER PRIMARY KEY,
                document_id INTEGER NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
                created_at INTEGER NOT NULL,
                value TEXT NOT NULL
            ); PRAGMA user_version = 3;",
            )?;
        }
        if version < 4 {
            review_workflow::migrate(&transaction)?;
        }
        if version < 5 {
            folder_watch::migrate(&transaction)?;
        }
        if version < 6 {
            document_history::migrate(&transaction)?;
        }
        if version < 7 {
            ai_review::migrate(&transaction)?;
        }
        transaction.commit()?;
        enable_wal(&connection)?;
        connection.pragma_update(None, "foreign_keys", "ON")?;
        database.check_database_files()?;
        Ok(Self {
            connection,
            reading_context_cache: Default::default(),
            _database: database,
        })
    }

    /// Register a reference to an existing file. Never copy, alter, or upload it.
    /// Text extraction is a separate, explicit local operation.
    pub fn register_document(&self, path: &Path) -> Result<Document> {
        let input = Document::for_review(path)?;
        self.register_input(&input)
    }

    fn register_input(&self, input: &Document) -> Result<Document> {
        let path_text = input.path.to_str().ok_or_else(|| {
            WorkspaceError::InvalidDocument("This file path is not valid Unicode.".to_owned())
        })?;
        let bytes = i64::try_from(input.bytes).map_err(|_| {
            WorkspaceError::InvalidDocument("This file is too large to register.".to_owned())
        })?;
        // Folder intake already owns a transaction; keep membership in that same commit.
        let transaction = if self.connection.is_autocommit() {
            Some(self.connection.unchecked_transaction()?)
        } else {
            None
        };
        let tx: &Connection = transaction.as_ref().map_or(&self.connection, |tx| tx);
        tx.execute(
            "INSERT INTO documents (path, name, kind, bytes, added_at, modified_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(path) DO UPDATE SET
                name = excluded.name, kind = excluded.kind,
                bytes = excluded.bytes, modified_at = excluded.modified_at",
            params![
                path_text,
                input.name,
                input.kind.label(),
                bytes,
                now(),
                input.modified_at
            ],
        )?;
        let document = tx
            .query_row(
                "SELECT id, name, path, kind, bytes, added_at, modified_at
                 FROM documents WHERE path = ?1",
                [path_text],
                document_from_row,
            )
            .map_err(WorkspaceError::from)?;
        document_history::ensure_group(tx, &document)?;
        if let Some(transaction) = transaction {
            transaction.commit()?;
        }
        Ok(document)
    }

    pub fn documents(&self) -> Result<Vec<Document>> {
        let mut statement = self.connection.prepare(
            "SELECT id, name, path, kind, bytes, added_at, modified_at
             FROM documents ORDER BY added_at DESC, id DESC",
        )?;
        let rows = statement.query_map([], document_from_row)?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(Into::into)
    }

    pub fn extraction(&self, id: i64) -> Result<Option<SavedExtraction>> {
        let value: Option<String> = self
            .connection
            .query_row(
                "SELECT value FROM document_extractions WHERE document_id = ?1",
                [id],
                |row| row.get(0),
            )
            .optional()?;
        value
            .map(|value| serde_json::from_str(&value))
            .transpose()
            .map_err(Into::into)
    }

    /// Call only after confirming that the original still matches the parsed snapshot.
    pub fn save_extraction(
        &self,
        document: &Document,
        snapshot: &DocumentSnapshot,
        report: complyph_extract::Report,
    ) -> Result<SavedExtraction> {
        if format!("{:x}", Sha256::digest(&snapshot.bytes)) != snapshot.sha256 {
            return Err(WorkspaceError::InvalidDocument(
                "The parsed file snapshot failed its integrity check.".into(),
            ));
        }
        let saved = SavedExtraction {
            sha256: snapshot.sha256.clone(),
            read_at: now(),
            report,
        };
        let transaction = self.connection.unchecked_transaction()?;
        Self::store_reading(&transaction, document, snapshot, &saved)?;
        transaction.commit()?;
        Ok(saved)
    }

    fn store_reading(
        transaction: &Connection,
        document: &Document,
        snapshot: &DocumentSnapshot,
        saved: &SavedExtraction,
    ) -> Result<()> {
        let value = serde_json::to_string(saved)?;
        let updated = transaction.execute(
            "UPDATE documents SET bytes = ?1, modified_at = ?2 WHERE id = ?3 AND path = ?4",
            params![
                snapshot.bytes.len() as i64,
                snapshot.modified_at,
                document.id,
                document.path.to_str()
            ],
        )?;
        if updated != 1 {
            return Err(WorkspaceError::InvalidDocument(
                "This document entry is no longer available. Reopen it before reading.".into(),
            ));
        }
        document_history::retain_reading(transaction, document, saved)?;
        transaction.execute(
            "INSERT INTO document_extractions(document_id, value) VALUES (?1, ?2)
            ON CONFLICT(document_id) DO UPDATE SET value = excluded.value",
            params![document.id, value],
        )?;
        Ok(())
    }

    /// One user decision, one transaction. A failed save must not leave even a
    /// filename, a new group or a replacement cache behind.
    fn with_kept_reading<T>(
        &self,
        input: &Document,
        reading: &SavedExtraction,
        finish: impl FnOnce(&Connection, Document) -> Result<T>,
    ) -> Result<T> {
        if reading.report.status != complyph_extract::Status::Ready {
            return Err(WorkspaceError::InvalidDocument(
                "Read the document successfully before saving.".into(),
            ));
        }
        let current = document_snapshot(&input.path)?;
        if current.sha256 != reading.sha256 {
            return Err(WorkspaceError::InvalidDocument(
                "The original changed. Read it again before saving.".into(),
            ));
        }
        let tx = self.connection.unchecked_transaction()?;
        let mut document = if input.is_unregistered() {
            self.register_input(input)?
        } else {
            input.clone()
        };
        document.bytes = current.bytes.len() as u64;
        document.modified_at = current.modified_at;
        Self::store_reading(&tx, &document, &current, reading)?;
        let result = finish(&tx, document)?;
        tx.commit()?;
        Ok(result)
    }

    pub fn keep_reading(&self, input: &Document, reading: &SavedExtraction) -> Result<Document> {
        self.with_kept_reading(input, reading, |_, document| Ok(document))
    }

    pub fn keep_review(
        &self,
        input: &Document,
        reading: &SavedExtraction,
        review: complyph_checks::Review,
    ) -> Result<SavedReview> {
        self.with_kept_reading(input, reading, |tx, document| {
            Self::insert_review(tx, document.id, review, Some(reading))
        })
    }

    /// Removes the reference and cached text. The original document is untouched.
    pub fn remove_document(&self, id: i64) -> Result<()> {
        let tx = self.connection.unchecked_transaction()?;
        tx.execute("DELETE FROM documents WHERE id = ?1", [id])?;
        document_history::remove_empty_groups(&tx)?;
        tx.commit()?;
        self.reading_context_cache.clear();
        Ok(())
    }

    pub fn save_review(
        &self,
        document_id: i64,
        review: complyph_checks::Review,
    ) -> Result<SavedReview> {
        self.save_review_internal(document_id, review, None)
    }
    /// Bind a new review to the exact reading used, even if another window refreshes the cache.
    pub fn save_review_for_reading(
        &self,
        document_id: i64,
        reading: &SavedExtraction,
        review: complyph_checks::Review,
    ) -> Result<SavedReview> {
        self.save_review_internal(document_id, review, Some(reading))
    }
    fn save_review_internal(
        &self,
        document_id: i64,
        review: complyph_checks::Review,
        reading: Option<&SavedExtraction>,
    ) -> Result<SavedReview> {
        let tx = self.connection.unchecked_transaction()?;
        let saved = Self::insert_review(&tx, document_id, review, reading)?;
        tx.commit()?;
        Ok(saved)
    }

    fn insert_review(
        tx: &Connection,
        document_id: i64,
        review: complyph_checks::Review,
        reading: Option<&SavedExtraction>,
    ) -> Result<SavedReview> {
        let saved = SavedReview {
            id: 0,
            document_id,
            created_at: now(),
            review,
        };
        tx.execute(
            "INSERT INTO review_runs(document_id,created_at,value) VALUES (?1,?2,?3)",
            params![
                document_id,
                saved.created_at,
                serde_json::to_string(&saved.review)?
            ],
        )?;
        let saved = SavedReview {
            id: tx.last_insert_rowid(),
            ..saved
        };
        document_history::bind_review(tx, &saved, reading)?;
        Ok(saved)
    }
    pub fn reviews(&self) -> Result<Vec<SavedReview>> {
        self.recent_reviews(-1)
    }
    /// Read one snapshot for the dashboard without loading the review archive.
    pub fn latest_review(&self) -> Result<Option<SavedReview>> {
        Ok(self.recent_reviews(1)?.pop())
    }
    fn recent_reviews(&self, limit: i64) -> Result<Vec<SavedReview>> {
        let mut statement = self.connection.prepare(
            "SELECT id,document_id,created_at,value FROM review_runs ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = statement.query_map([limit], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?;
        rows.map(|r| {
            let (id, document_id, created_at, value) = r?;
            Ok(SavedReview {
                id,
                document_id,
                created_at,
                review: serde_json::from_str(&value)?,
            })
        })
        .collect()
    }

    pub fn preferences(&self) -> Result<Preferences> {
        let value: Option<String> = self
            .connection
            .query_row("SELECT value FROM preferences WHERE id = 1", [], |r| {
                r.get(0)
            })
            .optional()?;
        value
            .map(|value| serde_json::from_str(&value))
            .transpose()
            .map(|value| value.unwrap_or_default())
            .map_err(Into::into)
    }

    pub fn save_preferences(&self, preferences: &Preferences) -> Result<()> {
        let value = serde_json::to_string(preferences)?;
        self.connection.execute(
            "INSERT INTO preferences (id, value) VALUES (1, ?1)
             ON CONFLICT(id) DO UPDATE SET value = CASE WHEN json_valid(preferences.value)
             THEN json_patch(preferences.value,excluded.value) ELSE excluded.value END",
            [value],
        )?;
        Ok(())
    }
}

fn document_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Document> {
    let kind: String = row.get(3)?;
    let kind = match kind.as_str() {
        "PDF" => DocumentKind::Pdf,
        "DOCX" => DocumentKind::Docx,
        _ => return Err(rusqlite::Error::InvalidQuery),
    };
    Ok(Document {
        id: row.get(0)?,
        name: row.get(1)?,
        path: PathBuf::from(row.get::<_, String>(2)?),
        kind,
        bytes: row.get::<_, i64>(4)? as u64,
        added_at: row.get(5)?,
        modified_at: row.get(6)?,
    })
}

pub fn now() -> i64 {
    unix_seconds(SystemTime::now()).unwrap_or(0)
}

fn unix_seconds(time: SystemTime) -> Option<i64> {
    time.duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_one_upgrade_preserves_records_preferences_and_caches_text_privately() {
        let temp = tempfile::TempDir::new().unwrap();
        let paths = WorkspacePaths::under(temp.path().join("data"));
        // Match app-created ownership even on an elevated Windows test runner.
        complyph_paths::secure_directory(&paths.root).unwrap();
        complyph_paths::secure_directory(&paths.private_dir).unwrap();
        let original = temp.path().join("Synthetic.pdf");
        let bytes = include_bytes!("../../../examples/Synthetic employment.pdf");
        fs::write(&original, bytes).unwrap();
        let db = Connection::open(&paths.database).unwrap();
        db.execute_batch("CREATE TABLE documents(id INTEGER PRIMARY KEY,path TEXT UNIQUE,name TEXT,kind TEXT,bytes INTEGER,added_at INTEGER,modified_at INTEGER);
            CREATE TABLE preferences(id INTEGER PRIMARY KEY,value TEXT); PRAGMA user_version=1;").unwrap();
        db.execute(
            "INSERT INTO documents VALUES(7,?1,'Synthetic.pdf','PDF',?2,42,NULL)",
            params![original.to_str(), bytes.len() as i64],
        )
        .unwrap();
        let preferences = Preferences {
            last_page: "documents".into(),
            show_full_paths: true,
            ..Default::default()
        };
        db.execute(
            "INSERT INTO preferences VALUES(1,?1)",
            [serde_json::to_string(&preferences).unwrap()],
        )
        .unwrap();
        drop(db);
        let workspace = Workspace::open(&paths).unwrap();
        let document = workspace.documents().unwrap().remove(0);
        assert_eq!(document.id, 7);
        assert_eq!(document.added_at, 42);
        assert_eq!(workspace.preferences().unwrap(), preferences);
        assert!(workspace.extraction(7).unwrap().is_none());
        let snapshot = document_snapshot(&original).unwrap();
        let report = complyph_extract::extract(complyph_extract::Format::Pdf, &snapshot.bytes);
        let saved = workspace
            .save_extraction(&document, &snapshot, report)
            .unwrap();
        drop(workspace);
        let workspace = Workspace::open(&paths).unwrap();
        assert_eq!(
            workspace.extraction(7).unwrap().unwrap().sha256,
            saved.sha256
        );
        assert!(
            workspace.extraction(7).unwrap().unwrap().report.units[1]
                .text
                .contains("PAGE-TWO-TERMS")
        );
        assert!(!paths.library_dir.exists());
        workspace.remove_document(7).unwrap();
        assert!(workspace.extraction(7).unwrap().is_none());
        assert_eq!(fs::read(&original).unwrap(), bytes);
    }

    #[test]
    fn wal_transition_waits_for_a_competing_read_transaction() {
        let temp = tempfile::TempDir::new().unwrap();
        let path = temp.path().join("synthetic.sqlite3");
        let connection = Connection::open(&path).unwrap();
        connection.busy_timeout(Duration::ZERO).unwrap();
        connection.execute_batch("CREATE TABLE evidence(value TEXT); INSERT INTO evidence VALUES('synthetic original');").unwrap();
        let reader = Connection::open(&path).unwrap();
        reader
            .execute_batch("BEGIN; SELECT * FROM evidence;")
            .unwrap();
        let error = connection
            .pragma_update(None, "journal_mode", "WAL")
            .unwrap_err();
        assert_eq!(
            error.sqlite_error_code(),
            Some(rusqlite::ErrorCode::DatabaseBusy)
        );
        let release = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            reader.execute_batch("COMMIT").unwrap();
        });
        enable_wal(&connection).unwrap();
        release.join().unwrap();
        assert_eq!(
            connection
                .query_row("PRAGMA journal_mode", [], |row| row.get::<_, String>(0))
                .unwrap(),
            "wal"
        );
        assert_eq!(
            connection
                .query_row("SELECT value FROM evidence", [], |row| row
                    .get::<_, String>(0))
                .unwrap(),
            "synthetic original"
        );
    }

    #[test]
    fn simultaneous_private_migrations_do_not_duplicate_or_lose_entries() {
        let temp = tempfile::TempDir::new().unwrap();
        for trial in 0..24 {
            let paths = WorkspacePaths::under(temp.path().join(trial.to_string()));
            let ready = std::sync::Arc::new(std::sync::Barrier::new(4));
            let handles: Vec<_> = (0..4)
                .map(|_| {
                    let paths = paths.clone();
                    let ready = ready.clone();
                    std::thread::spawn(move || {
                        ready.wait();
                        let workspace = Workspace::open(&paths).unwrap();
                        assert_eq!(
                            workspace
                                .connection
                                .query_row("PRAGMA journal_mode", [], |row| row.get::<_, String>(0))
                                .unwrap(),
                            "wal"
                        );
                        workspace.documents().unwrap()
                    })
                })
                .collect();
            for handle in handles {
                assert!(handle.join().unwrap().is_empty());
            }
        }
    }

    #[test]
    fn renamed_app_reopens_legacy_documents_and_preferences() {
        let temp = tempfile::TempDir::new().unwrap();
        let legacy = WorkspacePaths::under(temp.path().join("LaborLens PH"));
        let document = temp.path().join("Original.pdf");
        fs::write(&document, b"synthetic original").unwrap();
        let workspace = Workspace::open(&legacy).unwrap();
        workspace.register_document(&document).unwrap();
        let preferences = Preferences {
            show_full_paths: true,
            last_page: "documents".into(),
            ..Preferences::default()
        };
        workspace.save_preferences(&preferences).unwrap();
        drop(workspace);
        let discovered =
            WorkspacePaths::under(complyph_paths::data_root_under(temp.path()).unwrap());
        let reopened = Workspace::open(&discovered).unwrap();
        assert_eq!(reopened.documents().unwrap().len(), 1);
        assert_eq!(reopened.preferences().unwrap(), preferences);
        assert_eq!(fs::read(document).unwrap(), b"synthetic original");
        assert!(!temp.path().join("ComplyPH").exists());
    }
    use tempfile::TempDir;

    #[test]
    fn document_references_and_preferences_survive_reopening() {
        let temp = TempDir::new().unwrap();
        let paths = WorkspacePaths::under(temp.path().join("data"));
        let original = temp.path().join("Synthetic contract.DOCX");
        fs::write(&original, b"synthetic fixture; extraction is not performed").unwrap();
        let expected = Preferences {
            dark_mode: true,
            show_full_paths: true,
            last_page: "documents".into(),
            ..Default::default()
        };
        {
            let workspace = Workspace::open(&paths).unwrap();
            let document = workspace.register_document(&original).unwrap();
            assert_eq!(document.kind, DocumentKind::Docx);
            workspace.save_preferences(&expected).unwrap();
        }
        let workspace = Workspace::open(&paths).unwrap();
        assert_eq!(workspace.documents().unwrap().len(), 1);
        assert_eq!(workspace.preferences().unwrap(), expected);
        assert_eq!(
            fs::read(&original).unwrap(),
            b"synthetic fixture; extraction is not performed"
        );
    }

    #[test]
    fn registering_the_same_path_refreshes_metadata_without_duplicates() {
        let temp = TempDir::new().unwrap();
        let workspace = Workspace::open(&WorkspacePaths::under(temp.path().join("data"))).unwrap();
        let original = temp.path().join("Synthetic.pdf");
        fs::write(&original, b"one").unwrap();
        let first = workspace.register_document(&original).unwrap();
        fs::write(&original, b"a larger fixture").unwrap();
        let second = workspace.register_document(&original).unwrap();
        assert_eq!(first.id, second.id);
        assert_eq!(first.added_at, second.added_at);
        assert_eq!(second.bytes, 16);
        assert_eq!(workspace.documents().unwrap().len(), 1);
    }

    #[test]
    fn unsupported_or_missing_documents_do_not_create_records() {
        let temp = TempDir::new().unwrap();
        let workspace = Workspace::open(&WorkspacePaths::under(temp.path().join("data"))).unwrap();
        let original = temp.path().join("Synthetic.txt");
        fs::write(&original, b"fixture").unwrap();
        assert!(workspace.register_document(&original).is_err());
        assert!(
            workspace
                .register_document(&temp.path().join("missing.pdf"))
                .is_err()
        );
        let folder = temp.path().join("folder.pdf");
        fs::create_dir(&folder).unwrap();
        assert!(workspace.register_document(&folder).is_err());
        assert!(workspace.documents().unwrap().is_empty());
    }

    #[test]
    fn removing_a_record_preserves_the_original_file() {
        let temp = TempDir::new().unwrap();
        let workspace = Workspace::open(&WorkspacePaths::under(temp.path().join("data"))).unwrap();
        let original = temp.path().join("Synthetic.pdf");
        fs::write(&original, b"keep this fixture").unwrap();
        let document = workspace.register_document(&original).unwrap();
        workspace.remove_document(document.id).unwrap();
        assert!(workspace.documents().unwrap().is_empty());
        assert_eq!(fs::read(&original).unwrap(), b"keep this fixture");
    }

    #[test]
    fn newer_databases_are_rejected_without_modification() {
        let temp = TempDir::new().unwrap();
        let paths = WorkspacePaths::under(temp.path().join("data"));
        drop(Workspace::open(&paths).unwrap());
        let connection = Connection::open(&paths.database).unwrap();
        connection.pragma_update(None, "user_version", 99).unwrap();
        assert!(matches!(
            Workspace::open(&paths),
            Err(WorkspaceError::NewerDatabase)
        ));
        assert_eq!(
            connection
                .query_row("PRAGMA user_version", [], |r| r.get::<_, i32>(0))
                .unwrap(),
            99
        );
    }

    #[test]
    fn existing_preferences_keep_the_light_theme() {
        let prefs: Preferences = serde_json::from_str(
            r#"{"remember_page":false,"last_page":"library","show_full_paths":true}"#,
        )
        .unwrap();
        assert!(!prefs.dark_mode && prefs.show_full_paths && !prefs.remember_page);
        assert_eq!(prefs.last_page, "library");
    }

    #[test]
    fn malformed_saved_preferences_are_reported_instead_of_overwritten() {
        let temp = TempDir::new().unwrap();
        let paths = WorkspacePaths::under(temp.path().join("data"));
        let workspace = Workspace::open(&paths).unwrap();
        workspace
            .connection
            .execute("INSERT INTO preferences VALUES (1, 'broken')", [])
            .unwrap();
        assert!(matches!(
            workspace.preferences(),
            Err(WorkspaceError::Settings(_))
        ));
        let stored: String = workspace
            .connection
            .query_row("SELECT value FROM preferences", [], |r| r.get(0))
            .unwrap();
        assert_eq!(stored, "broken");
    }
    #[test]
    fn one_time_readings_require_a_matching_original_and_an_atomic_save() {
        let temp = tempfile::tempdir().unwrap();
        let paths = WorkspacePaths::under(temp.path().join("workspace"));
        let original = temp.path().join("synthetic.docx");
        let bytes = include_bytes!("../../../examples/Synthetic labour issues.docx");
        fs::write(&original, bytes).unwrap();
        let workspace = Workspace::open(&paths).unwrap();
        let input = Document::for_review(&original).unwrap();
        let snapshot = document_snapshot(&input.path).unwrap();
        let reading = SavedExtraction {
            sha256: snapshot.sha256,
            read_at: now(),
            report: complyph_extract::extract(input.kind.format(), &snapshot.bytes),
        };
        let review = complyph_checks::review(&reading.report, &reading.sha256, Default::default());
        assert!(input.is_unregistered());
        assert!(workspace.documents().unwrap().is_empty());
        fs::write(&original, b"changed").unwrap();
        assert!(workspace.keep_reading(&input, &reading).is_err());
        assert!(
            workspace
                .keep_review(&input, &reading, review.clone())
                .is_err()
        );
        fs::write(&original, bytes).unwrap();
        let mut invalid = review.clone();
        invalid.document_sha256 = "mismatched".into();
        assert!(matches!(
            workspace.keep_review(&input, &reading, invalid.clone()),
            Err(WorkspaceError::InvalidReview(_))
        ));
        assert!(workspace.documents().unwrap().is_empty());
        assert!(workspace.reviews().unwrap().is_empty());

        let saved = workspace.keep_reading(&input, &reading).unwrap();
        assert!(!saved.is_unregistered());
        assert!(workspace.reviews().unwrap().is_empty());
        let mut different = reading.clone();
        different.report.summary.push_str(" alternate method");
        assert!(workspace.keep_review(&saved, &different, invalid).is_err());
        assert_eq!(
            workspace.extraction(saved.id).unwrap().unwrap().report,
            reading.report
        );
        let result = workspace.keep_review(&input, &reading, review).unwrap();
        drop(workspace);
        let workspace = Workspace::open(&paths).unwrap();
        assert_eq!(workspace.documents().unwrap().len(), 1);
        assert_eq!(workspace.reviews().unwrap().len(), 1);
        let history = workspace.document_history(saved.id).unwrap();
        assert_eq!(history.versions.len(), 1);
        assert_eq!(history.versions[0].readings.len(), 1);
        assert_eq!(
            workspace
                .reading_for_review(result.id)
                .unwrap()
                .unwrap()
                .saved
                .report,
            reading.report
        );
        workspace.remove_document(saved.id).unwrap();
        assert!(workspace.keep_reading(&saved, &reading).is_err());
        assert!(workspace.documents().unwrap().is_empty());
    }

    #[test]
    fn reports_persist_evidence_and_cascade_only_after_removing_reference() {
        let temp = tempfile::tempdir().unwrap();
        let paths = WorkspacePaths::under(temp.path().join("workspace"));
        let original = temp.path().join("synthetic.pdf");
        fs::write(&original, b"original unchanged").unwrap();
        let workspace = Workspace::open(&paths).unwrap();
        let document = workspace.register_document(&original).unwrap();
        let report = complyph_extract::Report::failure(
            complyph_extract::Format::Pdf,
            complyph_extract::Status::NeedsOcr,
            "synthetic scan",
        );
        let review = complyph_checks::review(
            &report,
            "synthetic-hash",
            complyph_checks::Context::default(),
        );
        assert!(workspace.latest_review().unwrap().is_none());
        workspace.save_review(document.id, review.clone()).unwrap();
        let saved = workspace.save_review(document.id, review).unwrap();
        drop(workspace);
        let workspace = Workspace::open(&paths).unwrap();
        let reports = workspace.reviews().unwrap();
        assert_eq!(reports.len(), 2);
        assert_eq!(workspace.latest_review().unwrap().unwrap().id, saved.id);
        assert_eq!(reports[0].id, saved.id);
        assert_eq!(reports[0].review.document_sha256, "synthetic-hash");
        assert_eq!(
            reports[0].review.findings[0].outcome,
            complyph_checks::Outcome::NeedsContext
        );
        workspace.remove_document(document.id).unwrap();
        assert!(workspace.reviews().unwrap().is_empty());
        assert_eq!(fs::read(original).unwrap(), b"original unchanged");
    }
}
