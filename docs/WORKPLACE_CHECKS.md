# Additional Philippine workplace checks

These checks supplement the [original 20](INITIAL_CHECKS.md). Open a PDF or DOCX to screen all 50 comparisons. A review includes the 20 base checks and any additional check with matching wording or a scope opened in **Advanced checks**. Items with no matching passage and no requested scope stay out of the additional results. Silence cannot establish compliance or a violation.

Each of the 30 additions uses a preserved provision, explicit wording, a unit and a comparison. **HR review** asks for coverage, exceptions, the relevant date and the factual basis. Check the original and any applicable agreements, amendments or special rules before confirming. A formal comparison covers dates from January 2025 through December 2027, subject to source holds. This is an app coverage interval. The existing three PhilHealth checks still stop in December 2026.

## What to try

In a fictional policy, put “Wages are paid every 18 days.” and “Paid maternity leave for live birth is 90 days.” in separate paragraphs. Open the file, inspect the two preliminary flags and select **Legal basis**. Try changing the leave wording to a question or adding a conflicting statement. The figure should stay open for review. A rate or interval by itself cannot establish what an employee received.

## Supported comparisons

| Subject | What the app compares | Confirm separately |
| --- | --- | --- |
| Wage schedule (2) | Days between payments and payments per month | Payroll basis, dates, task work, disruption and exceptions |
| Premiums and holidays (5) | Extra rates for scheduled rest days, special non-working days and their overlap, plus total pay on worked and unworked regular holidays | Official day classification, schedule, attendance, coverage and higher terms. Keep first-eight-hour pay distinct from overtime |
| Maternity (9) | Live birth, pregnancy loss, extra solo-parent leave, optional unpaid extension and its notice, compulsory postnatal leave, maximum allocation, employer advance and SSS contribution condition | Worker status, qualifying circumstances, dates, allocation, special payment rules and medical emergencies. Never infer eligibility or actual benefits |
| Termination (6) | Redundancy notice to worker and DOLE separately, redundancy floor and per-year component, retrenchment per-year component and qualifying service fraction | Actual ground, notices, greater applicable amount, pay base, service dates and lawful process. The app does not decide whether dismissal is valid |
| SSS (2) | Minimum and maximum monthly salary credit | Standard business employee schedule, special categories, actual contribution bracket and fund components |
| BIR (6) | Five marginal rates on the excess in the stated annual income bands and the combined 13th-month and other benefits exclusion | Annual taxable basis, residency, fixed components, other income, withholding and applicable exemptions. No tax return or payslip calculation |

The [fictional boundary examples](../crates/checks/tests/fixtures/workplace.json) use hundredths for the reference value. The ordinary precise sentence patterns accept up to two decimal places. They are deliberately narrow. Missing topics, unusual paraphrases, tables, footnotes, competing interpretations and unrecognized conditions still need human review.

## Questions for HR

Expand **Questions for HR** above the results. These are keyword prompts. Each displays the first matching phrase and location, a question and a reference to consult. They are saved with the review and included in the PDF, separately from numeric findings. Use the document notes to record your assessment. Historical reviews keep their original results.

The 16 topics are regional wage orders, deductions, 13th-month entitlement, paternity leave, solo-parent leave, special leave for women, employment classification, regularization, termination procedure, separation pay, harassment and Safe Spaces, equal treatment, employee data, retention, workplace safety arrangements and contribution records. A prompt can appear for a compliant policy, a question or a quoted example. No regional wage table, harassment determination, staffing matrix, remittance calculation or consent determination is automated.

## Source review

The numeric pack retains its exact local source hashes and section boundaries. The new comparisons draw on the preserved Labor Code, R.A. 11210, R.A. 11199 and R.A. 10963. Confirm the operative version for the review date. Older compilations can contain outdated dates, numbering or transcription artifacts. Only the specified comparison is in scope.

- [Labor Code, Book III](https://dole.gov.ph/book-3-conditions-of-employment/) and [DOLE monetary benefits handbook](https://ro5.dole.gov.ph/wp-content/uploads/2025/06/Workers-Statutory-Monetary-Benefits-Handbook-2024-Edition.pdf) for wages, premiums and leave.
- [Book VI](https://dole.gov.ph/book-6-post-employment/) for employment status and termination. Article 298 corresponds to Article 283 in the preserved compilation.
- [Expanded Maternity Leave Act](https://lawphil.net/statutes/repacts/ra2019/ra_11210_2019.html), sections 3, 5, 6 and 9, and the [SSS implementation rules](https://www.sss.gov.ph/wp-content/uploads/2022/04/IRR-RA-11210_resized_2.pdf).
- [SSS schedule](https://www.sss.gov.ph/pay-contribution/), [BIR Table 2](https://bir-cdn.bir.gov.ph/BIR/pdf/RMC%20No.%2034-2025%20Annex%20A.pdf) and [TRAIN Act](https://lawphil.net/statutes/repacts/ra2017/ra_10963_2017.html), sections 5 and 9.
- Manual prompts also point to [regional wage orders](https://nwpc.dole.gov.ph/), [paternity leave](https://lawphil.net/statutes/repacts/ra1996/ra_8187_1996.html), [solo parents](https://www.lawphil.net/statutes/repacts/ra2022/pdf/ra_11861_2022.pdf), [special leave](https://lawphil.net/statutes/repacts/ra2009/ra_9710_2009.html), [Safe Spaces](https://lawphil.net/statutes/repacts/ra2019/ra_11313_2019.html), [privacy](https://privacy.gov.ph/data-privacy-act/) and [occupational safety](https://lawphil.net/statutes/repacts/ra2018/ra_11058_2018.html). These reading suggestions do not add those texts to the approved offline library. Only following a web link requires a connection.

## Verification

Run `cargo test --locked -p complyph-checks --test initial_pack` and `python scripts/test-workplace-checks.py <path-to-ComplyPH.exe>` with a matching Windows reader. The installed check uses temporary fictional DOCX files, two sets of 30 terms, exact source fields and a PDF read-back. The independent kit includes 50 rule cards. The existing 30 blind documents still target only the initial 20 checks. Technical tests do not establish legal accuracy, completeness or real-world detection rates.
