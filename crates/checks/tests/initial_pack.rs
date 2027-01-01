use complyph_checks::{
    Applicability::{Covered, OutsideScope, Unknown},
    Context, Outcome, RuleScope,
};
use complyph_extract::{Format, Location, Report, Status, TextUnit};
fn report(text: &str) -> Report {
    Report {
        reading: None,
        engine: complyph_extract::ENGINE.into(),
        ocr: None,
        format: Format::Docx,
        status: Status::Ready,
        summary: "Synthetic policy".into(),
        warnings: vec![],
        units: vec![TextUnit {
            location: Location::WordParagraph {
                part: "word/document.xml".into(),
                paragraph: 3,
                table_cell: None,
            },
            text: text.into(),
        }],
    }
}
fn scope() -> RuleScope {
    RuleScope{coverage:Covered,exceptions_reviewed:true,review_on:"2026-11-01".into(),basis:"Fictional worker/period: standard category, applicability, amendments, exceptions and source-specific base independently reviewed.".into()}
}
fn ctx(id: &str) -> Context {
    let mut c = Context {
        operative_terms_confirmed: true,
        ..Default::default()
    };
    c.additional_checks.insert(id.into(), scope());
    c
}
fn outcome(id: &str, text: &str, c: Context) -> Outcome {
    complyph_checks::review(&report(text), "fictional", c)
        .findings
        .into_iter()
        .find(|f| f.rule_id == id)
        .unwrap()
        .outcome
}
fn cases() -> serde_json::Value {
    serde_json::from_str(include_str!("../../../examples/expected-initial.json")).unwrap()
}
#[test]
fn independent_boundaries_and_exact_rates_do_not_round_or_infer_a_base() {
    for case in cases()["boundaries"].as_array().unwrap() {
        let id = case["id"].as_str().unwrap();
        let fmt = case["statement"].as_str().unwrap();
        let value = case["threshold"].as_i64().unwrap();
        let kind = case["comparison"].as_str().unwrap();
        for delta in [-1, 0, 1] {
            if value + delta < 0 {
                continue;
            }
            let text = fmt.replace("{}", &(value + delta).to_string());
            let issue = match kind {
                "maximum" => delta > 0,
                "minimum" => delta < 0,
                _ => delta != 0,
            };
            assert_eq!(
                outcome(id, &text, ctx(id)),
                if issue {
                    Outcome::PotentialIssue
                } else {
                    Outcome::StatedTermMeetsMinimum
                },
                "{id}: {text}"
            );
        }
        if id != "PH-LAB-296-01" {
            for delta in [-1i64, 1] {
                let scaled = value * 100 + delta;
                if scaled < 0 {
                    continue;
                }
                let text = fmt.replace("{}", &format!("{}.{:02}", scaled / 100, scaled % 100));
                let issue = match kind {
                    "maximum" => delta > 0,
                    "minimum" => delta < 0,
                    _ => true,
                };
                assert_eq!(
                    outcome(id, &text, ctx(id)),
                    if issue {
                        Outcome::PotentialIssue
                    } else {
                        Outcome::StatedTermMeetsMinimum
                    },
                    "{id}: {text}"
                );
            }
        }
    }
    assert_eq!(
        outcome(
            "PH-BIR-024-01",
            "Annual taxable compensation income zero-rate ceiling is PHP 250,000.00.",
            ctx("PH-BIR-024-01")
        ),
        Outcome::StatedTermMeetsMinimum
    );
    assert_eq!(
        outcome(
            "PH-LAB-296-01",
            "Probationary employment period is 6.01 months.",
            ctx("PH-LAB-296-01")
        ),
        Outcome::NeedsReview
    );
    assert_eq!(
        outcome(
            "PH-BIR-024-01",
            "Annual taxable compensation income zero-rate ceiling is PHP 9999999999.",
            ctx("PH-BIR-024-01")
        ),
        Outcome::NeedsReview
    );
}
#[test]
fn year_end_rollover_compares_only_assessed_terms_and_keeps_period_evidence() {
    let cases = cases();
    let boundaries = cases["boundaries"].as_array().unwrap();
    assert_eq!(boundaries.len(), 14);
    for case in boundaries {
        let id = case["id"].as_str().unwrap();
        let philhealth = matches!(
            id,
            "PH-PHIC-RATE-01" | "PH-PHIC-FLOOR-01" | "PH-PHIC-CEILING-01"
        );
        let value = case["threshold"].as_i64().unwrap();
        let mismatch = if case["comparison"] == "minimum" {
            value - 1
        } else {
            value + 1
        };
        let statement = |n: i64| {
            case["statement"]
                .as_str()
                .unwrap()
                .replace("{}", &n.to_string())
        };
        for date in ["2026-12-31", "2027-01-01", "2027-12-31"] {
            let mut c = ctx(id);
            c.additional_checks.get_mut(id).unwrap().review_on = date.into();
            for n in [value, mismatch] {
                let review =
                    complyph_checks::review(&report(&statement(n)), "fictional", c.clone());
                let f = review.findings.iter().find(|f| f.rule_id == id).unwrap();
                let expected = if philhealth && date.starts_with("2027") {
                    assert!(
                        f.explanation.contains("PhilHealth schedule")
                            && f.explanation.contains(date)
                    );
                    Outcome::NeedsReview
                } else if n == value {
                    Outcome::StatedTermMeetsMinimum
                } else {
                    Outcome::PotentialIssue
                };
                assert_eq!(f.outcome, expected, "{id} {n} {date}");
                assert_eq!(f.evidence[0].hundredths, Some(n as u32 * 100));
                assert_eq!(review.context.additional_checks[id].review_on, date);
                assert_eq!(
                    review.rule_pack_sha256,
                    Some(complyph_checks::rule_pack_sha256())
                );
            }
        }
        let mut c = ctx(id);
        let scope = c.additional_checks.get_mut(id).unwrap();
        scope.review_on = "2027-02-29".into();
        assert_eq!(
            outcome(id, &statement(value), c.clone()),
            Outcome::NeedsContext
        );
        c.additional_checks.get_mut(id).unwrap().review_on = "2027-06-30".into();
        assert_eq!(
            outcome(
                id,
                &format!("{}. {}.", statement(value), statement(mismatch)),
                c.clone()
            ),
            Outcome::NeedsReview
        );
        c.additional_checks.get_mut(id).unwrap().exceptions_reviewed = false;
        assert_eq!(outcome(id, &statement(value), c), Outcome::NeedsContext);
    }
}

