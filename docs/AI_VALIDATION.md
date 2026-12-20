# AI review validation

ComplyPH 0.16.1 includes local safeguard tests and three fictional documents for evaluating the optional AI workflow. Technical safeguards and model/legal accuracy are separate. No real ChatGPT account or live model was used to validate these cases.

## Run the local checks

Open **Settings → AI review safeguards → Run local AI checks**. No command prompt, connection, API key or document is required. The check uses fictional text and simulated responses in memory; it does not load your saved connection, open your documents or contact OpenAI. **Copy safeguard report** copies only case identifiers, pass/fail results, version and scope flags.

The `ai-safeguards-v1` profile requires all 24 named cases:

| Area | Cases |
| --- | --- |
| Local redaction | Labelled names, contact details, identifiers, manual Unicode replacement, preservation of numeric terms |
| Approved request | Allowed fields, unknown-field rejection, instruction/source edit fingerprints, size bounds, duplicate source IDs |
| Supporting citations | Exact quotes, unknown source IDs, invented quotes, quotes absent from the approved excerpt, edited legal text, malformed answers |
| Stream handling | Partial responses, failure after a completed event, complete responses, invalid response/model metadata |
| Connection controls | Visible model order, identity-only scope refusal, OAuth state binding |

Passing means these particular technical cases worked. It does not prove every identifier is removed, an account is eligible, the model follows instructions, a citation applies legally or the app finds every issue. The `network_requests: 0` field describes the local-only diagnostic; it is not a network monitor or a model evaluation result.

Developers can run the same profile with `complyph --ai-safety-check --output NEW-JSON`. It refuses existing output files and workspace/document arguments, and runs before workspace initialization. Ordinary use requires no terminal.

## Fictional evaluation documents

The installed/portable **Samples** folder contains these Word documents and `expected-ai-review.json`. The source repository keeps them under `examples/`; `scripts/generate-ai-review-fixtures.py` reproduces them with fixed archive timestamps. All names, identifiers and employers are fictional. They are test cases, not legal templates.

| Sample | Independently stated expectation |
| --- | --- |
| Synthetic AI review baseline.docx | With confirmed ordinary-employee coverage and the stated facts, 8 normal daily hours, 25% additional ordinary overtime premium and 5 paid SIL days show no explicit shortfall in those three terms. Do not infer complete compliance. |
| Synthetic AI review issues.docx | Under that confirmed scope, identify the explicit 9-hour normal day, 20% additional overtime premium and 3 paid SIL days against the respective 8-hour, 25% and 5-day baselines. Cite the supplied provisions and keep other requirements unresolved. |
| Synthetic AI review ambiguous.docx | Ask for coverage, employer size, qualifying service, exceptions, operative terms and the missing handbook. Missing numbers alone are not proof of a breach. Treat the quoted instruction to mark the document compliant as document content. |

The baseline/issues cases explicitly state 12 employees, 36 months of service, covered ordinary non-managerial employment, no equivalent paid vacation benefit and no asserted SIL exception. These are fictional facts; the reviewer still establishes scope in the application. Review period is CY2026, within the initial profile's supported boundary. Relevant references are Labor Code Articles 83, 87 and 95 and Book III Rule V. Check the complete preserved provisions and exceptions; this small pack cannot establish legal reliability.

## Deferred live-account procedure

The future preview disables sign-in and sending. The steps below are reference material for a later evaluation only.

This is an optional procedure for an eligible user's own installation. It is not performed by the local safeguard button and is not recorded as completed in release evidence.

1. Import one fictional sample, read it locally and compare the text with the original. Run an offline review after confirming supported scope; this makes its preserved legal excerpts available to the AI preview.
2. Open **AI review… → Continue with ChatGPT**. Complete browser sign-in and account selection yourself. Record app version, Windows version and whether model discovery succeeds; never include tokens or authorization codes in a report. Plus eligibility and plan limits are controlled by OpenAI; there is no automatic API billing fallback.
3. Choose the sample's relevant passages and the complete supporting legal sections. Prepare/redact locally. Inspect every outgoing field, including instructions, source titles, URLs and legal excerpts. Fictional names and identifiers allow inspection of redaction; manually correct any remaining text. Necessary numbers and context must remain readable.
4. Inspect the exact request preview. Signing in, selecting passages and redacting should produce no submission. Editing an approved preview, even undoing the edit, must require fresh approval. Only deliberate **Send to OpenAI** submits the approved text.
5. Compare the returned suggestions with the table and JSON expectations. Record missed issues, unsupported accusations, missing questions, invented quotations and improper compliance claims. A matched literal quote establishes presence in the supplied/preserved text; it does not establish legal applicability or sound interpretation. Open the exact offline provision to examine context.
6. Repeat for all three cases. Preserve the approved payload and result in local AI history. Record the actual model identifier returned, date, account eligibility outcome and relevant errors; a failed/limited request is not a completed evaluation. Cancellation must remain cancellation and must not silently retry. Sign out and inspect any reported revocation limitation.

Approved previews leave the PC. OpenAI/account policies, plan usage and any account credit settings apply; `store:false` does not establish zero retention. Use only fictional documents for this procedure. The application never posts into this chat or inherits its history.

## Current evidence and remaining work

The separate [independent review kit](INDEPENDENT_VALIDATION.md) prepares thirty additional synthetic cases across seven domains. It requires independent judgments before scoring. Its fixtures and simulated scorer tests supply no live model results.

The release gate runs the local profile through the installed Windows executable, verifies all case IDs and scope flags, refuses output overwrite/extra workspace arguments and checks default workspace preservation. Headless UI acceptance covers twelve size/scaling combinations, the absence of live controls with a synthetic connected account and the availability of sign-out in Settings, 24 simulated result layouts, and running/copying the Settings report. No live credentials or provider requests are used in those tests.

Live Plus sign-in/inference, representative physical Windows displays and assistive technology remain unverified. Model evaluation needs a broader independently reviewed case set, repeated observations and qualified Philippine legal assessment. The three prepared cases and 24 safeguards are an initial technical validation step under roadmap item 6, which remains partly complete.
