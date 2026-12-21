//! User-directed removal of saved document history. Never opens a referenced file.
use crate::{Result, Workspace, WorkspaceError, document_history, now};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Retention {
    #[default]
    Keep,
    Week,
    Month,
    Quarter,
}

impl Retention {
    pub fn days(self) -> Option<i64> {
        match self {
            Self::Keep => None,
            Self::Week => Some(7),
            Self::Month => Some(30),
            Self::Quarter => Some(90),
        }
    }

    pub fn expired(self, last_saved: i64, at: i64) -> bool {
        last_saved > 0
            && self
                .days()
                .is_some_and(|days| at.saturating_sub(last_saved) >= days * 86400)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedEntry {
    pub id: i64,
    pub name: String,
    pub last_saved: i64,
    pub bytes: u64,
    pub readings: u32,
    pub reviews: u32,
    pub notes: u32,
    pub ai_reviews: u32,
}

#[derive(Debug)]
pub struct Storage {
    pub database_bytes: u64,
    pub reusable_bytes: u64,
    pub entries: Vec<SavedEntry>,
    pub retention: Retention,
    revision: (i64, u64),
}

// Count content bytes, not the original file size. Keep each history independent,
// including multiple saved readings of the same version and their current cache.
const ENTRIES: &str = r#"
WITH activity(doc, stamp, bytes, kind) AS (
    SELECT id, added_at, octet_length(path)+octet_length(name), 'reference' FROM documents
    UNION ALL SELECT document_id,json_extract(value,'$.read_at'),octet_length(value),'cache' FROM document_extractions
    UNION ALL SELECT document_id,captured_at,octet_length(name)+octet_length(sha256),'version' FROM document_versions
    UNION ALL SELECT v.document_id,r.read_at,octet_length(r.value),'reading'
        FROM document_readings r JOIN document_versions v ON v.id=r.version_id
    UNION ALL SELECT document_id,created_at,octet_length(value),'review' FROM review_runs
    UNION ALL SELECT r.document_id,a.created_at,octet_length(a.note)+octet_length(a.reviewer),'note'
        FROM review_actions a JOIN review_runs r ON r.id=a.review_id
    UNION ALL SELECT document_id,created_at,0,'link' FROM document_link_events
    UNION ALL SELECT document_id,created_at,octet_length(value),'ai' FROM ai_review_runs
    UNION ALL SELECT r.document_id,c.completed_at,octet_length(c.value),'result'
        FROM ai_review_completions c JOIN ai_review_runs r ON r.id=c.run_id
)
SELECT d.id,d.name,
       CASE WHEN min(CASE WHEN typeof(stamp)='integer' AND stamp>0 THEN 1 ELSE 0 END) THEN max(stamp) ELSE 0 END,
       sum(activity.bytes),sum(activity.kind='reading'),sum(activity.kind='review'),sum(activity.kind='note'),sum(activity.kind='ai')
FROM documents d JOIN activity ON doc=d.id
GROUP BY d.id ORDER BY 3 ASC,d.id"#;

fn entries(db: &Connection) -> Result<Vec<SavedEntry>> {
    let mut query = db.prepare(ENTRIES)?;
    let rows = query.query_map([], |r| {
        Ok(SavedEntry {
            id: r.get(0)?,
            name: r.get(1)?,
            last_saved: r.get(2)?,
            bytes: r.get::<_, i64>(3)?.unsigned_abs(),
            readings: r.get(4)?,
            reviews: r.get(5)?,
            notes: r.get(6)?,
            ai_reviews: r.get(7)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn revision(db: &Connection) -> Result<(i64, u64)> {
    Ok((
        db.query_row("PRAGMA data_version", [], |r| r.get(0))?,
        db.total_changes(),
    ))
}

// Only the confirmation flow writes this preference. Unsupported values never imply consent.
fn policy(db: &Connection) -> Result<Retention> {
    let value = db
        .query_row("SELECT value FROM preferences WHERE id=1", [], |r| {
            r.get::<_, String>(0)
        })
        .optional()?;
    let days = value
        .and_then(|v| serde_json::from_str::<serde_json::Value>(&v).ok())
        .and_then(|v| v.get("retention_days").and_then(|n| n.as_i64()));
    Ok(match days {
        Some(7) => Retention::Week,
        Some(30) => Retention::Month,
        Some(90) => Retention::Quarter,
        _ => Retention::Keep,
    })
}

pub(super) fn disarm_import(db: &Connection) -> Result<()> {
    db.execute("UPDATE preferences SET value=json_remove(value,'$.retention_days')
        WHERE CASE WHEN json_valid(value) THEN json_type(value,'$.retention_days') IS NOT NULL ELSE 0 END",[])?;
    Ok(())
}

fn changed() -> WorkspaceError {
    WorkspaceError::InvalidDocument(
        "Saved work changed. Refresh storage and check the selection again.".into(),
    )
}

impl Workspace {
    pub fn storage(&self) -> Result<Storage> {
        let tx = self.connection.unchecked_transaction()?;
        let revision = revision(&tx)?;
        // SQLCipher returns cipher_page_size as text. Standard SQLite returns an integer.
        let size = match tx.query_row("PRAGMA page_size", [], |r| r.get(0))? {
            rusqlite::types::Value::Integer(n) => u32::try_from(n).ok(),
            rusqlite::types::Value::Text(s) => s.parse::<u32>().ok(),
            _ => None,
        }
        .ok_or(rusqlite::Error::InvalidQuery)? as u64;
        let pages: u64 = tx.query_row("PRAGMA page_count", [], |r| r.get::<_, u32>(0))? as u64;
        let free: u64 = tx.query_row("PRAGMA freelist_count", [], |r| r.get::<_, u32>(0))? as u64;
        let report = Storage {
            database_bytes: pages * size,
            reusable_bytes: free * size,
            retention: policy(&tx)?,
            entries: entries(&tx)?,
            revision,
        };
        tx.commit()?;
        Ok(report)
    }

    fn checked_storage(&self, shown: &Storage) -> Result<Transaction<'_>> {
        let tx = Transaction::new_unchecked(&self.connection, TransactionBehavior::Immediate)?;
        if revision(&tx)? != shown.revision
            || policy(&tx)? != shown.retention
            || entries(&tx)? != shown.entries
        {
            return Err(changed());
        }
        Ok(tx)
    }

    pub fn set_retention(&self, shown: &Storage, choice: Retention) -> Result<()> {
        let tx = self.checked_storage(shown)?;
        tx.execute(
            "INSERT INTO preferences(id,value) VALUES(1,json_object('retention_days',?1))
            ON CONFLICT(id) DO UPDATE SET value=json_set(preferences.value,'$.retention_days',?1)",
            [choice.days().unwrap_or(0)],
        )?;
        if policy(&tx)? != choice {
            return Err(changed());
        }
        tx.commit()?;
        Ok(())
    }

    pub fn remove_saved(&self, shown: &Storage, ids: &BTreeSet<i64>) -> Result<usize> {
        let tx = self.checked_storage(shown)?;
        if ids.is_empty()
            || shown.entries.iter().filter(|e| ids.contains(&e.id)).count() != ids.len()
        {
            return Err(changed());
        }
        self.delete_entries(tx, ids)
    }

    /// Called once by desktop startup, never by a reader, backup or diagnostic open.
    pub fn apply_retention(&self) -> Result<usize> {
        if policy(&self.connection)? == Retention::Keep {
            return Ok(0);
        }
        if complyph_paths::another_desktop_running()? {
            return Err(WorkspaceError::InvalidDocument(
                "Automatic cleanup skipped because another ComplyPH session is open.".into(),
            ));
        }
        self.expire_at(now())
    }

    fn expire_at(&self, at: i64) -> Result<usize> {
        let tx = Transaction::new_unchecked(&self.connection, TransactionBehavior::Immediate)?;
        let rule = policy(&tx)?;
        let ids = entries(&tx)?
            .into_iter()
            .filter(|e| rule.expired(e.last_saved, at))
            .map(|e| e.id)
            .collect();
        self.delete_entries(tx, &ids)
    }

    fn delete_entries(&self, tx: Transaction<'_>, ids: &BTreeSet<i64>) -> Result<usize> {
        if !ids.is_empty() {
            // If the removed file named a linked family, use a surviving sibling.
            // Never rename a different family during a partial cleanup.
            let mut rename = tx.prepare(
                "UPDATE document_groups SET title=COALESCE((
                SELECT d.name FROM document_group_members m JOIN documents d ON d.id=m.document_id
                WHERE m.group_id=document_groups.id AND d.id<>?1 ORDER BY d.id LIMIT 1),title)
                WHERE id=(SELECT group_id FROM document_group_members WHERE document_id=?1)
                  AND title=(SELECT name FROM documents WHERE id=?1)",
            )?;
            let mut delete = tx.prepare("DELETE FROM documents WHERE id=?1")?;
            for id in ids {
                rename.execute([id])?;
                if delete.execute([id])? != 1 {
                    return Err(changed());
                }
            }
            drop(delete);
            document_history::remove_empty_groups(&tx)?;
        }
        tx.commit()?;
        if !ids.is_empty() {
            self.reading_context_cache.clear();
        }
        Ok(ids.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Preferences, WorkspacePaths, migration};
    use std::fs;
    const DAY: i64 = 86400;
    const AT: i64 = 1_800_000_000;

    fn sample(paths: &WorkspacePaths, w: &Workspace, name: &str, days: i64) -> i64 {
        let path = paths.root.join(name);
        fs::write(&path, b"Synthetic original").unwrap();
        let id = w.register_document(&path).unwrap().id;
        w.connection
            .execute(
                "UPDATE documents SET added_at=?1 WHERE id=?2",
                [AT - days * DAY, id],
            )
            .unwrap();
        id
    }

    #[test]
    fn expiry_requires_consent_and_uses_saved_activity() {
        let temp = tempfile::tempdir().unwrap();
        let paths = WorkspacePaths::under(temp.path().join("active"));
        let w = Workspace::open(&paths).unwrap();
        let old = sample(&paths, &w, "old.pdf", 90);
        let fresh = sample(&paths, &w, "annotated.pdf", 120);
        let recent = sample(&paths, &w, "recent.pdf", 6);
        w.connection
            .execute(
                "INSERT INTO review_runs(id,document_id,created_at,value) VALUES(1,?1,?2,'{}')",
                [fresh, AT - 100 * DAY],
            )
            .unwrap();
        w.connection.execute("INSERT INTO review_actions(review_id,review_fingerprint,created_at,reviewer,note) VALUES(1,'fixture',?1,'Reviewer','Recent note')",[AT-DAY]).unwrap();
        assert_eq!(w.expire_at(AT).unwrap(), 0);
        for choice in [Retention::Week, Retention::Month, Retention::Quarter] {
            let days = choice.days().unwrap();
            assert!(choice.expired(AT - days * DAY, AT));
            assert!(!choice.expired(AT - days * DAY + 1, AT));
            assert!(!choice.expired(0, AT));
            assert!(!choice.expired(AT + DAY, AT));
            w.set_retention(&w.storage().unwrap(), choice).unwrap();
            w.save_preferences(&Preferences {
                dark_mode: true,
                ..Default::default()
            })
            .unwrap();
            assert_eq!(w.storage().unwrap().retention, choice);
        }
        drop(w);
        let w = Workspace::open(&paths).unwrap();
        assert_eq!(w.documents().unwrap().len(), 3);
        assert_eq!(w.expire_at(AT).unwrap(), 1);
        let report = w.storage().unwrap();
        assert!(report.entries.iter().all(|s| s.id != old));
        assert_eq!(report.entries[0].id, recent);
        assert_eq!(report.entries[1].last_saved, AT - DAY);
        assert_eq!(report.entries[1].notes, 1);
        assert_eq!(report.entries[1].reviews, 1);
        assert!(report.entries[1].bytes > report.entries[0].bytes);
        assert!(report.database_bytes > 0);
        assert_eq!(
            fs::read(paths.root.join("old.pdf")).unwrap(),
            b"Synthetic original"
        );
        w.set_retention(&report, Retention::Keep).unwrap();
        assert_eq!(w.expire_at(AT + 500 * DAY).unwrap(), 0);
        w.connection
            .execute(
                "UPDATE preferences SET value=json_set(value,'$.retention_days',1)",
                [],
            )
            .unwrap();
        assert_eq!(w.expire_at(AT + 500 * DAY).unwrap(), 0);
    }

    #[test]
    fn selected_removal_is_atomic_and_rejects_stale_selections() {
        let temp = tempfile::tempdir().unwrap();
        let paths = WorkspacePaths::under(temp.path().join("active"));
        let w = Workspace::open(&paths).unwrap();
        let a = sample(&paths, &w, "a.pdf", 80);
        let b = sample(&paths, &w, "b.pdf", 75);
        let selected = BTreeSet::from([a, b]);
        let before = w.storage().unwrap();
        let other = Workspace::open(&paths).unwrap();
        other.remove_document(b).unwrap();
        assert_eq!(sample(&paths, &other, "b.pdf", 75), b);
        assert!(w.remove_saved(&before, &selected).is_err());
        assert!(w.set_retention(&before, Retention::Week).is_err());
        w.connection.execute_batch("CREATE TEMP TRIGGER fail_delete BEFORE DELETE ON documents WHEN OLD.id=2 BEGIN SELECT RAISE(ABORT,'synthetic interruption'); END;").unwrap();
        assert!(w.remove_saved(&w.storage().unwrap(), &selected).is_err());
        assert_eq!(w.documents().unwrap().len(), 2);
        w.connection
            .execute_batch("DROP TRIGGER fail_delete")
            .unwrap();
        let view = w.storage().unwrap();
        assert!(w.remove_saved(&view, &BTreeSet::from([a, 99])).is_err());
        assert_eq!(w.remove_saved(&view, &BTreeSet::from([a])).unwrap(), 1);
        assert_eq!(w.documents().unwrap()[0].id, b);
        assert!(w.remove_saved(&view, &BTreeSet::from([b])).is_err());
    }

    #[test]
    fn clearing_a_linked_file_removes_its_readings_and_ai_history_only() {
        let temp = tempfile::tempdir().unwrap();
        let paths = WorkspacePaths::under(temp.path().join("active"));
        let w = Workspace::open(&paths).unwrap();
        let a = sample(&paths, &w, "first.pdf", 95);
        let b = sample(&paths, &w, "second.pdf", 95);
        w.link_document_revision(&document_history::RevisionLinkRequest {
            document_id: a,
            revised_document_id: b,
            expected_group_id: w.document_history(a).unwrap().group_id,
            expected_revision_group_id: w.document_history(b).unwrap().group_id,
        })
        .unwrap();
        w.connection.execute_batch("INSERT INTO document_versions VALUES(1,1,'first.pdf','sha',1710000000);
          INSERT INTO document_readings VALUES(1,1,'reading',1710000000,'engine','ready',2,1,0,'{}');
          INSERT INTO ai_review_runs VALUES(1,1,1,1710000000,'req','{}');
          INSERT INTO ai_review_completions VALUES(1,1800000000,'completed','{}');
          INSERT INTO document_extractions VALUES(1,json_object('read_at',1799999999));").unwrap();
        let shown = w.storage().unwrap();
        let row = shown.entries.iter().find(|e| e.id == a).unwrap();
        assert_eq!((row.last_saved, row.ai_reviews, row.readings), (AT, 1, 1));
        w.remove_saved(&shown, &BTreeSet::from([a])).unwrap();
        assert_eq!(w.document_history(b).unwrap().title, "second.pdf");
        for table in [
            "document_extractions",
            "document_versions",
            "document_readings",
            "ai_review_runs",
            "ai_review_completions",
        ] {
            let sql = format!("SELECT count(*) FROM {table}");
            assert_eq!(
                w.connection
                    .query_row(&sql, [], |r| r.get::<_, i64>(0))
                    .unwrap(),
                0
            );
        }
    }

    #[test]
    fn restored_workspace_keeps_its_history_without_inheriting_auto_cleanup() {
        let temp = tempfile::tempdir().unwrap();
        let paths = WorkspacePaths::under(temp.path().join("source"));
        #[cfg(windows)]
        crate::protection::protect(&paths).unwrap();
        let w = Workspace::open(&paths).unwrap();
        sample(&paths, &w, "preserved.pdf", 100);
        w.save_preferences(&Preferences {
            dark_mode: true,
            ..Default::default()
        })
        .unwrap();
        w.set_retention(&w.storage().unwrap(), Retention::Week)
            .unwrap();
        #[cfg(windows)]
        let original = crate::protection::backup(&paths).unwrap();
        #[cfg(not(windows))]
        let original = paths.root.clone();
        let copy = migration::import(&original, &temp.path().join("restored")).unwrap();
        let restored = Workspace::open(&copy).unwrap();
        assert!(restored.preferences().unwrap().dark_mode);
        assert_eq!(restored.storage().unwrap().retention, Retention::Keep);
        assert_eq!(restored.expire_at(AT).unwrap(), 0);
        assert_eq!(restored.documents().unwrap().len(), 1);
        assert_eq!(w.storage().unwrap().retention, Retention::Week);
        assert_eq!(w.expire_at(AT).unwrap(), 1);
        assert!(w.documents().unwrap().is_empty());
        assert_eq!(restored.documents().unwrap().len(), 1);
        #[cfg(windows)]
        {
            let backup = WorkspacePaths::under(original);
            crate::protection::verify(&backup).unwrap();
            assert_eq!(
                Workspace::open(&backup).unwrap().documents().unwrap().len(),
                1
            );
        }
    }
}