#[test]
fn every_new_check_requires_facts_period_and_basis_and_preserves_explicit_exclusions() {
    for case in cases()["boundaries"].as_array().unwrap() {
        let id = case["id"].as_str().unwrap();
        let text = case["statement"]
            .as_str()
            .unwrap()
            .replace("{}", &case["threshold"].to_string());
        for missing in 0..7 {
            let mut c = ctx(id);
            let s = c.additional_checks.get_mut(id).unwrap();
            match missing {
                0 => s.coverage = Unknown,
                1 => s.exceptions_reviewed = false,
                2 => s.review_on.clear(),
                3 => s.review_on = "2026-02-30".into(),
                4 => s.basis.clear(),
                5 => s.basis = "x".repeat(4001),
                _ => s.basis = "bad\0control".into(),
            };
            assert_eq!(
                outcome(id, &text, c),
                Outcome::NeedsContext,
                "{id}, missing {missing}"
            );
        }
        let mut c = ctx(id);
        c.additional_checks.get_mut(id).unwrap().coverage = OutsideScope;
        assert_eq!(outcome(id, &text, c), Outcome::OutsideScope);
        for date in ["1900-01-01", "2028-01-01"] {
            let mut c = ctx(id);
            c.additional_checks.get_mut(id).unwrap().review_on = date.into();
            assert_eq!(outcome(id, &text, c), Outcome::NeedsReview, "{id} {date}");
        }
        let mut c = ctx(id);
        c.operative_terms_confirmed = false;
        assert_eq!(outcome(id, &text, c), Outcome::NeedsContext);
    }
    for (date, expected) in [
        ("2024-02-29", true),
        ("2025-02-29", false),
        ("2026-04-31", false),
        ("2026-11-01", true),
        ("2026-1-01", false),
        ("2026-11-00", false),
        ("2026-13-01", false),
    ] {
        assert_eq!(complyph_checks::valid_date(date), expected, "{date}");
    }
}
#[test]
fn quotes_conditions_conflicts_incomplete_reading_and_missing_terms_stay_unresolved() {
    for case in cases()["boundaries"].as_array().unwrap() {
        let id = case["id"].as_str().unwrap();
        let fmt = case["statement"].as_str().unwrap();
        let text = fmt.replace("{}", &case["threshold"].to_string());
        for modified in [
            format!("Example: {text}"),
            format!("\"{}\".", text.trim_end_matches('.')),
            format!("{}; unless approved.", text.trim_end_matches('.')),
            format!("{text} Subject to approval."),
            format!(
                "{text} {}",
                fmt.replace("{}", &(case["threshold"].as_i64().unwrap() + 1).to_string())
            ),
        ] {
            assert_eq!(
                outcome(id, &modified, ctx(id)),
                Outcome::NeedsReview,
                "{id}: {modified}"
            );
        }
        let mut input = report(&text);
        input.warnings.push("Unread page".into());
        let r = complyph_checks::review(&input, "fictional", ctx(id));
        assert_eq!(
            r.findings.iter().find(|f| f.rule_id == id).unwrap().outcome,
            Outcome::NeedsReview
        );
        assert_eq!(
            outcome(id, "Fictional introduction only.", ctx(id)),
            Outcome::NeedsEvidence
        );
    }
    let id = "PH-NPC-038-01";
    let mut input = report(
        "Required breach notifications to the NPC and affected data subjects are sent within 72 hours of knowledge or reasonable belief.",
    );
    input.units.push(TextUnit {
        location: Location::WordParagraph {
            part: "word/document.xml".into(),
            paragraph: 4,
            table_cell: None,
        },
        text: "Unless management authorizes a delay.".into(),
    });
    let r = complyph_checks::review(&input, "fictional", ctx(id));
    let f = r.findings.iter().find(|f| f.rule_id == id).unwrap();
    assert_eq!(f.outcome, Outcome::NeedsReview);
    assert_eq!(f.evidence.len(), 2);
    assert!(f.evidence[1].text.contains("Unless"));
}
#[test]
fn source_pins_quotes_and_complete_offline_sections_are_anchored_to_eight_agency_sources() {
    let temp = tempfile::tempdir().unwrap();
    let catalog = complyph_library::LibraryCatalog::open(temp.path()).unwrap();
    assert_eq!(complyph_checks::source_pins().len(), 8);
    assert_eq!(complyph_checks::initial_rules().len(), 44);
    assert_eq!(complyph_checks::RULE_COUNT, 50);
    for rule in complyph_checks::initial_rules() {
        let saved = catalog.snapshot_by_key(&rule.source.key).unwrap();
        assert_eq!(
            saved.metadata.provenance,
            complyph_library::Provenance::AgencyDownload
        );
        assert!(rule.source.matches(&saved.raw, &saved.text));
        assert!(!rule.source.matches(b"changed", &saved.text));
        assert!(!rule.source.matches(&saved.raw, "changed"));
        let start = saved.text.find(&rule.provision.start).unwrap();
        let end = saved.text[start + rule.provision.start.len()..]
            .find(&rule.provision.end)
            .unwrap()
            + start
            + rule.provision.start.len();
        assert!(saved.text[start..end].contains(&rule.quote), "{}", rule.id);
    }
}

