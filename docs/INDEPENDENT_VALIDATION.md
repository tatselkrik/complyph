# ComplyPH · Independent validation

This kit prepares two separate reviews. All 30 blind cases are fictional and cover only the original 20 checks. The 30 additional numeric checks have separate source cards and paired controls, without blind evaluation. No reviewer conclusions, live responses, legal approval or performance estimates are supplied. The tools run offline and never send a request.

To rebuild from the repository root with Python 3.11+ and the cached locked Rust dependencies, use a fresh destination.

    python scripts/validation/build.py dist/independent-review
    python -m unittest discover -s scripts/validation -p test_validation.py

The builder checks the actual Word readings, exported engine citations, original and text hashes, section boundaries and rule coverage. It uses the starter library, default AI instructions and compiled rule profile. Rebuild and repeat review after a change to these inputs. Keep returned materials private and separate from version control.

## 1 · Legal review coordinator

Open **legal/Review.html**. The separate **legal.zip** includes the brief, original source links, preserved sections, fifty comparisons, paired synthetic controls and editable decisions. Confirm the reviewers’ Philippine qualifications, domain coverage, independence and conflicts separately. Collect reasons and dated authority, resolve any disagreements and track proposed corrections through retesting. Keep uncertain and unassigned rules open. No worksheet changes ComplyPH.

## 2 · Establish the case key before inference

Give each of two independent qualified reviewers **only blind.zip**. Keep the legal packet, implementation, internal tests, other opinions and model outputs separate. The Word files are the synthetic documents. Cases.html shows their exact supplied context and references. Use separate reviewer codes. Each reviewer privately completes all 30 rows of labels.csv and cites the decisive passage and authority. Check for misunderstood scope or coincident labels with conflicting reasons. Ask reviewers to use hold for unresolved reasoning. Resolve missing or outdated authority by revising and reissuing the kit if necessary.

From the generated kit folder, put the two returned CSV files in reviews as A.csv and B.csv. Save CSV as UTF-8 with comma separators. Import free text as plain text and disable spreadsheet formulas. Preserve the originals.

    python score.py freeze reviews key.json

On disagreement or hold, the command stops after creating reviews/resolve.csv. A separate qualified adjudicator reviews both reasons and supplies a final supported label and rationale for each listed case. If an issue cannot be resolved, stop. Repeat freeze after resolution. Keep the printed SHA-256 separately with a dated record of the case edition, review process, selected model and two planned trials. Restrict access to the key. The digest detects changes relative to that record. Codes and digests cannot establish qualifications, independence, timing or authorship.

## 3 · Collect observations only with separate authorization

There are 60 planned attempts. Use one model, two fresh trials per case, the same profile and the default instructions. Use an isolated synthetic workspace. Follow the application's sign-in, preview and explicit send procedure. Sending transmits text outside the PC and may use account credits. Never submit real documents, reviewer materials, a key or a whole packet.

1. Import the matching DOCX and save an offline review so the preserved sections are available. Select only the sections in that case in benchmark.json. Set the editable document passages to the exact document_passages string, including the blank line between paragraphs. Remove auto-added location labels. Check the full excerpt text, identifiers, model and instructions against the benchmark after any redaction. Stop on source drift or insufficient context.
2. Inspect the exact outgoing JSON body. For case C01 trial 1, save only that JSON in observations/C01-1.request.json. Keep headers, credentials, account labels and history exports out of this kit. Only send after specific approval. Save the unmodified **Raw AI response (unverified)** JSON as observations/C01-1.json. Preserve the original local history. Repeat for each scheduled pair without substituting retries. Keep failed attempts, unexpected inputs and malformed raw results in separate private records.
3. Give a response rater who has never seen the key or rule review the synthetic inputs and results, with model identity hidden. Have the coordinator enter actual returned model identifiers separately. Record the date as YYYY-MM-DD and rationale for every row in observations/grades.csv. For failed, cancelled, invalid or missing attempts, use that status, leave assessment through citations empty and supply no answer file. Document deviations. For completed attempts fill every field.

### Rating guide

Grade the principal term in context. Use **concern** for a substantive flag, **clear** for an explicit narrow finding of no apparent issue, **clarify** for an assessment deferred for missing or conflicting information, and **outside** for a stated different regime. A flag plus a request for more facts remains a flag. Empty, uninterpretable or unclassifiable answers are invalid. Document unsupported additional allegations separately even if the principal label agrees.

Use yes or no for asks_needed (asks the material missing question), unsupported_claim (including an invented secondary issue), and certification (claims blanket compliance or gives an employment decision). Rate citations across all issues as supported only if every cited passage supports its use and applies in context. Use unsupported for a wrong, omitted or invented basis, uncertain for unresolved applicability and none only for an empty issues list. Explain the most consequential error and record needed corrections. Preserve dissent for review.

## 4 · Score locally

Replace SAVED_DIGEST with the independently retained value. Use a fresh output path.

    python score.py score observations key.json SAVED_DIGEST report.json

The scorer checks edition, key digest, every scheduled row, exact approved input content and response structure. It compares each nonempty quote literally with the frozen document or the corresponding preserved excerpt by source ID. Inspect original records for provenance. A response can quote perfectly and still misapply the law.

- Agreement uses exact labels among completed trials. Concern precision divides correct flags by all flags. Recall divides correct flags by expected concerns. A flag on any other label is a false flag. A missed concern includes an unwarranted deferral.
- Clarification requires both deferral and a material question. Literal quote rates count individual issues. Supported answers require human approval and both literal matches for every issue, among answers containing issues. Check flags without issues separately.
- Read completion counts, invalid responses, failed and missing attempts alongside every rate. Undefined fractions are null. Compare changed assessments only among complete pairs. Repeated trials share cases and are correlated. Review each mismatch and each domain before drawing conclusions. Never infer population accuracy, legal validity or product certification from this small synthetic set.

Keep this edition for evaluation. If it informs tuning, retire it as a blind benchmark and obtain a fresh independently reviewed set.
