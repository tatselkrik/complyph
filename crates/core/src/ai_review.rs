//! Approved AI submissions and terminal results. No networking or credentials.
use crate::{Result, Workspace, WorkspaceError};
use complyph_ai::{review::CapturedReview, stream::Completed};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

pub(super) fn migrate(connection: &Connection) -> Result<()> {
    connection.execute_batch("CREATE TABLE IF NOT EXISTS ai_review_runs(
      id INTEGER PRIMARY KEY AUTOINCREMENT,document_id INTEGER NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
      reading_id INTEGER NOT NULL REFERENCES document_readings(id) ON DELETE CASCADE,created_at INTEGER NOT NULL,
      request_sha256 TEXT NOT NULL,value TEXT NOT NULL);
      CREATE INDEX IF NOT EXISTS ai_reviews_by_document ON ai_review_runs(document_id,id DESC);
      CREATE TABLE IF NOT EXISTS ai_review_completions(run_id INTEGER PRIMARY KEY REFERENCES ai_review_runs(id) ON DELETE CASCADE,
      completed_at INTEGER NOT NULL,status TEXT NOT NULL CHECK(status IN ('completed','failed','cancelled')),value TEXT NOT NULL);
      CREATE TRIGGER IF NOT EXISTS ai_request_immutable BEFORE UPDATE ON ai_review_runs BEGIN SELECT RAISE(ABORT,'AI submissions are immutable'); END;
      CREATE TRIGGER IF NOT EXISTS ai_completion_immutable BEFORE UPDATE ON ai_review_completions BEGIN SELECT RAISE(ABORT,'AI completions are immutable'); END;
      PRAGMA user_version=7;")?;
    Ok(())
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Terminal {
    pub completed_at: i64,
    pub status: String,
    pub result: Option<Completed>,
    pub message: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedAiReview {
    pub id: i64,
    pub document_id: i64,
    pub reading_id: i64,
    pub created_at: i64,
    pub request_sha256: String,
    pub captured: CapturedReview,
    pub terminal: Option<Terminal>,
}
fn invalid(message: impl Into<String>) -> WorkspaceError {
    WorkspaceError::InvalidDocument(message.into())
}
impl Workspace {
    /// Called only for the immutable preview captured by an explicit Send action.
    pub fn begin_ai_review(
        &self,
        document_id: i64,
        captured: CapturedReview,
    ) -> Result<SavedAiReview> {
        captured.validate().map_err(invalid)?;
        let request_sha256 = captured.request.fingerprint().map_err(invalid)?;
        let value = serde_json::to_string(&captured)?;
        if value.len() > 4 * 1024 * 1024 {
            return Err(invalid("The AI audit context exceeds its local limit."));
        }
        let tx = self.connection.unchecked_transaction()?;
        let reading_id:Option<i64>=tx.query_row("SELECT r.id FROM document_readings r JOIN document_versions v ON r.version_id=v.id WHERE v.document_id=?1 AND v.sha256=?2 AND r.sha256=?3",params![document_id,captured.document_sha256,captured.reading_sha256],|r|r.get(0)).optional()?;
        let reading_id=reading_id.ok_or_else(||invalid("The exact retained reading is unavailable. Read the document again before preparing AI review."))?;
        let created_at = crate::now();
        tx.execute("INSERT INTO ai_review_runs(document_id,reading_id,created_at,request_sha256,value) VALUES(?1,?2,?3,?4,?5)",params![document_id,reading_id,created_at,request_sha256,value])?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        Ok(SavedAiReview {
            id,
            document_id,
            reading_id,
            created_at,
            request_sha256,
            captured,
            terminal: None,
        })
    }
    pub fn finish_ai_review(
        &self,
        id: i64,
        expected_sha256: &str,
        result: Option<Completed>,
        message: &str,
        cancelled: bool,
    ) -> Result<()> {
        if message.len() > 8192
            || result.as_ref().is_some_and(|r| {
                r.text.len() > complyph_ai::MAX_RESULT
                    || r.response_id.len() > 200
                    || r.model.len() > 200
            })
        {
            return Err(invalid("The AI result exceeds its local limit."));
        }
        let tx = self.connection.unchecked_transaction()?;
        let hash: Option<String> = tx
            .query_row(
                "SELECT request_sha256 FROM ai_review_runs WHERE id=?1",
                [id],
                |r| r.get(0),
            )
            .optional()?;
        if hash.as_deref() != Some(expected_sha256) {
            return Err(invalid(
                "This AI submission was removed or changed. No result was attached to another document.",
            ));
        }
        let status = if cancelled {
            "cancelled"
        } else if result.is_some() {
            "completed"
        } else {
            "failed"
        };
        if cancelled && result.is_some() {
            return Err(invalid("A cancelled review cannot be marked complete."));
        }
        let terminal = Terminal {
            completed_at: crate::now(),
            status: status.into(),
            result,
            message: message.into(),
        };
        tx.execute("INSERT INTO ai_review_completions(run_id,completed_at,status,value) VALUES(?1,?2,?3,?4)",params![id,terminal.completed_at,status,serde_json::to_string(&terminal)?])?;
        tx.commit()?;
        Ok(())
    }
    pub fn ai_reviews(&self, document_id: i64) -> Result<Vec<SavedAiReview>> {
        let mut statement=self.connection.prepare("SELECT a.id,a.reading_id,a.created_at,a.request_sha256,a.value,c.value FROM ai_review_runs a LEFT JOIN ai_review_completions c ON c.run_id=a.id WHERE a.document_id=?1 ORDER BY a.id DESC LIMIT 100")?;
        let rows = statement.query_map([document_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, Option<String>>(5)?,
            ))
        })?;
        let mut results = vec![];
        for row in rows {
            let (id, reading_id, created_at, request_sha256, value, terminal) = row?;
            if value.len() > 4 * 1024 * 1024
                || terminal
                    .as_ref()
                    .is_some_and(|v| v.len() > 2 * complyph_ai::MAX_RESULT)
            {
                return Err(invalid("The stored AI review is oversized."));
            }
            let captured: CapturedReview = serde_json::from_str(&value)?;
            captured.validate().map_err(invalid)?;
            if captured.request.fingerprint().map_err(invalid)? != request_sha256 {
                return Err(invalid(
                    "The stored AI request no longer matches its approved fingerprint.",
                ));
            }
            results.push(SavedAiReview {
                id,
                document_id,
                reading_id,
                created_at,
                request_sha256,
                captured,
                terminal: terminal.map(|s| serde_json::from_str(&s)).transpose()?,
            });
        }
        Ok(results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{WorkspacePaths, document_snapshot};
    use complyph_ai::review::Draft;
    use std::fs;
    #[test]
    fn upgrade_and_ai_audits_preserve_offline_history_bind_readings_and_delete_with_document() {
        let temp = tempfile::tempdir().unwrap();
        let paths = WorkspacePaths::under(temp.path().join("data"));
        let original = temp.path().join("Fictional.pdf");
        let bytes = include_bytes!("../../../examples/Synthetic SIL baseline.pdf");
        fs::write(&original, bytes).unwrap();
        let workspace = Workspace::open(&paths).unwrap();
        let document = workspace.register_document(&original).unwrap();
        let snapshot = document_snapshot(&original).unwrap();
        let report = complyph_extract::extract(complyph_extract::Format::Pdf, &snapshot.bytes);
        let reading = workspace
            .save_extraction(&document, &snapshot, report)
            .unwrap();
        let offline = workspace
            .save_review_for_reading(
                document.id,
                &reading,
                complyph_checks::review(&reading.report, &reading.sha256, Default::default()),
            )
            .unwrap();
        let before: String = workspace
            .connection
            .query_row(
                "SELECT value FROM review_runs WHERE id=?1",
                [offline.id],
                |r| r.get(0),
            )
            .unwrap();
        let cache: String = workspace
            .connection
            .query_row(
                "SELECT value FROM document_extractions WHERE document_id=?1",
                [document.id],
                |r| r.get(0),
            )
            .unwrap();
        workspace.connection.execute_batch("DROP TABLE ai_review_completions; DROP TABLE ai_review_runs; PRAGMA user_version=6;").unwrap();
        drop(workspace);
        let workspace = Workspace::open(&paths).unwrap();
        assert_eq!(
            workspace
                .connection
                .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            7
        );
        let capture = CapturedReview {
            profile: complyph_ai::PROFILE.into(),
            document_sha256: reading.sha256.clone(),
            reading_sha256: crate::document_history::reading_sha256(&reading.report).unwrap(),
            request: Draft::new("Fictional explicit passage only.".into(), vec![])
                .request("synthetic-model")
                .unwrap(),
            references: vec![],
            account_label: "Fictional connection".into(),
        };
        let mut wrong = capture.clone();
        wrong.reading_sha256 = "e".repeat(64);
        assert!(workspace.begin_ai_review(document.id, wrong).is_err());
        let pending = workspace.begin_ai_review(document.id, capture).unwrap();
        assert!(
            workspace.ai_reviews(document.id).unwrap()[0]
                .terminal
                .is_none()
        );
        assert!(
            workspace
                .finish_ai_review(pending.id, &"a".repeat(64), None, "wrong request", false)
                .is_err()
        );
        workspace
            .finish_ai_review(
                pending.id,
                &pending.request_sha256,
                Some(Completed {
                    response_id: "synthetic-response".into(),
                    model: "synthetic-model".into(),
                    text: r#"{"summary":"Manual review needed","issues":[]}"#.into(),
                }),
                "Synthetic completed response",
                false,
            )
            .unwrap();
        assert!(
            workspace
                .finish_ai_review(
                    pending.id,
                    &pending.request_sha256,
                    None,
                    "duplicate terminal",
                    false
                )
                .is_err()
        );
        assert!(
            workspace
                .connection
                .execute(
                    "UPDATE ai_review_runs SET value='{}' WHERE id=?1",
                    [pending.id]
                )
                .is_err()
        );
        assert!(
            workspace
                .connection
                .execute(
                    "UPDATE ai_review_completions SET status='failed' WHERE run_id=?1",
                    [pending.id]
                )
                .is_err()
        );
        drop(workspace);
        let workspace = Workspace::open(&paths).unwrap();
        assert_eq!(
            workspace.ai_reviews(document.id).unwrap()[0]
                .terminal
                .as_ref()
                .unwrap()
                .status,
            "completed"
        );
        assert_eq!(
            workspace
                .connection
                .query_row(
                    "SELECT value FROM review_runs WHERE id=?1",
                    [offline.id],
                    |r| r.get::<_, String>(0)
                )
                .unwrap(),
            before
        );
        assert_eq!(
            workspace
                .connection
                .query_row(
                    "SELECT value FROM document_extractions WHERE document_id=?1",
                    [document.id],
                    |r| r.get::<_, String>(0)
                )
                .unwrap(),
            cache
        );
        assert_eq!(fs::read(&original).unwrap(), bytes);
        assert!(!paths.library_dir.exists());
        workspace.remove_document(document.id).unwrap();
        assert!(workspace.ai_reviews(document.id).unwrap().is_empty());
        assert!(
            workspace
                .finish_ai_review(
                    pending.id,
                    &pending.request_sha256,
                    None,
                    "late response",
                    false
                )
                .is_err()
        );
        assert_eq!(fs::read(&original).unwrap(), bytes);
    }
}