#[test]
fn every_initial_rule_requires_separate_ocr_confirmation_and_supported_provenance() {
    for case in cases()["boundaries"].as_array().unwrap() {
        let id = case["id"].as_str().unwrap();
        let text = case["statement"]
            .as_str()
            .unwrap()
            .replace("{}", &case["threshold"].to_string());
        let mut input = report(&text);
        input.engine = complyph_extract::OCR_ENGINE.into();
        input.format = Format::Pdf;
        input.units[0].location = Location::PdfPage { page: 1 };
        input.warnings = vec![complyph_extract::OCR_WARNING.into()];
        input.ocr = Some(complyph_extract::OcrInfo {
            processing: Some(Default::default()),
            engine_version: "synthetic-validation".into(),
            renderer: "pdfium-8165".into(),
            language: "eng".into(),
            model_sha256: complyph_extract::OCR_MODEL_SHA256.into(),
            confidence_threshold: 8000,
            pages: vec![complyph_extract::OcrPage {
                processing: Some(Default::default()),
                page: 1,
                words: 20,
                uncertain: vec![],
            }],
        });
        let result = |input: &Report, c: Context| {
            complyph_checks::review(input, "fictional", c)
                .findings
                .into_iter()
                .find(|f| f.rule_id == id)
                .unwrap()
                .outcome
        };
        assert_eq!(result(&input, ctx(id)), Outcome::NeedsReview);
        let mut c = ctx(id);
        c.ocr_text_confirmed = true;
        assert_eq!(result(&input, c.clone()), Outcome::StatedTermMeetsMinimum);
        input.ocr.as_mut().unwrap().model_sha256 = "modified model".into();
        assert_eq!(result(&input, c), Outcome::NeedsReview);
    }
}
#[test]
fn mutually_exclusive_pagibig_bands_and_old_six_rule_contexts_never_gain_eligibility() {
    let mut c = ctx("PH-HDMF-EE-HIGH-01");
    c.additional_checks
        .insert("PH-HDMF-EE-LOW-01".into(), scope());
    for id in ["PH-HDMF-EE-HIGH-01", "PH-HDMF-EE-LOW-01"] {
        assert_eq!(
            outcome(
                id,
                "Pag-IBIG employee mandatory savings rate is 2% of applicable fund salary.",
                c.clone()
            ),
            Outcome::NeedsContext
        );
    }
    let old = serde_json::json!({"operative_terms_confirmed":true,"normal_hours":"covered","ordinary_overtime":"covered","night_differential":"covered"});
    let c: Context = serde_json::from_value(old.clone()).unwrap();
    assert!(c.additional_checks.is_empty());
    let mut r = serde_json::to_value(complyph_checks::review(
        &report("Fictional policy."),
        "old",
        c,
    ))
    .unwrap();
    r.as_object_mut().unwrap().remove("rule_pack_sha256");
    r["context"] = old;
    r["engine"] = "complyph-labor-4".into();
    r["findings"].as_array_mut().unwrap().truncate(6);
    let old: complyph_checks::Review = serde_json::from_value(r).unwrap();
    assert_eq!(old.findings.len(), 6);
    assert!(old.rule_pack_sha256.is_none());
    assert!(
        old.findings
            .iter()
            .all(|f| f.source.is_none() && f.provision.is_none())
    );
}
#[test]
fn real_pdf_word_baselines_issues_and_ambiguity_follow_independent_expected_outcomes() {
    let value = cases();
    for (name, case) in value["cases"].as_object().unwrap() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples")
            .join(name);
        let bytes = std::fs::read(path).unwrap();
        let format = if name.ends_with("pdf") {
            Format::Pdf
        } else {
            Format::Docx
        };
        let input = complyph_extract::extract(format, &bytes);
        assert_eq!(input.status, Status::Ready, "{name}: {:?}", input.warnings);
        let c = serde_json::from_value(case["context"].clone()).unwrap();
        let r = complyph_checks::review(&input, "fictional", c);
        let actual =
            serde_json::to_value(r.findings.iter().map(|f| f.outcome).collect::<Vec<_>>()).unwrap();
        assert_eq!(actual, case["outcomes"], "{name}");
    }
}

