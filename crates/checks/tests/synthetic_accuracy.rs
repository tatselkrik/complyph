//! Independent synthetic oracles for the existing finite twenty-check contract.
use complyph_checks::{Applicability, Context, Finding, Outcome, Signal, review, screen};
use complyph_extract::{Format, Location, Report, Status, TextUnit};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Corpus {
    profile: String,
    synthetic_only: bool,
    basis: String,
    rules: Vec<RuleCase>,
    mixed_overrides: BTreeMap<String, Outcome>,
    documents: Vec<DocumentCase>,
    workplace: BTreeMap<String, Vec<String>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleCase {
    id: String,
    meets: String,
    meets_hundredths: u32,
    issue: String,
    issue_hundredths: u32,
    paraphrase: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DocumentCase {
    name: String,
    kind: String,
    band: String,
    status: Status,
    expected: Outcome,
    warning: Option<String>,
}
fn corpus() -> Corpus {
    let corpus: Corpus =
        serde_json::from_str(include_str!("fixtures/accuracy/corpus.json")).unwrap();
    assert_eq!(corpus.profile, "synthetic-accuracy-v1");
    assert!(corpus.synthetic_only && !corpus.basis.is_empty());
    let ids: BTreeSet<_> = corpus.rules.iter().map(|case| case.id.as_str()).collect();
    assert_eq!(ids.len(), corpus.rules.len());
    assert_eq!(corpus.mixed_overrides.len(), 8);
    assert!(
        corpus
            .mixed_overrides
            .keys()
            .all(|id| ids.contains(id.as_str()))
    );
    let compiled = review(
        &input(&["Fictional note."]),
        "synthetic",
        Context::default(),
    );
    assert_eq!(
        ids,
        compiled
            .findings
            .iter()
            .map(|finding| finding.rule_id.as_str())
            .collect()
    );
    corpus
}
fn context(low_band: bool) -> Context {
    // Reuse the complete fixture context, including every required legacy field.
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../../../examples/expected-initial.json")).unwrap();
    let mut context: Context = serde_json::from_value(
        fixture["cases"]["Synthetic seven-domain baseline.docx"]["context"].clone(),
    )
    .unwrap();
    if low_band {
        context
            .additional_checks
            .get_mut("PH-HDMF-EE-HIGH-01")
            .unwrap()
            .coverage = Applicability::OutsideScope;
        context
            .additional_checks
            .get_mut("PH-HDMF-EE-LOW-01")
            .unwrap()
            .coverage = Applicability::Covered;
        context.additional_checks.get_mut("PH-HDMF-EE-LOW-01").unwrap().basis = "Fictional lower-band member earning PHP 1500; current period, fund salary and exceptions separately confirmed. Synthetic facts only.".into();
    }
    context
}
fn input(paragraphs: &[&str]) -> Report {
    Report {
        reading: None,
        engine: complyph_extract::ENGINE.into(),
        ocr: None,
        format: Format::Docx,
        status: Status::Ready,
        summary: "SYNTHETIC ACCURACY FIXTURE ONLY".into(),
        warnings: vec![],
        units: paragraphs
            .iter()
            .enumerate()
            .map(|(index, text)| TextUnit {
                location: Location::WordParagraph {
                    part: "word/document.xml".into(),
                    paragraph: index + 1,
                    table_cell: None,
                },
                text: (*text).into(),
            })
            .collect(),
    }
}
fn finding(report: &Report, rule: &RuleCase) -> Finding {
    review(
        report,
        "synthetic-only",
        context(rule.id == "PH-HDMF-EE-LOW-01"),
    )
    .findings
    .into_iter()
    .find(|finding| finding.rule_id == rule.id)
    .unwrap()
}
fn check(report: &Report, rule: &RuleCase, expected: Outcome, scenario: &str) -> Finding {
    let result = finding(report, rule);
    assert_eq!(
        result.outcome, expected,
        "{} / {scenario}: {}",
        rule.id, result.explanation
    );
    result
}
fn wrapped(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .chunks(4)
        .map(|words| words.join(" "))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn supported_values_keep_exact_numbers_across_case_and_soft_line_wrapping() {
    for rule in corpus().rules {
        for (text, expected, number) in [
            (
                &rule.meets,
                Outcome::StatedTermMeetsMinimum,
                rule.meets_hundredths,
            ),
            (&rule.issue, Outcome::PotentialIssue, rule.issue_hundredths),
        ] {
            for (label, text) in [
                ("plain", text.clone()),
                ("uppercase", text.to_uppercase()),
                ("soft wrap", wrapped(text)),
            ] {
                let result = check(&input(&[&text]), &rule, expected, label);
                assert!(
                    result
                        .evidence
                        .iter()
                        .any(|evidence| evidence.hundredths == Some(number)),
                    "{} / {label}: expected exact {number}",
                    rule.id
                );
                assert!(result.evidence.iter().all(|evidence| matches!(
                    &evidence.location,
                    Location::WordParagraph { paragraph: 1, .. }
                )));
            }
        }
    }
}

#[test]
fn unsupported_paraphrases_and_quoted_examples_never_become_numeric_verdicts() {
    for rule in corpus().rules {
        for text in [
            rule.paraphrase.clone(),
            format!("For illustration only: {}", rule.meets),
            format!("\"{}\"", rule.issue),
        ] {
            let result = check(
                &input(&[&text]),
                &rule,
                Outcome::NeedsReview,
                "unsupported or quoted wording",
            );
            assert!(
                !result.evidence.is_empty(),
                "{}: relevant unsupported wording was lost",
                rule.id
            );
        }
    }
}

#[test]
fn attached_or_following_conditions_keep_the_term_unresolved_and_preserve_the_condition() {
    for rule in corpus().rules {
        for condition in [
            "Unless the separately reviewed exception applies to this stated term.",
            "Subject to separate approval.",
            "But except for the separately reviewed case.",
        ] {
            for paragraphs in [
                vec![format!("{}; {condition}", rule.meets.trim_end_matches('.'))],
                vec![format!("{} {condition}", rule.meets)],
                vec![rule.meets.clone(), condition.into()],
            ] {
                let references: Vec<_> = paragraphs.iter().map(String::as_str).collect();
                let result = check(
                    &input(&references),
                    &rule,
                    Outcome::NeedsReview,
                    "explicit condition",
                );
                assert!(
                    result
                        .evidence
                        .iter()
                        .any(|evidence| evidence.text.contains(condition.trim_end_matches('.'))),
                    "{}: condition missing from evidence",
                    rule.id
                );
                if paragraphs.len() == 2 {
                    assert!(
                        result.evidence.iter().any(|evidence| matches!(
                            evidence.location,
                            Location::WordParagraph { paragraph: 2, .. }
                        )),
                        "{}: condition lost its location",
                        rule.id
                    );
                }
            }
        }
    }
}

#[test]
fn exception_phrasing_blocks_both_numeric_outcomes_but_similar_words_do_not() {
    for rule in corpus().rules {
        for (text, plain, value) in [
            (
                &rule.meets,
                Outcome::StatedTermMeetsMinimum,
                rule.meets_hundredths,
            ),
            (&rule.issue, Outcome::PotentialIssue, rule.issue_hundredths),
        ] {
            for condition in [
                "Only if the separate approval is on file.",
                "Provided, however, that the reviewer confirms coverage.",
                "This provision does not apply to the excluded category.",
                "Exceptions: staff in the separate pilot program.",
                "However, this applies only when the annex is signed.",
            ] {
                let result = check(
                    &input(&[text, condition]),
                    &rule,
                    Outcome::NeedsReview,
                    condition,
                );
                assert!(result.evidence.iter().any(|e| e.hundredths == Some(value)
                    && matches!(e.location, Location::WordParagraph { paragraph: 1, .. })));
                assert!(result.evidence.iter().any(|e| e.hundredths.is_none()
                    && e.text == condition.trim_end_matches('.')
                    && matches!(e.location, Location::WordParagraph { paragraph: 2, .. })));
            }
            check(
                &input(&[text, "Exceptional service awards are recorded separately."]),
                &rule,
                plain,
                "unrelated similar word",
            );
        }
    }
}

#[test]
fn unsupported_restatements_do_not_disappear_beside_supported_figures() {
    for rule in corpus().rules {
        let paraphrase = rule
            .issue
            .replace("shall be", "is expected to be")
            .replace("shall receive", "are expected to receive");
        assert_ne!(paraphrase, rule.issue, "{}", rule.id);
        for (first, second) in [(&paraphrase, &rule.meets), (&rule.meets, &paraphrase)] {
            let result = check(
                &input(&[first, second]),
                &rule,
                Outcome::NeedsReview,
                "mixed wording",
            );
            assert!(
                result
                    .evidence
                    .iter()
                    .any(|e| e.hundredths == Some(rule.meets_hundredths))
            );
            assert!(
                result
                    .evidence
                    .iter()
                    .any(|e| e.hundredths.is_none() && e.text == paraphrase.trim_end_matches('.'))
            );
        }
    }
}

#[test]
fn truncated_containers_cannot_supply_numeric_evidence() {
    for (format, bytes) in [
        (
            Format::Docx,
            include_bytes!("fixtures/accuracy/Synthetic accuracy wrapping.docx").as_slice(),
        ),
        (
            Format::Pdf,
            include_bytes!("fixtures/accuracy/Synthetic accuracy wrapping.pdf").as_slice(),
        ),
    ] {
        assert_eq!(
            complyph_extract::extract(format, bytes).status,
            Status::Ready
        );
        for length in [8, bytes.len() / 2] {
            let damaged = complyph_extract::extract(format, &bytes[..length]);
            assert_ne!(damaged.status, Status::Ready, "{format:?} {length}");
            assert!(damaged.units.is_empty());
            for rule in corpus().rules {
                let result = check(&damaged, &rule, Outcome::NeedsReview, "truncated container");
                assert!(result.evidence.is_empty());
            }
        }
    }
}

#[test]
fn conflicting_values_cannot_be_cherry_picked_and_repeated_equal_values_are_not_conflicts() {
    for rule in corpus().rules {
        for paragraphs in [
            [rule.meets.as_str(), rule.issue.as_str()],
            [rule.issue.as_str(), rule.meets.as_str()],
        ] {
            let result = check(
                &input(&paragraphs),
                &rule,
                Outcome::NeedsReview,
                "conflicting values",
            );
            for number in [rule.meets_hundredths, rule.issue_hundredths] {
                assert!(
                    result
                        .evidence
                        .iter()
                        .any(|evidence| evidence.hundredths == Some(number)),
                    "{}: conflict evidence lost",
                    rule.id
                );
            }
        }
        check(
            &input(&[&rule.meets, &rule.meets]),
            &rule,
            Outcome::StatedTermMeetsMinimum,
            "consistent repetition",
        );
        let repeated = vec![rule.meets.as_str(); 33];
        let result = check(
            &input(&repeated),
            &rule,
            Outcome::NeedsReview,
            "evidence overflow",
        );
        assert_eq!(result.evidence.len(), 32);
    }
}

#[test]
fn missing_evidence_and_incomplete_or_untrusted_readings_cannot_establish_a_numeric_result() {
    for rule in corpus().rules {
        check(
            &input(&["Fictional administrative note only."]),
            &rule,
            Outcome::NeedsEvidence,
            "missing evidence",
        );
        for status in [
            Status::NeedsOcr,
            Status::PasswordProtected,
            Status::Unreadable,
            Status::LimitExceeded,
        ] {
            let mut report = input(&[&rule.meets]);
            report.status = status;
            check(
                &report,
                &rule,
                Outcome::NeedsReview,
                "non-ready reading with partial text",
            );
        }
        let mut report = input(&[&rule.meets]);
        report
            .warnings
            .push("SYNTHETIC omitted content must be inspected.".into());
        check(
            &report,
            &rule,
            Outcome::NeedsReview,
            "omitted content warning",
        );
        report.warnings.clear();
        report.engine = "SYNTHETIC-untrusted-reader".into();
        check(
            &report,
            &rule,
            Outcome::NeedsReview,
            "untrusted reader provenance",
        );
    }
}

#[test]
fn complete_legacy_lines_and_wrapped_conditions_keep_their_boundaries() {
    for rule in corpus().rules.into_iter().filter(|rule| {
        matches!(
            rule.id.as_str(),
            "PH-LAB-083-01" | "PH-LAB-087-01" | "PH-LAB-086-01" | "PH-LAB-085-01" | "PH-LAB-091-01"
        )
    }) {
        let term = rule.meets.trim_end_matches('.');
        check(
            &input(&[&format!("Fictional heading\n{term}\n{term}")]),
            &rule,
            Outcome::StatedTermMeetsMinimum,
            "complete line statements without punctuation",
        );
        for text in [
            format!("{}; Subject to separate approval.", wrapped(term)),
            format!("{term}\nUnless the separately reviewed exception applies."),
        ] {
            let result = check(
                &input(&[&text]),
                &rule,
                Outcome::NeedsReview,
                "wrapped explicit condition",
            );
            assert!(
                result
                    .evidence
                    .iter()
                    .any(|evidence| evidence.text.contains("Subject to")
                        || evidence.text.contains("Unless")),
                "{}: wrapped condition missing from evidence",
                rule.id
            );
        }
    }
}

#[test]
fn other_supported_terms_do_not_invalidate_the_correct_daily_hours_statement() {
    let corpus = corpus();
    for low_band in [false, true] {
        let context = context(low_band);
        let paragraphs: Vec<_> = corpus
            .rules
            .iter()
            .filter(|rule| context.applicability(&rule.id) != Applicability::OutsideScope)
            .map(|rule| rule.meets.as_str())
            .collect();
        let result = review(&input(&paragraphs), "synthetic-only", context.clone());
        for rule in &corpus.rules {
            let finding = result
                .findings
                .iter()
                .find(|finding| finding.rule_id == rule.id)
                .unwrap();
            let expected = if context.applicability(&rule.id) == Applicability::OutsideScope {
                Outcome::OutsideScope
            } else {
                Outcome::StatedTermMeetsMinimum
            };
            assert_eq!(
                finding.outcome, expected,
                "{}: another supported rule polluted this finding",
                rule.id
            );
        }
    }
}

#[test]
fn changing_one_term_only_changes_its_own_finding_in_both_bands() {
    use Outcome::*;
    let corpus = corpus();
    let exception = "This provision does not apply to the excluded category.";
    for (low_band, excluded) in [(false, "PH-HDMF-EE-LOW-01"), (true, "PH-HDMF-EE-HIGH-01")] {
        let active: Vec<_> = corpus.rules.iter().filter(|r| r.id != excluded).collect();
        assert_eq!(active.len(), 19);
        let context = context(low_band);
        for (index, target) in active.iter().enumerate() {
            for (changed, others) in [
                (PotentialIssue, StatedTermMeetsMinimum),
                (StatedTermMeetsMinimum, PotentialIssue),
                (NeedsEvidence, PotentialIssue),
                (NeedsReview, PotentialIssue),
            ] {
                let mut paragraphs: Vec<_> = active
                    .iter()
                    .map(|r| {
                        if others == PotentialIssue {
                            r.issue.as_str()
                        } else {
                            r.meets.as_str()
                        }
                    })
                    .collect();
                match changed {
                    PotentialIssue => paragraphs[index] = &target.issue,
                    StatedTermMeetsMinimum => paragraphs[index] = &target.meets,
                    NeedsEvidence => paragraphs[index] = "Fictional administration note.",
                    NeedsReview => paragraphs.insert(index + 1, exception),
                    _ => unreachable!(),
                }
                let report = input(&paragraphs);
                let result = review(&report, "synthetic-only", context.clone());
                assert_eq!(result.findings.len(), 20);
                for rule in &corpus.rules {
                    let actual = result
                        .findings
                        .iter()
                        .find(|f| f.rule_id == rule.id)
                        .unwrap();
                    let expected = if rule.id == excluded {
                        OutsideScope
                    } else if rule.id == target.id {
                        changed
                    } else {
                        others
                    };
                    assert_eq!(
                        actual.outcome, expected,
                        "low_band={low_band}, {} changed to {changed:?}, checking {}",
                        target.id, rule.id
                    );
                    if rule.id != target.id {
                        continue;
                    }
                    if changed == NeedsEvidence {
                        assert!(actual.evidence.is_empty());
                        continue;
                    }
                    let value = if changed == StatedTermMeetsMinimum {
                        target.meets_hundredths
                    } else {
                        target.issue_hundredths
                    };
                    assert_eq!(actual.evidence[0].hundredths, Some(value));
                    assert_eq!(actual.evidence[0].location, report.units[index].location);
                    if changed == NeedsReview {
                        assert_eq!(actual.evidence[1].text, exception.trim_end_matches('.'));
                        assert_eq!(
                            actual.evidence[1].location,
                            report.units[index + 1].location
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn real_word_and_pdf_readings_follow_the_independent_document_oracles() {
    let corpus = corpus();
    assert_eq!(corpus.documents.len(), 17);
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/accuracy");
    for case in &corpus.documents {
        assert!(
            case.name.starts_with("Synthetic accuracy ")
                && Path::new(&case.name).file_name().unwrap() == case.name.as_str()
        );
        let format = if case.name.ends_with(".pdf") {
            Format::Pdf
        } else {
            Format::Docx
        };
        let bytes = fs::read(directory.join(&case.name)).unwrap();
        let report = complyph_extract::extract(format, &bytes);
        assert_eq!(
            report.status, case.status,
            "{}: {}",
            case.name, report.summary
        );
        if let Some(warning) = &case.warning {
            assert!(
                report.warnings.iter().any(|text| text.contains(warning)),
                "{}: warning missing",
                case.name
            );
        }
        if case.kind == "malformed" {
            assert!(
                report.units.is_empty(),
                "A malformed document leaked a partial reading"
            );
        }
        let context = context(case.band == "low");
        let result = review(&report, "synthetic-only", context.clone());
        for rule in &corpus.rules {
            let expected = if context.applicability(&rule.id) == Applicability::OutsideScope {
                Outcome::OutsideScope
            } else if case.kind == "mixed" {
                corpus
                    .mixed_overrides
                    .get(&rule.id)
                    .copied()
                    .unwrap_or(case.expected)
            } else {
                case.expected
            };
            let result = result
                .findings
                .iter()
                .find(|finding| finding.rule_id == rule.id)
                .unwrap();
            assert_eq!(
                result.outcome, expected,
                "{} / {}: {}",
                case.name, rule.id, result.explanation
            );
            if case.kind == "questions" {
                assert_eq!(priority(&report, rule), Signal::Inspect, "{}", rule.id);
                assert!(result.evidence.iter().any(|e| e.text.ends_with('?')));
                assert!(result.evidence.iter().all(|e| e.hundredths.is_none()));
            }
            if expected == Outcome::PotentialIssue {
                assert_eq!(result.evidence.len(), 1);
                assert_eq!(result.evidence[0].hundredths, Some(rule.issue_hundredths));
                assert_eq!(result.evidence[0].text, rule.issue.trim_end_matches('.'));
            }
            if expected == Outcome::StatedTermMeetsMinimum {
                assert!(
                    result
                        .evidence
                        .iter()
                        .any(|evidence| evidence.hundredths == Some(rule.meets_hundredths)),
                    "{} / {}: expected exact evidence",
                    case.name,
                    rule.id
                );
            }
            assert!(
                result
                    .evidence
                    .iter()
                    .all(|evidence| match (&format, &evidence.location) {
                        (Format::Pdf, Location::PdfPage { page }) => *page >= 1,
                        (
                            Format::Docx,
                            Location::WordParagraph {
                                part, paragraph, ..
                            },
                        ) => part == "word/document.xml" && *paragraph >= 1,
                        _ => false,
                    })
            );
        }
    }
}

#[test]
fn questions_are_not_operative_terms_even_beside_a_declaration() {
    for rule in corpus().rules {
        for text in [&rule.issue, &rule.meets] {
            let stem = text.strip_suffix('.').unwrap();
            for end in ["?", " ?", "？", "?!", "\n?"] {
                let question = format!("{stem}{end}");
                let report = input(&[&question]);
                let result = check(&report, &rule, Outcome::NeedsReview, "question");
                assert_eq!(priority(&report, &rule), Signal::Inspect, "{}", rule.id);
                assert_eq!(result.evidence.len(), 1);
                assert!(result.evidence[0].hundredths.is_none());
                assert!(result.evidence[0].text.contains(['?', '？']));
            }
            let report = input(&[&format!("{stem}? {text}")]);
            let result = check(&report, &rule, Outcome::NeedsReview, "question plus answer");
            assert_eq!(priority(&report, &rule), Signal::Inspect);
            assert_eq!(result.evidence.len(), 2);
            assert!(result.evidence[0].hundredths.is_none());
            assert!(result.evidence[1].hundredths.is_some());
        }
        for (text, expected, signal) in [
            (&rule.issue, Outcome::PotentialIssue, Signal::PossibleIssue),
            (
                &rule.meets,
                Outcome::StatedTermMeetsMinimum,
                Signal::OtherMatch,
            ),
        ] {
            let report = input(&[&format!("Who approves this? {text}")]);
            check(&report, &rule, expected, "unrelated question");
            assert_eq!(priority(&report, &rule), signal);
        }
    }
}

#[test]
fn trailing_layout_whitespace_cannot_hide_an_exception_in_the_next_paragraph() {
    for rule in corpus().rules {
        for (text, value) in [
            (&rule.meets, rule.meets_hundredths),
            (&rule.issue, rule.issue_hundredths),
        ] {
            for suffix in ["  ", "\r\n", "\u{a0}\t"] {
                let report = input(&[&format!("{text}{suffix}"), "Unless the annex applies."]);
                let result = check(
                    &report,
                    &rule,
                    Outcome::NeedsReview,
                    "layout before exception",
                );
                assert_eq!(priority(&report, &rule), Signal::Inspect);
                assert_eq!(result.evidence.len(), 2);
                assert_eq!(result.evidence[0].hundredths, Some(value));
                assert_eq!(result.evidence[1].text, "Unless the annex applies");
                assert!(matches!(
                    result.evidence[1].location,
                    Location::WordParagraph { paragraph: 2, .. }
                ));
            }
        }
    }
}

#[test]
fn explicit_policy_restrictions_keep_their_location_and_do_not_match_similar_words() {
    for rule in corpus().rules {
        for (text, plain, signal) in [
            (
                &rule.meets,
                Outcome::StatedTermMeetsMinimum,
                Signal::OtherMatch,
            ),
            (&rule.issue, Outcome::PotentialIssue, Signal::PossibleIssue),
        ] {
            for restriction in [
                "This policy applies only to the pilot group.",
                "This clause does not apply to the pilot group.",
                "However, this benefit applies only when approved.",
                "This schedule applies only to the weekend team.",
                "This rate applies only to the pilot group.",
                "However, this period does not apply to new hires.",
            ] {
                let report = input(&[text, restriction]);
                let result = check(&report, &rule, Outcome::NeedsReview, restriction);
                assert_eq!(priority(&report, &rule), Signal::Inspect);
                assert!(
                    result
                        .evidence
                        .iter()
                        .any(|e| e.text == restriction.trim_end_matches('.')
                            && e.hundredths.is_none()
                            && matches!(e.location, Location::WordParagraph { paragraph: 2, .. }))
                );
            }
            for note in [
                "This policy applies online and in print.",
                "This schedule applies to all teams.",
                "This rate applies online.",
                "This period starts on Monday.",
            ] {
                let report = input(&[text, note]);
                check(&report, &rule, plain, note);
                assert_eq!(priority(&report, &rule), signal);
            }
        }
    }
}

#[test]
fn a_paraphrase_between_conflicting_figures_does_not_hide_either_value() {
    for rule in corpus().rules {
        for (first, last) in [(&rule.meets, &rule.issue), (&rule.issue, &rule.meets)] {
            let report = input(&[first, &rule.paraphrase, last]);
            let result = check(&report, &rule, Outcome::NeedsReview, "mixed contradiction");
            assert_eq!(priority(&report, &rule), Signal::Inspect);
            assert_eq!(result.evidence.len(), 3);
            for (index, expected) in [first, &rule.paraphrase, last].into_iter().enumerate() {
                let passage = &result.evidence[index];
                assert_eq!(passage.text, expected.trim_end_matches('.'));
                assert!(
                    matches!(passage.location, Location::WordParagraph { paragraph, .. }
                    if paragraph == index + 1)
                );
            }
            assert!(result.evidence[1].hundredths.is_none());
            for value in [rule.meets_hundredths, rule.issue_hundredths] {
                assert!(result.evidence.iter().any(|e| e.hundredths == Some(value)));
            }
        }
    }
}

#[test]
fn failed_readings_never_promote_an_adverse_fragment_to_a_flag() {
    for rule in corpus().rules {
        for status in [
            Status::Unreadable,
            Status::NeedsOcr,
            Status::PasswordProtected,
            Status::LimitExceeded,
        ] {
            let mut report = input(&[&rule.issue]);
            report.status = status;
            check(&report, &rule, Outcome::NeedsReview, "adverse fragment");
            assert_eq!(priority(&report, &rule), Signal::Inspect);
            report.units.clear();
            let result = check(&report, &rule, Outcome::NeedsReview, "failed empty reading");
            assert!(result.evidence.is_empty());
            assert_eq!(priority(&report, &rule), Signal::NoMatch);
        }
    }
}

fn priority(report: &Report, rule: &RuleCase) -> Signal {
    let scan = screen(report, "synthetic");
    assert_eq!(scan.signals.len(), complyph_checks::BASE_RULE_COUNT);
    assert!(
        scan.evidence
            .findings
            .iter()
            .all(|f| f.outcome == Outcome::NeedsContext)
    );
    assert!(!scan.evidence.context.operative_terms_confirmed);
    let index = scan
        .evidence
        .findings
        .iter()
        .position(|f| f.rule_id == rule.id)
        .unwrap();
    scan.signals[index]
}

#[test]
fn automatic_flags_use_all_twenty_rules_without_fabricating_reviewer_decisions() {
    for rule in corpus().rules {
        let classify = |report: &Report| priority(report, &rule);
        assert_eq!(
            classify(&input(&[&rule.issue])),
            Signal::PossibleIssue,
            "{}",
            rule.id
        );
        assert_eq!(
            classify(&input(&[&rule.meets])),
            Signal::OtherMatch,
            "{}",
            rule.id
        );
        assert_eq!(
            classify(&input(&[&rule.meets, &rule.issue])),
            Signal::Inspect,
            "{}",
            rule.id
        );
        assert_eq!(
            classify(&input(&[
                &rule.issue,
                "This applies only if the worker is eligible."
            ])),
            Signal::Inspect,
            "{}",
            rule.id
        );
        assert_eq!(
            classify(&input(&[&rule.paraphrase])),
            Signal::Inspect,
            "{}",
            rule.id
        );
        assert_eq!(classify(&input(&["Unrelated heading."])), Signal::NoMatch);
        let mut incomplete = input(&[&rule.issue]);
        incomplete.warnings.push("Missing page".into());
        assert_eq!(classify(&incomplete), Signal::Inspect);
        incomplete.warnings.clear();
        incomplete.engine = complyph_extract::OCR_ENGINE.into();
        assert_eq!(classify(&incomplete), Signal::Inspect);
        incomplete.status = Status::Unreadable;
        assert_eq!(classify(&incomplete), Signal::Inspect);
    }
}

// Paragraph numbers below count the memo lines, excluding the synthetic banner.
// One set of expectations applies to both formats, regardless of PDF line wraps.
#[test]
fn workplace_memos_keep_each_term_and_its_scope_in_both_formats() {
    use Outcome::{
        NeedsEvidence, NeedsReview, OutsideScope, PotentialIssue, StatedTermMeetsMinimum,
    };
    let corpus = corpus();
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/accuracy");
    assert_eq!(corpus.workplace.len(), 3);
    let mut errors = Vec::new();
    for (title, lines) in &corpus.workplace {
        let expected: &[(&str, Outcome, &[usize])] = match title.as_str() {
            "shift memo" => &[
                ("PH-LAB-083-01", NeedsReview, &[2, 3]),
                ("PH-LAB-085-01", PotentialIssue, &[4]),
                ("PH-LAB-095-01", PotentialIssue, &[6]),
                ("PH-LAB-087-01", NeedsReview, &[7, 8]),
            ],
            "payroll notice" => &[
                ("PH-SSS-TOTAL-01", StatedTermMeetsMinimum, &[2]),
                ("PH-SSS-EMPLOYER-01", NeedsReview, &[3, 4]),
                ("PH-SSS-EMPLOYEE-01", PotentialIssue, &[5]),
                ("PH-PHIC-RATE-01", StatedTermMeetsMinimum, &[6]),
                ("PH-PHIC-CEILING-01", NeedsReview, &[7, 9]),
            ],
            "onboarding guide" => &[
                ("PH-LAB-296-01", NeedsReview, &[2, 3]),
                ("PH-OSH-016-01", StatedTermMeetsMinimum, &[4]),
                ("PH-OSH-008-01", PotentialIssue, &[5]),
                ("PH-LAB-095-01", NeedsReview, &[7, 8]),
                ("PH-LAB-085-01", NeedsReview, &[9]),
            ],
            _ => panic!("Missing expectations for {title}"),
        };
        for (suffix, format) in [("docx", Format::Docx), ("pdf", Format::Pdf)] {
            let file = format!("Synthetic accuracy {title}.{suffix}");
            let report =
                complyph_extract::extract(format, &fs::read(directory.join(&file)).unwrap());
            assert_eq!(report.status, Status::Ready, "{file}");
            let scan = screen(&report, "synthetic");
            let saved = review(&report, "synthetic", context(false));
            assert_eq!(saved.findings.len(), 20);
            assert_eq!(scan.signals.len(), 20);
            for rule in &corpus.rules {
                let id = &rule.id;
                let (outcome, passages) = expected
                    .iter()
                    .find(|(key, _, _)| *key == id)
                    .map(|&(_, outcome, lines)| (outcome, lines))
                    .unwrap_or((
                        if id == "PH-HDMF-EE-LOW-01" {
                            OutsideScope
                        } else {
                            NeedsEvidence
                        },
                        &[],
                    ));
                let signal = match outcome {
                    PotentialIssue => Signal::PossibleIssue,
                    StatedTermMeetsMinimum => Signal::OtherMatch,
                    NeedsReview => Signal::Inspect,
                    _ => Signal::NoMatch,
                };
                let f = saved.findings.iter().find(|f| f.rule_id == *id).unwrap();
                let i = scan
                    .evidence
                    .findings
                    .iter()
                    .position(|f| f.rule_id == *id)
                    .unwrap();
                let automatic = &scan.evidence.findings[i];
                assert_eq!(automatic.outcome, Outcome::NeedsContext);
                if (f.outcome, scan.signals[i]) != (outcome, signal) {
                    errors.push(format!(
                        "{file} {id}: {:?}/{:?}, expected {outcome:?}/{signal:?}",
                        f.outcome, scan.signals[i]
                    ));
                    continue;
                }
                for finding in [f, automatic] {
                    assert_eq!(finding.evidence.len(), passages.len(), "{file} {id}");
                    for (e, &line) in finding.evidence.iter().zip(passages) {
                        assert_eq!(e.text, lines[line - 1].trim_end_matches('.'), "{file} {id}");
                        match (&e.location, suffix) {
                            (Location::WordParagraph { paragraph, .. }, "docx") => {
                                assert_eq!(*paragraph, line + 1)
                            }
                            (Location::PdfPage { page: 1 }, "pdf") => (),
                            _ => panic!("Wrong source for {file} {id}"),
                        }
                    }
                }
            }
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn leave_remains_unresolved_when_the_restriction_has_no_clear_other_term() {
    let leave = "Paid service incentive leave is four days per year.";
    let rule = &corpus().rules[5];
    assert_eq!(rule.id, "PH-LAB-095-01");
    for text in [
        format!("This rule applies only to field staff. {leave}"),
        format!("{leave} See appendix. This rule applies only to field staff."),
        format!("{leave} Regular meal break is 45 minutes. Unless the union agreement applies."),
        format!(
            "{leave} Regular meal break is 45 minutes. This policy applies only to field staff."
        ),
        format!(
            "{leave} Regular meal break is 45 minutes. This rule applies only to service incentive leave."
        ),
    ] {
        let report = input(&[&text]);
        check(&report, rule, Outcome::NeedsReview, &text);
        assert_eq!(priority(&report, rule), Signal::Inspect);
    }
    for other in [
        "Regular meal break is 45 minutes.",
        "SSS employee contribution rate is 6% of monthly salary credit.",
    ] {
        for (value, expected, signal) in [
            (leave, Outcome::PotentialIssue, Signal::PossibleIssue),
            (
                "Paid service incentive leave is five days per year.",
                Outcome::StatedTermMeetsMinimum,
                Signal::OtherMatch,
            ),
        ] {
            let text = format!("{value} {other} This rate applies only to the pilot group.");
            let report = input(&[&text]);
            check(&report, rule, expected, &text);
            assert_eq!(priority(&report, rule), signal);
        }
    }
}
