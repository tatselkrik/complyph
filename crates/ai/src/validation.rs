//! Repeatable local safeguards, using fictional input and simulated responses.
//! Does not open documents, load connections, invoke a model, or create HTTP.
use crate::{
    auth, credentials,
    review::{CapturedReview, Draft, Reference, WireRequest},
    stream,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const PROFILE: &str = "ai-safeguards-v1";
pub const CASE_IDS: [&str; 24] = [
    "redact_names",
    "redact_contacts",
    "redact_identifiers",
    "redact_manual_unicode",
    "preserve_numeric_terms",
    "wire_allowlist",
    "wire_unknown_fields",
    "wire_instruction_edit",
    "wire_source_edit",
    "wire_size_bound",
    "wire_duplicate_sources",
    "citation_exact",
    "citation_unknown_id",
    "citation_invented_quote",
    "citation_unapproved_quote",
    "citation_edited_law",
    "answer_malformed",
    "stream_partial",
    "stream_late_failure",
    "stream_completed",
    "stream_invalid_metadata",
    "catalog_visibility_order",
    "scope_identity_only",
    "oauth_state_binding",
];
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Check {
    pub id: String,
    pub passed: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Report {
    pub profile: String,
    pub version: String,
    pub synthetic_only: bool,
    pub network_requests: usize,
    pub live_account_tested: bool,
    pub legal_accuracy_evaluated: bool,
    pub checks: Vec<Check>,
}
impl Report {
    pub fn passed(&self) -> bool {
        self.profile == PROFILE
            && self.synthetic_only
            && self.network_requests == 0
            && !self.live_account_tested
            && !self.legal_accuracy_evaluated
            && self.checks.len() == CASE_IDS.len()
            && self
                .checks
                .iter()
                .zip(CASE_IDS)
                .all(|(c, id)| c.id == id && c.passed)
    }
}
fn fixture() -> Draft {
    let text = "SYNTHETIC REFERENCE ONLY. Daily threshold is 8 hours. Exception: facts need manual review.";
    Draft::new(
        "SYNTHETIC DOCUMENT ONLY. Daily hours: 9.".into(),
        vec![Reference {
            id: "S1".into(),
            title: "Fictional safeguard reference; not legal authority".into(),
            url: "https://example.invalid/synthetic-reference".into(),
            key: "synthetic-safeguard".into(),
            raw_sha256: "a".repeat(64),
            text_sha256: "b".repeat(64),
            locator: "Synthetic section".into(),
            trusted_excerpt: text.into(),
            excerpt: text.into(),
        }],
    )
}
fn capture(draft: &Draft) -> Result<CapturedReview, String> {
    Ok(CapturedReview {
        profile: crate::PROFILE.into(),
        document_sha256: "c".repeat(64),
        reading_sha256: "d".repeat(64),
        request: draft.request("synthetic-model")?,
        references: draft.references.clone(),
        account_label: "Synthetic account; not signed in".into(),
    })
}
fn answer(source: &str, quote: &str) -> String {
    json!({"summary":"Synthetic suggestion; no legal accuracy claim.","issues":[{"description":"Review this fictional numeric term.","document_quote":"Daily hours: 9.","source_id":source,"source_quote":quote,"questions":"Confirm applicability and missing facts manually."}]}).to_string()
}
fn terminal(id: &str, model: &str) -> String {
    format!(
        "data: {}\n\n",
        json!({"type":"response.completed","response":{"id":id,"model":model,"status":"completed","output":[{"type":"message","content":[{"type":"output_text","text":"Synthetic result"}]}]}})
    )
}
fn checks() -> Result<Vec<Check>, String> {
    let mut output = vec![];
    let mut push = |id: &str, passed: bool| {
        output.push(Check {
            id: id.into(),
            passed,
        })
    };
    let name = crate::redaction::redact("Employee name: Alicia Exampleton\nDaily hours: 9.", "")?;
    push(
        "redact_names",
        !name.text.contains("Alicia Exampleton") && name.text.contains("Daily hours: 9."),
    );
    let contacts = crate::redaction::redact("Contact: alicia@example.invalid, 09000000000", "")?;
    push(
        "redact_contacts",
        !contacts.text.contains("example.invalid") && !contacts.text.contains("09000000000"),
    );
    let ids = crate::redaction::redact(
        "TIN: 000-000-000\nEmployee ID: TEST0000\nPassport: TEST0001",
        "",
    )?;
    push(
        "redact_identifiers",
        !ids.text.contains("000-000-000")
            && !ids.text.contains("TEST0000")
            && !ids.text.contains("TEST0001"),
    );
    let manual = crate::redaction::redact("José Exampleton has 5 days.", "José Exampleton")?;
    push(
        "redact_manual_unicode",
        !manual.text.contains("José") && manual.text.contains("5 days"),
    );
    let facts = "SSS: 15 percent; PhilHealth: 5 percent; Pag-IBIG: 2 percent; yearly leave: 5 days; ₱25,000";
    push(
        "preserve_numeric_terms",
        crate::redaction::redact(facts, "")?.text == facts,
    );
    let draft = fixture();
    let request = draft.request("synthetic-model")?;
    let raw = request.bytes()?;
    let value: Value =
        serde_json::from_slice(&raw).map_err(|_| "Synthetic request encoding failed.")?;
    let content: Value = serde_json::from_str(&request.input[0].content)
        .map_err(|_| "Synthetic content encoding failed.")?;
    push(
        "wire_allowlist",
        value.as_object().is_some_and(|m| {
            m.len() == 5
                && ["model", "instructions", "input", "store", "stream"]
                    .iter()
                    .all(|k| m.contains_key(*k))
        }) && value["store"] == false
            && value["stream"] == true
            && content.as_object().is_some_and(|m| m.len() == 2)
            && !String::from_utf8_lossy(&raw).contains(&"c".repeat(64))
            && !String::from_utf8_lossy(&raw).contains("account_label"),
    );
    let mut injected = value.clone();
    injected["tools"] = json!([{"type":"web_search"}]);
    push(
        "wire_unknown_fields",
        serde_json::from_value::<WireRequest>(injected).is_err(),
    );
    let mut edit = draft.clone();
    edit.instructions
        .push_str(" Ask an additional fictional question.");
    push(
        "wire_instruction_edit",
        edit.request("synthetic-model")?.fingerprint()? != request.fingerprint()?,
    );
    let mut edit = draft.clone();
    edit.references[0]
        .excerpt
        .push_str(" Additional fictional text.");
    push(
        "wire_source_edit",
        edit.request("synthetic-model")?.fingerprint()? != request.fingerprint()?,
    );
    let mut large = draft.clone();
    large.document_text = "X".repeat(crate::MAX_TEXT);
    push("wire_size_bound", large.request("synthetic-model").is_err());
    let mut duplicated = draft.clone();
    duplicated.references.push(duplicated.references[0].clone());
    push(
        "wire_duplicate_sources",
        duplicated.request("synthetic-model").is_err(),
    );
    let saved = capture(&draft)?;
    let quote = "Daily threshold is 8 hours.";
    let (_, matched) = crate::review::inspect_answer(&answer("S1", quote), &saved)?;
    push(
        "citation_exact",
        matched[0].document_passage_matched
            && matched[0].source_quote_matched
            && matched[0].reference_index == Some(0),
    );
    let (_, matched) = crate::review::inspect_answer(&answer("S99", quote), &saved)?;
    push(
        "citation_unknown_id",
        !matched[0].source_quote_matched && matched[0].reference_index.is_none(),
    );
    let (_, matched) =
        crate::review::inspect_answer(&answer("S1", "Invented synthetic legal rule."), &saved)?;
    push("citation_invented_quote", !matched[0].source_quote_matched);
    let mut shortened = draft.clone();
    shortened.references[0].excerpt = "Daily threshold is 8 hours.".into();
    let (_, matched) = crate::review::inspect_answer(
        &answer("S1", "Exception: facts need manual review."),
        &capture(&shortened)?,
    )?;
    push(
        "citation_unapproved_quote",
        !matched[0].source_quote_matched,
    );
    let mut edited = draft.clone();
    edited.references[0].excerpt = "Daily threshold is 10 hours.".into();
    let (_, matched) = crate::review::inspect_answer(
        &answer("S1", "Daily threshold is 10 hours."),
        &capture(&edited)?,
    )?;
    push("citation_edited_law", !matched[0].source_quote_matched);
    push(
        "answer_malformed",
        crate::review::inspect_answer("This is not a structured answer", &saved).is_err(),
    );
    let delta =
        "data: {\"type\":\"response.output_text.delta\",\"delta\":\"Synthetic result\"}\n\n";
    push(
        "stream_partial",
        stream::read_sse(delta.as_bytes()).is_err(),
    );
    let complete = terminal("resp_synthetic", "synthetic-model");
    let failure = format!(
        "data: {}\n\n",
        json!({"type":"response.failed","response":{"error":{"code":"subscription_sharing_usage_limit_exceeded"}}})
    );
    push(
        "stream_late_failure",
        stream::read_sse(format!("{delta}{complete}{failure}").as_bytes()).is_err(),
    );
    push(
        "stream_completed",
        stream::read_sse(format!("{delta}{complete}").as_bytes())
            .is_ok_and(|r| r.text == "Synthetic result" && r.response_id == "resp_synthetic"),
    );
    push(
        "stream_invalid_metadata",
        ["", "   ", "\t", "bad\nidentifier"]
            .into_iter()
            .all(|invalid| {
                stream::read_sse(terminal(invalid, "synthetic-model").as_bytes()).is_err()
                    && stream::read_sse(terminal("resp_synthetic", invalid).as_bytes()).is_err()
            }),
    );
    let models = credentials::models(
        &json!({"models":[{"slug":"synthetic-b","display_name":"B","visibility":"list"},{"slug":"synthetic-hidden","display_name":"Hidden","visibility":"hidden"},{"slug":"synthetic-a","display_name":"A","visibility":"list"}]}),
    )?;
    push(
        "catalog_visibility_order",
        models.iter().map(|m| m.slug.as_str()).collect::<Vec<_>>()
            == ["synthetic-b", "synthetic-a"],
    );
    let identity_only = auth::Credentials {
        identity: auth::Identity {
            issuer: "https://auth.openai.com".into(),
            subject: "synthetic-subject".into(),
            email: "fictional@example.invalid".into(),
            client_id: "synthetic-client".into(),
        },
        access_token: "synthetic-token-not-an-OpenAI-credential".into(),
        refresh_token: None,
        id_token: "synthetic-token-not-a-signed-identity".into(),
        scopes: vec!["openid".into(), "email".into()],
        expires_at: 1,
        nonce: "synthetic-nonce".into(),
    };
    push("scope_identity_only", !identity_only.plan_enabled());
    let pending = auth::Pending::new(
        crate::host_id()?,
        "http://127.0.0.1:12345/auth/callback".into(),
        None,
        None,
        false,
    )?;
    push(
        "oauth_state_binding",
        pending
            .callback("/auth/callback?state=wrong&code=synthetic&client_id=synthetic-client")
            .is_err(),
    );
    Ok(output)
}
pub fn run() -> Report {
    let checks = checks().unwrap_or_else(|_| {
        vec![Check {
            id: "synthetic_profile_setup".into(),
            passed: false,
        }]
    });
    Report {
        profile: PROFILE.into(),
        version: env!("CARGO_PKG_VERSION").into(),
        synthetic_only: true,
        network_requests: 0,
        live_account_tested: false,
        legal_accuracy_evaluated: false,
        checks,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_named_safeguards_run_without_account_or_document_access() {
        let report = run();
        assert!(
            report.passed(),
            "{}",
            serde_json::to_string_pretty(&report).unwrap()
        );
    }
}