#[test]
fn expanded_terms_have_independent_boundaries_and_scope_gates() {
    use complyph_checks::Signal;
    let controls: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("fixtures/workplace.json")).unwrap();
    let ids: std::collections::BTreeSet<_> =
        controls.iter().map(|v| v["id"].as_str().unwrap()).collect();
    assert_eq!(ids.len(), 30);
    assert_eq!(
        ids,
        complyph_checks::initial_rules()
            .iter()
            .filter(|r| r.on_match)
            .map(|r| r.id.as_str())
            .collect()
    );
    for case in controls {
        let id = case["id"].as_str().unwrap();
        let template = case["statement"].as_str().unwrap();
        let limit = case["threshold"].as_i64().unwrap();
        let sentence = |n: i64| template.replace("{}", &format!("{}.{:02}", n / 100, n % 100));
        let valid = sentence(limit);
        for delta in [-1, 0, 1] {
            let statement = sentence(limit + delta);
            let issue = match case["comparison"].as_str().unwrap() {
                "minimum" => delta < 0,
                "maximum" => delta > 0,
                "exact" => delta != 0,
                _ => unreachable!(),
            };
            let scan = complyph_checks::screen(&report(&statement), "sample");
            let hits: Vec<_> = scan
                .evidence
                .findings
                .iter()
                .zip(&scan.signals)
                .filter(|(_, s)| **s != Signal::NoMatch)
                .collect();
            assert_eq!(
                hits.iter()
                    .map(|(f, _)| f.rule_id.as_str())
                    .collect::<Vec<_>>(),
                [id],
                "{statement}"
            );
            assert_eq!(
                hits[0].0.evidence[0].hundredths,
                Some((limit + delta) as u32),
                "{statement}"
            );
            assert_eq!(hits[0].0.outcome, Outcome::NeedsContext);
            assert_eq!(
                *hits[0].1,
                if issue {
                    Signal::PossibleIssue
                } else {
                    Signal::OtherMatch
                }
            );
            assert_eq!(
                outcome(id, &statement, ctx(id)),
                if issue {
                    Outcome::PotentialIssue
                } else {
                    Outcome::StatedTermMeetsMinimum
                },
                "{statement}"
            );
        }
        for text in [
            valid.trim_end_matches('.').to_owned() + "?",
            format!("{valid} {}", sentence(limit + 1)),
            format!("{valid} Unless otherwise agreed."),
        ] {
            assert_eq!(
                outcome(id, &text, ctx(id)),
                Outcome::NeedsReview,
                "{id}: {text}"
            );
        }
        let mut c = ctx(id);
        c.additional_checks.get_mut(id).unwrap().review_on = "2028-01-01".into();
        assert_eq!(outcome(id, &valid, c), Outcome::NeedsReview);
        let mut c = ctx(id);
        c.additional_checks.get_mut(id).unwrap().exceptions_reviewed = false;
        assert_eq!(outcome(id, &valid, c), Outcome::NeedsContext);
        let mut c = ctx(id);
        c.additional_checks.get_mut(id).unwrap().coverage = OutsideScope;
        assert_eq!(outcome(id, &valid, c), Outcome::OutsideScope);
        assert_eq!(
            outcome(id, "An unrelated statement.", ctx(id)),
            Outcome::NeedsEvidence
        );
        let mut bad = report(&valid);
        bad.warnings.push("Incomplete reading".into());
        let review = complyph_checks::review(&bad, "sample", ctx(id));
        assert_eq!(
            review
                .findings
                .iter()
                .find(|f| f.rule_id == id)
                .unwrap()
                .outcome,
            Outcome::NeedsReview
        );
    }
}

