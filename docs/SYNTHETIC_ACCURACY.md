# Expanded synthetic accuracy profile

`synthetic-accuracy-v1` exercises the existing twenty numeric checks with broader
wording and reading cases. Its hand-authored oracle is
[`corpus.json`](../crates/checks/tests/fixtures/accuracy/corpus.json).
Expected statements, exact hundredths and outcomes are fixed test inputs; they
are not captured from the checking engine's current answers. Review contexts use
the complete existing `expected-initial.json` fixture, with the higher/lower
Pag-IBIG employee bands selected separately.

## Coverage

Twenty rule rows and three workplace scenarios drive twenty test groups. The groups include transformed inputs
and repeated contexts; they are not independently reviewed legal opinions.

| Group | Expected behavior |
| --- | --- |
| Supported wording | Exact values and outcomes survive uppercase text and soft line wrapping. Decimal and monetary comma groups remain intact. |
| Unsupported wording | The twenty semantic paraphrases and prefixed/quoted examples require human review. A number in an unsupported sentence does not establish a numeric result. |
| Explicit conditions | Semicolon qualifiers, following sentences and following paragraphs keep the term unresolved. The condition and its location remain in the evidence. |
| Exception wording | Five following clauses qualify both passing and adverse terms across all twenty checks. The similar word “Exceptional” alone leaves the original comparison intact. |
| Mixed restatements | An unsupported restatement of an adverse term beside a supported passing term requires review in either order. Both passages remain visible. |
| Truncated containers | The intact Word and PDF wrapping fixtures must read successfully. Cutting either file at eight bytes or halfway through must leave no extracted units or numeric evidence. |
| Conflicts and repetition | Both orderings of contradictory figures require review and preserve both values. Equal repeated values remain consistent; more than 32 evidence entries forces review. |
| Missing/incomplete readings | Missing statements need evidence. Partial text in non-ready reports, omitted-content warnings and an unknown reader engine cannot establish a numeric outcome. |
| Legacy line boundaries | Complete line-based statements without punctuation remain supported. Wrapping and newline-adjacent conditions preserve their qualifiers. |
| Rule isolation | Supported weekly-rest wording containing “normal workdays” does not contaminate the daily-hours finding. Both employee contribution bands are checked separately. |
| Mixed terms | Change one term in a policy with 19 applicable rules. Check that only the intended finding changes and that the excluded employee band stays outside scope. |
| Automatic flags | Initial priorities reflect evidence quality without assuming any HR decisions. |
| Questions | A figure ending in a question mark stays available for inspection without supplying an operative amount. An unrelated question before a supported statement leaves the statement intact. |
| Layout before exceptions | Trailing spaces, line breaks and nonbreaking spaces after a figure cannot separate it from an exception in the next paragraph. |
| Explicit restrictions | “This policy applies only”, “This clause does not apply” and “This benefit applies only” retain the qualifying paragraph. “This policy applies online” is a negative control. |
| Mixed contradictions | A paraphrase between opposing figures in either order preserves all three passages and their locations. |
| Failed readings | A partial adverse term requires inspection. A failed empty reading produces no automatic match. Both require review when a covered check is requested. |
| Real documents | Eleven Word and six PDF fixtures pass through the actual extractor and all twenty findings. Covered findings match their explicit oracles. |

The original seventeen test-only documents cover questions, supported soft wrapping, attached and
following conditions, conflicting figures, unsupported paraphrases, absent
evidence, an omitted embedded object, malformed Word XML and the lower employee
contribution band. Omitted content requires review, and malformed Word XML must
produce no partial reading. The tests also check exact numeric evidence for
accepted statements and the source-location type for generated Word/PDF evidence.

The mixed-term test exercises 152 scenarios across two contribution bands,
19 applicable rules per band and four changes per rule. It checks one adverse
term among acceptable terms, then one acceptable, absent or explicitly
qualified term among adverse terms. Every scenario checks all twenty outcomes.
The qualified term must retain the figure and the following exception at their
respective paragraph locations.

The mixed Word and PDF fixtures combine three potential issues, an exception,
an unsupported paraphrase, conflicting figures, an omitted employer rate and
twelve acceptable terms. The excluded employee band accounts for the twentieth
finding. The hand-authored `mixed_overrides` in the corpus apply to the active
rules in those two documents. The generator reads only the inputs.

Fixtures are stored under `crates/checks/tests/fixtures/accuracy`, separately from
the installed Samples. Their names and contents are explicitly synthetic. The
standard-library generator uses fixed ZIP metadata, stored entries and deterministic
PDF objects; fixture verification needs no Office installation or additional Python
packages.

