use complyph_ai::protocol::{Reply, decode};
use std::{
    io::Write,
    process::{Command, Stdio},
};
#[test]
fn direct_worker_and_desktop_without_handshake_refuse_requests() {
    for mode in ["--network-worker", "--desktop-request"] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_complyph-ai-network"))
            .arg(mode)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let _ = child
            .stdin
            .take()
            .unwrap()
            .write_all(br#"{"type":"models","access_token":"synthetic"}"#);
        let output = child.wait_with_output().unwrap();
        assert!(matches!(
            decode(&output.stdout).unwrap().0,
            Reply::Failed { .. }
        ));
    }
}
#[test]
fn confined_ai_worker_cannot_open_private_documents_catalog_or_connections() {
    let temp = tempfile::tempdir().unwrap();
    // Windows CI's temporary root can be owned by Administrators. As with the
    // real workspace, create a fresh child with the explicit current-user owner.
    let protected = temp.path().join("protected");
    complyph_paths::secure_directory(&protected).unwrap();
    let files = [
        "workspace.sqlite3",
        "catalog.sqlite3",
        "Fictional.docx",
        "connections.bin",
    ]
    .map(|n| protected.join(n));
    let mut command = Command::new(env!("CARGO_BIN_EXE_complyph-ai-network"));
    command.arg("--self-test-isolation");
    for file in &files {
        std::fs::write(file, b"synthetic canary - do not send").unwrap();
        command.arg("--probe-file").arg(file);
    }
    let result = command.output().unwrap();
    let (reply, body) = decode(&result.stdout).unwrap();
    assert!(body.is_empty());
    match reply {
        Reply::Probe {
            all_files_denied,
            files_tested,
            ..
        } => {
            assert!(result.status.success());
            assert!(all_files_denied);
            assert_eq!(files_tested, 4);
        }
        Reply::Failed { message }
            if cfg!(target_os = "linux")
                && std::env::var_os("COMPLYPH_REQUIRE_LINUX_ISOLATION").is_none() =>
        {
            assert!(
                message.contains("isolation")
                    || message.contains("resolver")
                    || message.contains("Landlock"),
                "{message}"
            );
        }
        Reply::Failed { message } => panic!("AI isolation probe failed: {message}"),
        _ => panic!("AI isolation probe returned an unexpected reply"),
    }
    for file in &files {
        assert_eq!(
            std::fs::read(file).unwrap(),
            b"synthetic canary - do not send"
        );
    }
}