#[test]
fn hr_topics_are_bounded_located_and_separate_from_numeric_results() {
    let examples = [
        "Regional minimum wage",
        "Payroll deductions",
        "13th-month pay",
        "Paternity leave",
        "Solo parent leave",
        "Special leave for women",
        "Fixed-term employment",
        "Regularization",
        "Notice to explain",
        "Separation pay",
        "Sexual harassment",
        "Gender discrimination",
        "Privacy notice",
        "Records retention schedule",
        "Safety committee",
        "PhilHealth contributions",
    ];
    let text = examples.join(". ");
    let mut doc = report(&text);
    doc.units.push(doc.units[0].clone());
    let scan = complyph_checks::screen(&doc, "synthetic");
    assert_eq!(scan.evidence.hr_prompts.len(), examples.len());
    assert_eq!(
        scan.evidence.findings.len(),
        complyph_checks::BASE_RULE_COUNT
    );
    assert!(
        scan.signals
            .iter()
            .all(|s| *s == complyph_checks::Signal::NoMatch)
    );
    for (prompt, example) in scan.evidence.hr_prompts.iter().zip(examples) {
        assert!(example.contains(&prompt.passage), "{example}");
        assert!(prompt.authority.len() > 5 && prompt.question.len() > 20);
        assert_eq!(prompt.location, doc.units[0].location);
    }
    let mut old = serde_json::to_value(scan.evidence).unwrap();
    old.as_object_mut().unwrap().remove("hr_prompts");
    let restored: complyph_checks::Review = serde_json::from_value(old.clone()).unwrap();
    assert!(restored.hr_prompts.is_empty());
    assert_eq!(serde_json::to_value(restored).unwrap(), old);
}

#[test]
fn adjacent_pay_components_do_not_hide_independent_issues() {
    let text = "Weekly rest period is 12 consecutive hours after every six consecutive normal work days. Scheduled rest day premium is 30% of the regular wage. SSS minimum monthly salary credit is PHP 5,000. SSS maximum MSC is PHP 34,000.";
    let raw = complyph_checks::screen(&report(text), "synthetic");
    let signals: Vec<_> = raw
        .evidence
        .findings
        .iter()
        .zip(raw.signals)
        .filter(|(_, s)| *s != complyph_checks::Signal::NoMatch)
        .map(|(f, s)| (f.rule_id.as_str(), s))
        .collect();
    use complyph_checks::Signal::*;
    assert_eq!(
        signals,
        [
            ("PH-LAB-091-01", PossibleIssue),
            ("PH-LAB-REST-PREM", OtherMatch),
            ("PH-SSS-MSC-MIN", OtherMatch),
            ("PH-SSS-MSC-MAX", PossibleIssue)
        ]
    );
}

#[test]
fn common_pay_frequency_and_upper_tax_band_wording_keep_their_meaning() {
    let id = "PH-LAB-PAY-FREQ";
    assert_eq!(
        outcome(id, "Wages are paid once a month.", ctx(id)),
        Outcome::PotentialIssue
    );
    assert_eq!(
        outcome(id, "Wages are paid twice a month.", ctx(id)),
        Outcome::StatedTermMeetsMinimum
    );
    let text = "Marginal tax rate on annual taxable income over PHP 250,000 but not over PHP 400,000 is 15%.";
    let review = complyph_checks::review(&report(text), "test", ctx("PH-BIR-MARG-250K"));
    assert_eq!(review.findings.len(), 21);
    assert_eq!(
        review.findings.last().unwrap().outcome,
        Outcome::StatedTermMeetsMinimum
    );
}
