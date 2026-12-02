//! Independent text expectations for the fictional opt-in AI evaluation pack.
use complyph_extract::{Format, Status, extract};
#[test]
fn all_ai_evaluation_fixture_paragraphs_are_read_locally_and_in_order() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let expected: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.join("expected-ai-review.json")).unwrap())
            .unwrap();
    assert_eq!(expected["live_model_evaluated"], false);
    let cases = expected["cases"].as_object().unwrap();
    assert_eq!(cases.len(), 3);
    for (name, case) in cases {
        let report = extract(Format::Docx, &std::fs::read(root.join(name)).unwrap());
        assert_eq!(report.status, Status::Ready, "{name}");
        let actual: Vec<_> = report.units.iter().map(|u| u.text.as_str()).collect();
        let expected: Vec<_> = case["required_text"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap())
            .collect();
        assert_eq!(actual, expected, "{name}");
    }
}
