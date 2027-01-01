//! Export actual citations and verify the synthetic Word inputs for the offline review kit.
use complyph_checks::{Context, compiled_profile_sha256, review};
use complyph_extract::{Format, Status, extract};
use serde_json::json;
use std::{collections::BTreeMap, env, fs, path::Path};

fn main() {
    let directory = env::args_os().nth(1).expect("synthetic document directory");
    let mut passages = BTreeMap::new();
    for entry in fs::read_dir(Path::new(&directory)).unwrap() {
        let path = entry.unwrap().path();
        assert_eq!(path.extension().unwrap(), "docx");
        let report = extract(Format::Docx, &fs::read(&path).unwrap());
        assert_eq!(report.status, Status::Ready, "{}", path.display());
        passages.insert(
            path.file_stem().unwrap().to_str().unwrap().to_owned(),
            report.units.into_iter().map(|u| u.text).collect::<Vec<_>>(),
        );
    }
    let sample = extract(
        Format::Docx,
        include_bytes!("../../../examples/Synthetic AI review baseline.docx"),
    );
    let profile = review(&sample, &"0".repeat(64), Context::all_unconfirmed());
    assert_eq!(profile.findings.len(), complyph_checks::RULE_COUNT);
    println!(
        "{}",
        json!({
            "profile": compiled_profile_sha256(),
            "version": env!("CARGO_PKG_VERSION"),
            "review": profile,
            "passages": passages,
        })
    );
}