## Workplace documents

The development build adds six files. The same shift memo, payroll notice and
onboarding guide are each read as Word and PDF. The text is in the corpus under
`workplace`. The independent expectations in
[`synthetic_accuracy.rs`](../crates/checks/tests/synthetic_accuracy.rs) specify
the outcome and source lines for each relevant term. The test also checks for
unintended findings on absent topics and preserves the out-of-scope contribution
band. It compares 120 findings in each of two modes, automatic screening and
review with synthetic scope facts.

| Document | Behavior to verify |
| --- | --- |
| Shift memo | Inspect the restricted nine-hour schedule and overtime provision. Flag the short meal break and four-day leave term in both formats. |
| Payroll notice | Inspect the employer rate limited to a pilot group. Still flag the separate employee rate, keep both conflicting ceilings, and leave the absent floor without evidence. |
| Onboarding guide | Inspect the limited probation period, conditional leave and meal question. Keep the equipment charge visible as a possible issue. |

The standalone baseline produced seven unexpected outcomes in these six files.
Four restricted figures produced possible issues and two restricted rates looked
acceptable. The matcher now keeps an adjacent sentence beginning with “This
schedule”, “This rate” or “This period” when it says “applies only” or “does
not apply”. The seventh mismatch occurred only in PDF. An overtime restriction
on the same page suppressed a leave flag that was visible in Word.

For leave, an explicit restriction on “this rule”, “term”, “clause”, “rate”,
“schedule” or “period” after a different fully recognized term no longer
affects the whole page. A general policy exception, an unassigned restriction
or a condition immediately following the leave statement still requires review.
This is an adjacency heuristic. Verify the scope in the original, especially
when a reference spans several paragraphs or the reading order is unclear.

## Reproduced findings

The new cases failed against the previous implementation and exposed three
technical defects in the older labour comparisons:

1. Splitting at a semicolon could detach an explicit condition and leave an
   apparently unconditional supported numeric statement. Following conditions
   also needed evidence retention across the six original comparisons.
2. Splitting a supported statement at soft line breaks could hide its complete
   wording. Complete supported sentences are now matched with normalized
   whitespace, while complete legacy line-based statements retain their boundaries.
3. The daily-hours topic matcher could also match the plural “normal workdays” in
   a supported weekly-rest clause, producing an unrelated manual-review flag.
   Word boundaries separate those terms.

The 13 December follow-up reproduced a passing numeric finding despite a
following “Only if” restriction. A shared clause matcher now recognizes that
form, “Provided, however, that”, explicit exclusions, labelled exceptions and
“However, this applies only when”. It keeps the original value and the
qualifying paragraph together for review. This finite phrasing list cannot
resolve which exclusions apply to a particular person.

The 31 December follow-up reproduced three errors. Removing question marks
made proposed figures look like declarations. Empty fragments left by trailing
whitespace hid an exception in the next paragraph for some checks. The clause
matcher also missed explicit restrictions naming a policy, clause or benefit.
The reader now retains question marks in the evidence, skips empty fragments
and recognizes those three labels. The two question fixtures exercise the
Word and PDF extractors with different contribution bands. A question whose
punctuation was lost during extraction can still look like a statement.

The corrections preserve the twenty checks, numeric thresholds, source
pins, applicability facts, date profiles, persisted review schemas and native/OCR
baseline. The compiled checking-profile hash changes with the implementation;
earlier saved reviews keep their recorded findings and provenance.

## Verification

Run the fast gate before broader tests:

```text
python -m unittest discover -s scripts/tests -p test_accuracy_fixtures.py
cargo test -p complyph-checks --test synthetic_accuracy --locked
```

Both the Windows and Linux CI jobs are configured to run this gate before their broader tests and
expensive Windows OCR/build/install work. The generator's read-only check detects
missing or changed fixture bytes; a separate test confirms it does not silently
repair a changed fixture. Fixture names are constrained to the test directory.

To verify bytes directly, run
`python scripts/generate-accuracy-fixtures.py --check`. To deliberately regenerate
all 23 test documents after reviewing a corpus change, omit `--check`.
The generator leaves the hand-authored expectations intact.

## Interpretation limits

Passing establishes the defined technical behaviors on these synthetic inputs.
Numeric interpretation remains limited to the supported complete-statement
patterns. Unsupported paraphrases continue to require review. The suite does not
estimate real-world sensitivity/specificity, infer worker eligibility, refresh
legal sources or establish legal completeness. These examples have no independent legal validation and do not test live AI.
Existing OCR accuracy, sandbox and installed acceptance profiles remain required.
