//! The real executable must run the synthetic safeguards before workspace startup.
use std::{fs, process::Command};
#[test]
fn local_ai_safeguards_accept_no_document_or_account_and_refuse_overwrite() {
    let temp = tempfile::tempdir().unwrap();
    let output = temp.path().join("safeguards.json");
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_complyph"))
            .args(["--ai-safety-check", "--output"])
            .arg(&output)
            .output()
            .unwrap()
    };
    let first = run();
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let bytes = fs::read(&output).unwrap();
    let report: complyph_ai::validation::Report = serde_json::from_slice(&bytes).unwrap();
    assert!(report.passed());
    assert_eq!(report.checks.len(), 24);
    assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 1);
    assert!(!run().status.success());
    assert_eq!(fs::read(&output).unwrap(), bytes);
    let refused = temp.path().join("refused.json");
    let data = temp.path().join("do-not-create");
    let invalid = Command::new(env!("CARGO_BIN_EXE_complyph"))
        .args(["--ai-safety-check", "--output"])
        .arg(&refused)
        .arg("--data-dir")
        .arg(&data)
        .output()
        .unwrap();
    assert!(!invalid.status.success());
    assert!(!refused.exists() && !data.exists());
}
