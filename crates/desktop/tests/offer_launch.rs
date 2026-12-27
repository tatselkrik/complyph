use std::process::Command;

#[test]
fn offer_capability_probe_and_invalid_launches_do_not_open_the_desktop() {
    let dir = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_complyph"))
            .current_dir(dir.path())
            .args(args)
            .output()
            .unwrap()
    };
    assert!(run(&["--supports-offer-review"]).status.success());
    for args in [
        &["--supports-offer-review", "extra"][..],
        &["--review-offer"],
        &["--review-offer", "relative.docx"],
        &["--review-offer", "--data-dir", "other"],
        &["--review-offer", "offer.docx", "second.docx"],
    ] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(2));
        assert!(!String::from_utf8_lossy(&output.stderr).contains("relative.docx"));
    }
    assert_eq!(dir.path().read_dir().unwrap().count(), 0);
}
