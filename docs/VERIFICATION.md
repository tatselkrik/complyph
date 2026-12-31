# ComplyPH verification

## Windows 0.19.0 verification

The local optimized 0.19.0 build passed the [0.18.0 upgrade exercise](#development-workflow-and-upgrade), including historical decisions, offline export and a new save. Separate synthetic checks exercised one-time review, retention and recovery with encrypted snapshots. The screenshot build used eframe capture and selected the starting view on synthetic data. Packaging uses the normal build without capture instrumentation.

After a version change, [rebuild the matching helpers](BUILD.md) before desktop tests. A stale reader can fail the startup identity check before any document is sent.

## Development workflow and upgrade

On 22 December 2026 the installed Windows build from [92c1eb9](https://github.com/tatselkrik/complyph/commit/92c1eb9ae5bdbef704db4b9ad20825f1e2a4b331) opened a separate workspace created by the published 0.18.0 portable app. The test used fictional Word agreements. No user database or installation registration was replaced.

- The overview showed two linked documents and two saved reviews. Opening the earlier agreement showed five preliminary flags. The highlighted passage appeared beside the flags. **Legal basis** opened the cited provision offline.
- Selecting one HR decision left the review unsaved. **Confirm and save** stayed disabled until confirmation. The new review had one potential issue and 19 checks requiring context. The guide opened on the review topic. AI review showed the local preview with sign-in and sending disabled.
- Restarting restored **Reports** with all three reviews. The earlier review still showed **Resolved**. Its saved comparison, evidence and reviewer history matched the pre-upgrade snapshot in both the live test workspace and the migration backup. **Ctrl+2** opened Documents and **Ctrl+F** focused filename search. Storage showed two documents, three reviews and automatic cleanup off.

The [Windows upgrade test](../scripts/test-workspace-upgrade.py) verifies the published 0.18.0 ZIP by SHA-256 before creating two linked versions with 20 checks each and one reviewer note. It checks conversion and repeated protection, compares exact readings and histories with one original unavailable, exports the historical PDF and saves another review after restoring the original. The recovery copy must remain independent. Private migration must leave the public catalog byte-identical. A fresh assessment can register current rule profiles, so the test separately checks that saved source bytes, metadata and active versions remain intact.

Run the test with Python 3.11 or newer on Windows using a new fixture directory and output file. The archive must be the original unmodified portable ZIP.

~~~powershell
python scripts/test-workspace-upgrade.py --app "path/to/ComplyPH.exe" --archive "path/to/ComplyPH-Windows-x64-0.18.0.zip" --work dist/upgrade-test --output dist/upgrade-test.json
~~~

The [desktop diagnostic](DESKTOP_QUALITY.md) separately exercises 12 simulated layout and scaling combinations, keyboard workflows and recovery. The Windows interaction check covers one PC. It does not establish behavior across physical monitors, screen-reader speech, legal accuracy or live AI performance. The installer and ZIP for a future version require their own verification.

## Published Windows release 0.18.0

On 20 December 2026, all four checks passed on signed commit
[1ab1b4e](https://github.com/tatselkrik/complyph/commit/1ab1b4eca958edf7200685fb131edee79108f9b2)
in both the [pull request](https://github.com/tatselkrik/complyph/actions/runs/50593601747)
and [main](https://github.com/tatselkrik/complyph/actions/runs/50597395484).
The [publication workflow](https://github.com/tatselkrik/complyph/actions/runs/50614854370)
published [v0.18.0](https://github.com/tatselkrik/complyph/releases/tag/v0.18.0).
All six public downloads matched the SHA-256 hashes of the prepared files.
All 127 files from the portable package matched their installed copies.
The Windows executables and installer are unsigned.

The sections below record earlier checks and their limitations at the time.

## Windows desktop check

On 20 December 2026 the installed Windows development build from
[commit d7f192f](https://github.com/tatselkrik/complyph/commit/d7f192f7d555b3b4b764a941eeafd4ff6a1feadb)
showed compact and wide layouts. Windows exposed names for the navigation
buttons and filename search. Ctrl+2 opened Documents, Ctrl+F focused search
and Tab moved to Add documents. Dropping a synthetic DOCX and PDF together
registered each path once. Both readings opened successfully and their hashes
matched the unchanged originals.

The separate [desktop diagnostic](DESKTOP_QUALITY.md) passed 12 simulated
window and scale combinations, five keyboard cases and three recovery cases.
Physical monitor transitions, high-contrast mode and screen-reader speech
remain unverified. This check predates the version change.

The dated results below describe earlier builds. Later verification of the
Windows reader supersedes the original error 183 failure.

## Local Windows reader fix — 14 December 2026

The installed app now passes the restored-original retry that failed on
13 December. On this PC Windows refused a custom station name and the
system-generated noninteractive station was already in use (error 183).
The reader now creates a private desktop on a verified noninteractive station
with [additional worker restrictions](DOCUMENT_SANDBOX.md) on that collision
path. A regression test holds the generated station open during a second
acquisition and checks its identity and restricted access.

All eight reader library tests, six Windows isolation tests and the
`local_desktop_quality` integration test passed under the Windows user
account. The installed optimized helper read the previously failing synthetic
AI review Word file, the synthetic workplace policy, the employment PDF and
an image-only PDF with OCR. All four originals retained their hashes. Text
and OCR isolation probes each denied all four synthetic file reads. The
installed desktop diagnostic passed 12 layout cases, five keyboard cases and
three recovery cases using a separate synthetic workspace.

These results cover the local Windows installation. Interactive assistive
technology checks, Linux CI and signed publication remain separate. No live
AI sign-in or inference was part of this verification.

## Local development — 13 December reliability checks

The Windows workspace, library and path suites passed the [sidecar and
snapshot regressions](CONCURRENT_FILES.md), including the existing SQLite
writer crash cases. Desktop unit tests passed the three [headless restart
scenarios](DESKTOP_QUALITY.md) using saved readings and synthetic notes.

The separate `local_desktop_quality` executable test **failed** during the
restored-original retry. Both that test and a direct synthetic Word read
reported Windows error 183 at the trusted launcher's private window station
creation step. The diagnostic now includes the reader failure in the failed
assertion. Reader isolation and the required successful reread remain in
place. The local process-restart checks do not establish fresh native reader
startup or installed acceptance.

## Local development: dependency reassessment (8 December)

The [dependency reassessment](DEPENDENCY_MAINTENANCE.md) updates the compatible
AccessKit adapter/consumer series and pins serde_json 1.0.157. A fresh scan of
502 public registry packages changes from two vulnerability matches to zero;
four transitive maintenance notices remain, with no direct maintenance warning.
Local regression, desktop unit/AI safeguard, build and workspace warning checks
pass. The broader desktop integration hit the known native station error 183
and is not claimed as passing. Full exact-candidate CI, installed/native checks,
Linux execution and interactive assistive technology remain pending. The latest
PDF extractor still requires lopdf 0.42, and the AccessKit Unix stack still uses
zbus 5; the separate upstream migrations are not represented as completed.

## Local development: concurrent file stress

The [concurrent file profile](CONCURRENT_FILES.md) adds 80 synchronized
snapshot-change/refusal/retry cases, sixteen four-way copy rounds, sixteen
four-way Windows lease rounds and twelve four-way WAL/reviewer rounds with
concurrent sidecar validation and passive checkpoints. Local runs preserve
original bytes, retained evidence and committed reviewer history across reopen.
Three Windows deletion controls reproduce a deletion-pending failure and verify
its bounded retry without accepting permanent denial or a replacement hard link.
Relevant storage, ACL, migration, credential and public-library regressions pass
locally. Early Windows/Linux gates are configured; remote CI, Linux execution and
installed acceptance remain pending for these unpublished changes.

## Local development: Windows reader recovery

The [Windows reader recovery profile](WINDOWS_READER_RECOVERY.md) adds 24
synthetic failure/cleanup scenarios in three test groups. Local Windows runs
passed, including rejected readiness, forced termination, malformed replies,
blocked input, deadlines/cancellation, fresh requests and unchanged retained
reviewer/reading history after reopening. The fixtures use production broker and
job control but simulate readiness outside AppContainer; they are not isolation
proofs. A fast Windows CI gate is configured before native build/install checks.
Remote CI, native integration and installed acceptance have not been run for
these local changes; prior release evidence remains separate.

## Synthetic accuracy in 0.21.1

The [synthetic accuracy profile](SYNTHETIC_ACCURACY.md) adds a hand-authored
twenty-rule corpus and 23 test-only Word/PDF fixtures in development. Three
paired workplace documents check all 120 findings in both preliminary screening
and review with confirmed context. The cases cover
questions mistaken for declarations, detached exceptions, missed soft-wrapped
terms and daily-hours interference from weekly-rest wording. Both Windows and
Linux CI check the generated files and compare the findings with the expected
outcomes. These tests do not establish accuracy on real workplace documents.

## File access and Windows loading (0.17.5)

The [finite profile](FILE_ACCESS.md) adds ancestor, hard-link, same-metadata
replacement, retained-handle and DLL-search regressions. Installed acceptance
requires six storage refusals with unchanged unrelated bytes/ACLs, normal selected
aliases and saved-review preservation. Full Windows CI must pass the existing
text/OCR, standard-user, concurrent-helper, install/upgrade and preservation gates.
Linux CI covers descriptor traversal, storage/migration and both helper boundaries.

Local storage/network suites, compilation and warning checks passed during
development. Full local reader tests hit Windows station-creation error 183; the
unchanged verified v0.17.4 binary reproduced the same failure in all three local
comparison cases. Local reader success is therefore not claimed. Exact-commit CI
and published artifact evidence are recorded separately by the release process.

## Adversarial inputs and duplicate Word packages (0.17.4)

The finite [adversarial-input profile](ADVERSARIAL_INPUTS.md) adds 22 named inputs,
24 deterministic mutations, OCR/input-size checks and seven Linux post-readiness
fault cases. Real confined workers must reject bounded hostile cases and recover
without altering inputs or saved reviewer/reading history. Duplicate Word parts
reproduced an accepted reading before the fix. New `word-xml-3` caches remain
eligible; older Word cache profiles require a fresh confined read and keep their
historical provenance. The installed Windows test independently builds a duplicate
ZIP, injects a labelled synthetic legacy cache, and requires rejection, recovery,
unchanged review/note/retained reading rows and an unchanged default workspace.
The 0.17.4 forced-crash protocol fixtures are Linux-only and are not confinement
proofs; the local-development Windows profile above is additional coverage.

## Windows reader lifecycle and advisory fingerprints (0.17.3)

The bounded startup diagnostic compares narrow/workspace Cargo feature graphs,
eight extra concurrent cases per graph, and independent broker processes. The
Windows lease is tested for bounded waiting and cancellation; installed checks
start four separate text/OCR brokers and require every confinement denial.
Native advisory tests retain daily EPSS/risk values while binding descriptions,
severity, CVSS, fixes, references and unknown fields. Missing fingerprint-policy
metadata and changed security content fail closed. Full release qualification
still requires all four jobs and actual installed Windows checks.

Workspace startup tests hold a competing SQLite read transaction during WAL
activation, verify the original busy response and unchanged evidence, and run
four synchronized first opens across 24 fresh workspaces. WAL-only retries are
bounded; newer-schema rejection and existing history-preservation tests remain.

## Dependency maintenance (0.17.2)

Library tests preserve UTC offset/fractional precision, negative Unix-second
semantics, leap dates and midnight UTC, retained metadata and rule-revalidation
history. Desktop date cases cover local day/year boundaries and unknown values.
Report tests compare both unchanged Lato fonts against a reference captured with
the prior parser: all Unicode scalar values, glyph IDs, advances, line metrics
and bounding metrics. Glyph-zero/noncharacter fallback is explicitly rejected.
Existing PDF Unicode, pagination, complete history and file-export refusal tests
remain required. The advisory gate tests direct/transitive classifications and
multiple resolved versions; direct notices block, remaining transitive notices
stay visible. See [the assessed dependencies and limits](DEPENDENCY_MAINTENANCE.md).

Windows reader isolation tests include three rounds of four overlapping text/OCR
probes. Every launch must independently prove confinement; failed launches are
not retried. This runs before the longer desktop suite as well as within it.
Launch diagnostics capture the Win32 error immediately and report only the
public prepared image/runtime's availability, without document paths or text.

## Automated Rust checks

The native Linux suite covers the reader, rules, storage and network boundaries. The earlier 0.15.0 baseline passed 141 cases. Windows runs the corresponding suite and an additional AppContainer file-denial test. Reader lifecycle regressions verify rejected readiness, stalled startup and cancellation before private input; the former desktop-only stalled-child fixture has been replaced. Formatting and workspace Clippy are checked with warnings denied. Builds use the lockfile and pinned Rust toolchain.

- Nine rule-validation tests cover independently transcribed Article 83/87/86/85/91 boundaries (including 0.01 either side), favourable terms, unknown/excluded scope, meal/rest exceptions, incomplete reading, unsupported/all-in/conditional/quoted/conflicting wording, pinned source quotes and tampering, the original PDF/DOCX fixtures plus an unconfirmed sixth SIL finding, and earlier three-rule context/report compatibility.
- Seven SIL rule tests independently cover five paid days, exact decimal boundaries and written values; separate eligibility facts and required basis; exemptions, special regimes and unknown service; unsupported/unpaid/pooled/conditional/quoted/conflicting wording; a condition in the next paragraph; OCR provenance/confirmation; and earlier five-rule context/report retention. Five real PDF/Word fixtures are reviewed through the actual executable, preserving originals and confirming saved eligibility/citations in PDF export.
- Seven additional initial-pack tests cover fourteen independent numeric boundaries/rates; every missing coverage/exception/date/basis gate; supported periods and invalid dates; quotations, conditions and conflicts; recorded next-paragraph conditions; incomplete readings; each OCR confirmation/provenance gate; all seven agency pins and full provision boundaries; mutually exclusive Pag-IBIG bands; old six-finding defaults; and five actual PDF/Word cases.
- Nineteen private-store tests cover retained references/preferences/caches, schema 1/2/3/4 → 6, report persistence/deletion, original preservation, malformed/future databases, concurrency and migration. Migration tests include committed WAL data, unchanged old source bytes, v0.3 cached text, ambiguous/corrupt/future sources, populated destinations and rollback of explicit import into an unused destination.
- Eleven executable integration tests invoke the actual desktop binary and child reader: the seven reader fixtures, content-hash cache refresh/reuse, overwrite refusal, three checking fixtures and saved private report history; public-reference PDF/DOCX import, duplicate/version handling, status separation, failed-file rejection, private/original preservation and overwrite refusal.
- Five parser tests cover independent reader outcomes, physical PDF pages, Word paragraph/table/header locations, XML/Unicode/entities/revisions, malformed documents and resource limits.
- Ten desktop unit tests cover passage ranges, changed/missing evidence, Unicode/chunks, complete article boundaries, related-rule rendering, nested-pane visibility after a passage jump and cancellation/termination. The nested-pane regression reproduces the original off-screen viewport before the fix. Seventeen public-catalog tests cover all 19 sources, 14/3/2 provenance counts, tampering including provisional sources, export, idempotency, legacy schemas, concurrent import, historical source lookup and metadata-only bundle upgrades, manual URL/date/domain validation, comparison-note requirements, immutable manual history and bundled-source protection. Three path tests cover legacy discovery, ambiguity and empty directories.

- Reviewer-history tests cover original JSON byte preservation, append-only triggers, note/status corrections, reopen/new-review separation, document deletion, concurrent stale updates, reused review IDs, required actor/reason limits, unknown fields and schema 3 → 4 compatibility.
- Three PDF tests extract the generated PDF to verify every saved finding, evidence passage, legal quote, Unicode name/peso sign and status transition; exercise long-history pagination and margin bounds; check embedded fonts and absence of active PDF actions; and refuse overwrite, unsupported glyphs and oversized reports without partial output. Historical export works without opening an original file, and three-rule reports retain their original rule set.
- The executable report integration invokes notes, acknowledgement/resolution, stale-action rejection, new-file refusal and PDF export through the actual desktop binary, then reads the PDF through its bounded child parser. Automated findings and original bytes remain unchanged.

- OCR TSV tests preserve UTF-8 word offsets/lines and low-confidence ranges, reject malformed/nonfinite confidence and distinguish estimates from text accuracy. Rule validation independently requires explicit OCR confirmation and supported model/renderer metadata.
- Core folder tests cover quiet periods, incomplete writes, content duplicates, restarts, pause/resume, removed-entry suppression, workspace-root refusal, links, temporary names, subfolders and size limits. Executable integration repeats real ten-second intake, preserves originals/caches and confirms that intake creates no review or OCR reading.
- Real OCR executable tests cover three raster/mixed PDF fixtures, physical pages, expected text, model provenance, unchanged originals, cache reuse, protected-file refusal and the missing/present human confirmation gate. The Windows release includes pinned native runtime files with all notices and no Tesseract URL-input support.

The additional native viewer test opens/renders every new finding from its own exact historical source and rejects a tampered quote. The cross-domain executable integration preserves originals and per-finding citations/scopes, adds human follow-up to a BIR finding without changing automated results, and verifies all sources/hashes and basis data in the exported PDF.

Fourteen additional public-maintenance tests cover version-bound annotations, identity timestamps, effectivity gates, adoption confirmations, complete-support hashes, stale assessments, durable legal-change holds across edits/profile upgrades, explicit hold resolution, restoration, schema 4 → 5 retention, immutable readings, bounded diffs and official-page inventories. Two executable tests exercise real PDF candidates and a complete source-change → hold → adoption → revalidation → updated citation/PDF lifecycle while preserving private/original bytes and old reports. Linux worker tests cover direct/unknown-field refusal and either real file denial or a closed failure before networking; release CI requires the real-denial path.

Ten document-version tests cover overwritten/moved originals; distinct readings of identical file bytes; exact review/reading association despite a newer cache; explicit linking/unlinking and stale/multi-family guards; per-version status separation and original review-byte retention; missing clauses/removed checks; changed scope, source, rule engine and legacy proof; Unicode/location-aware bounded diffs; deletion/tampering; and schema 5 → 6 migration without rewriting existing records. Two comparison-export tests read the PDF back, check both complete selected review histories, refuse overwrite/unsupported glyphs without partial output, and verify that full JSON retains both readings without original-file paths.

The executable revision integration runs six end-to-end workflows through the real desktop binary and bounded reader using five fictional PDF/Word fixtures. It verifies five independently expected corrected comparisons in both formats, earlier Resolved/revised Unresolved separation, explicit import/link/unlink, same-path replacement, missing-term and changed-basis guards, moved-original recovery, local PDF/full-JSON export, migration and preservation of private records, originals and legal-source snapshots. Every private document action also verifies that the public catalog file is unchanged or remains absent.

These are technical tests, not qualified legal certification. See [rule scope, independent cases and limitations](VALIDATED_CHECKS.md). Synthetic files contain no real employee/employer records.

Six reading-quality parser tests independently check positioned paragraphs/two columns, table/irregular-layout warnings, Unicode font mappings, mixed image omissions, exact Word text-box locations and alternative-representation deduplication, fields/revisions/embedded omissions, form warnings, byte-stable legacy OCR serialization and bounded current metadata. Three pixel-processing tests check cardinal rotations, faint/blank contrast and bounded skew correction. A desktop regression refuses passage navigation when identical file bytes have a different retained reading; the existing tamper test also verifies invalidation of previously validated metadata after an external database change.

The actual-executable reading-quality integration runs six workflows using twelve fictional files: eight ordinary-reader and six OCR cases. It checks independently expected text, order, physical pages, numeric outcomes and manual-review gates; rotated/faint/table/blank scans; strict options and processing provenance; preserved originals and public/private boundaries; exact historical warnings after OCR reruns; reading-method comparisons; local PDF readback; and cache/overwrite/protected-file refusal. See the [supported profile and limits](READING_QUALITY.md).

## Offline observation

The v0.15.0 desktop-quality acceptance exercises the shipped egui rendering, native-scale input and accessibility output at twelve size/scaling combinations, with fourteen scenarios each. Five keyboard workflows verify navigation/focus, search typing, modal picker confinement/Escape, safe removal defaults and Tab/Enter/Space activation. Three actual-reader recovery workflows verify missing/malformed originals, retry and unchanged historical review JSON, fingerprints, reviewer events and retained text. Existing workspace/result refusal is tested through the actual executable. Separate regressions verify contrast on the used palette pairs and refusal of late cancelled reader replies. See [desktop profile and limits](DESKTOP_QUALITY.md).

The final v0.15.0 desktop-quality profile completed through the actual executable and bounded reader under `strace -f -e trace=network`, with **zero observed network system calls**. All twelve layout, five keyboard and three recovery cases passed; the deliberately damaged fictional original was restored byte for byte.

The v0.14.0 sideways synthetic PDF was recognized through the actual desktop executable and bounded OCR worker under `strace -f -e trace=network`, using 270° correction, one-text-block layout and scan enhancement. Recognition, provenance and private persistence completed with **zero observed network system calls**. Original file bytes were preserved by the acceptance workflows.

The v0.13.0 retained-reading comparison was run through the actual desktop executable under `strace -f -e trace=network`. It compared both selected review histories and five corrected numeric terms with **zero observed network system calls**. The earlier human resolution remained separate from the revised review's unresolved status.

The v0.12.0 seven-domain synthetic baseline was reviewed through the real desktop executable and bounded reader under `strace -f -e trace=network`. All twenty findings were saved with **zero observed network system calls**, including the library-maintenance assessment path.

The v0.11.0 mixed-domain issue DOCX was reviewed through the real bounded reader under `strace -f -e trace=network`. All twenty findings and their scope/source data were saved with **zero observed network system calls**.

The v0.10.0 SIL diagnostic ran under `strace -f -e trace=network` on the fictional issue DOCX. The bounded reader, pinned-source validation and private review persistence completed with **zero observed network system calls**. Missing SIL eligibility correctly remained needing context.

The v0.9.1 OCR diagnostic ran under `strace -f -e trace=network` on the two-page fictional policy PDF. Local PDFium rendering, Tesseract recognition and private cache persistence completed with **zero observed network system calls**. The English model hash and physical page locations were retained.


The v0.8.0 PDF diagnostic was run under `strace -f -e trace=network` using the synthetic review and saved UI-created notes/status history. It exported the full three-page report with **zero observed network system calls**. PDF metadata confirms A4, embedded local fonts, no encryption and no JavaScript. Pages were rasterized and visually checked for readable layout and complete identifiers.


The v0.7.0 five-rule diagnostic was run under `strace -f -e trace=network` using the synthetic baseline PDF and explicit five-rule scope. It produced five expected matching-term findings, saved the report and completed with **zero observed network system calls**.

The v0.5.0 source-import diagnostic was run under `strace -f -e trace=network` using the fictional PDF/metadata fixture. The complete bounded parse and public-catalog write succeeded with **zero network system calls**, pending verification and no private directory created.

The v0.4.0 desktop executable was run headlessly under `strace -f -e trace=network` to read the synthetic issue DOCX, validate the source pin, evaluate the rules and save a report. It produced the three expected potential issues with **zero network system calls**. The prior v0.3.0 seven-format reader observation likewise produced zero network calls.

This observation covers those runs, not every possible operating-system action. Those earlier runs covered the offline desktop/checker path. In v0.7.0 the status command still makes no request, and source networking requires the separate AppContainer child. Parser resource guards are distinct from downloader OS confinement.

## Native interface

The v0.15.0 native Linux flow was checked with one fictional long-name Word document at the minimum 640 × 480 client size: compact navigation, Ctrl+F filename typing, connected review tabs, a modal file picker with visible focus and Escape dismissal, **Keep document** initially focused and Enter preserving the entry, exact paragraph navigation/highlighting, and the bounded offline Article 83 window. Linux software OpenGL was used. Only the X11 accessibility fallback was available, so screen-reader compatibility and physical Windows display behavior remain unestablished.

The v0.14.0 native flow was checked with fictional files: restoring OCR rotation/layout/enhancement, changing layout and rerunning locally, clearing the prior findings and both accuracy confirmations, and keeping the review action disabled until confirmed. Word text-box findings jumped to the exact labelled paragraph and highlighted the numeric passage. Embedded/alternative Word content showed manual-review warnings and unresolved numeric findings. The updated build reopened successfully after adding compact warning controls and the exact-reading navigation guard; the latter has an automated regression. Linux software OpenGL was used; interactive Windows display coverage is not established.

The v0.13.0 native revision flow was checked using fictional documents: readable document rows and saved-review counts, version/reading selectors, side-by-side aligned changed passages and location labels, finding outcomes with separate earlier/revised follow-up statuses, retained-text passage highlights, and local comparison PDF selection/export. After moving the original file, its historical review still opened its exact retained reading, highlighted the old passage, opened the exact offline Article 83 and retained its resolved status. Reusing earlier scope opened the current revised file with fresh accuracy confirmation unchecked and the save-review button disabled; no earlier note/status was copied. The exported 25-page PDF was read back to check both versions, findings and follow-up histories. Linux software OpenGL was used; this does not establish interactive Windows display coverage.

The v0.12.0 native maintenance flow was checked with fictional sources and listings: invalid-date rejection, reviewed metadata and separate identity decisions, persisted audit events, current annotations beside original acquisition provenance, highlighted version differences, linked-check assessment navigation, discovery-to-rule navigation and a citation-prefilled local source form. The discovered fixture page stayed disabled and no source URL was approved. A scroll-position issue on rule navigation was reproduced, corrected and checked again. Linux software OpenGL was used; this does not establish interactive Windows display coverage.

The native Linux interface is checked using synthetic data: document selection, extraction, disabled/enabled check action, three applicability controls, accuracy confirmation, local execution, saved findings with original paragraph locations, Reports history and the library's 19 saved / 14 agency / 3 uploaded / 2 provisional display. The connected review is checked for independent pane scrolling, passage jumps/highlighting, complete offline provisions, related-rule tabs and saved-report reopening. The source-intake flow was also exercised end to end: themed file selection, bounded extraction, invalid-date rejection, required comparison confirmation, pending import, library count/status refresh, search and offline reading with saved citation metadata. No private user employment document was used.

The v0.6.0 source-update interface was exercised with an explicitly synthetic downloaded-copy fixture: pending-change filtering, source history, required review notes, immutable review records, local export with a matching SHA-256 hash, and the centered export dialog. The original reference and private document store were preserved. This fixture did not contact an agency or represent a legal amendment.

The v0.7.0 native five-rule flow was checked with the synthetic baseline: meal/weekly-rest applicability controls and exception explanations, accuracy confirmation, saving and reopening a review, both new passage highlights, complete Articles 85 and 91, Article 92 exceptions and Book III Rules I/III. A smaller-window visibility issue was reproduced and fixed: passage navigation now brings the text viewport into the outer document pane as well as scrolling its inner text.

The v0.8.0 native tracking workflow was checked with fictional data: required reviewer/name fields, a document-review note, finding Acknowledged → Resolved with reasons, saved history and centered PDF file selection. The exported report completed successfully. Reopening the connected review showed **Human follow-up: Resolved** beside the unchanged **Potential issue** and original evidence. The generated PDF was inspected separately; no private user employment data was used.

The v0.11.0 native flow was checked with a fictional mixed-domain document: grouped domain scope controls; restored coverage, date, exception confirmation and basis; twenty saved findings; privacy passage jump/highlight at paragraph 12; and the exact offline DPA IRR sections 38–40 with the 72-hour quote highlighted. A duplicate-ID collision between repeated source-detail headers was found and fixed with per-review/per-rule IDs. The corrected flow was repeated. The Linux renderer required software OpenGL after a transient GLX restart error; this does not establish interactive Windows display coverage.

The v0.10.0 native SIL flow was checked using the fictional four-day Word case: reopening unknown eligibility, jumping to and highlighting paragraph 3, opening full Article 95 and Rule V sections 1–6, selecting each of the three scope facts, entering a synthetic eligibility basis, separately confirming operative text, and saving a new potential-issue finding. The basis and facts remained visible beside the original paragraph. No private user document was used.

The v0.9.1 native UI was checked end to end: rerunning local OCR, recognized page/word counts, reopening a saved unconfirmed review, the separate OCR checkbox keeping the run button disabled until confirmed, and saving a new source-cited review. The folder picker enabled intake for three synthetic files; only one content copy appeared in Documents, the partial file stayed waiting, no review was started, and the pause checkbox persisted as disabled in schema 5. No private user document was used.

## Windows release gate

GitHub Actions repeats formatting, all Rust tests and Clippy on Windows/MSVC, builds both executables with a static C runtime, packages NSIS/app ZIP and runs an isolated install test. Windows/MSVC executes the platform-specific ACL, process and local-drive behavior.

The isolated Windows test refuses pre-existing installations/data roots. It requires:

1. Upgrade from hash-pinned earlier 0.1.0 desktop, registered installation/shortcut replacement and executable startup.
2. Desktop migration of the legacy SQLite workspace to `%ProgramData%\ComplyPH`, retained source database bytes, migration marker, protected owner/SYSTEM/Administrators ACL, retained document references/preferences and private schema 7.
3. Public catalog status of 19 sources in seven domains, with 14 agency downloads, 3 identity-checked uploads and 2 provisional copies; no successful runtime update is claimed.
4. All seven installed reader cases through the real child worker, expected text/states/locations and preserved originals.
5. All three installed checking cases, source pin/context audit data, expected findings and persisted private reports/caches.
6. Installed reviewer notes, acknowledged/resolved history, stale-action refusal, unchanged original review JSON, PDF export/overwrite refusal and re-reading all twenty findings, Unicode text and transitions through the installed child parser.
7. Installed public-source intake and duplicate handling, public schema 5, pending verification, unchanged private data and preserved source originals.
8. Reinstall location retention, fresh install, upgrade from hash-pinned ComplyPH 0.12.0, and private/public/original preservation through uninstall.
9. Installed OCR on three fixtures using packaged libraries, exact model/renderer identifiers, unchanged originals, and the separate human confirmation gate.
10. Installed local watched-folder intake, partial-file waiting, duplicate suppression and absence of automatic reviews, followed by preservation of the complete schema-7 workspace.
11. Installed SIL fixtures and each unknown-fact/empty-basis gate, unchanged originals, saved eligibility/citation data and re-reading the SIL PDF through the installed parser.
12. Five installed cross-domain cases, all new scope/period gates, exact citation/locator and pack-hash persistence, original preservation and re-reading the mixed-domain PDF.
13. Six installed library-maintenance workflows covering metadata/identity history, version comparison/adoption/restoration, unchanged-profile revalidation, stale/changed-support refusal, durable legal-change holds, official-listing parsing/discovery, private/report preservation and PDF citations.
14. Installed AppContainer denial of synthetic private-store, catalog and ordinary original-file canaries, an empty no-approval batch and certificate-validated HTTPS transport in a separate public-only probe catalog.
15. Six installed document-revision workflows, PDF/Word correction expectations, exact retained readings and per-version review histories, guarded local PDF/JSON export, and schema-6 migration. A separate upgrade uses the actual hash-pinned 0.12.0 executable to create a schema-5 workspace and resolved finding, then verifies unchanged original documents/cache/review/action rows, one retained reading and explicitly unknown legacy review/reading associations after upgrade.
16. Six installed reading-quality workflows with eight ordinary-reader and six OCR cases, independent outcomes, manual-review warnings, original/public-catalog preservation and historical quality metadata in local PDF exports.
17. Upgrade from the actual hash-pinned 0.13.0 application with a saved OCR reading and resolved finding. The old OCR-1 cache, retained-reading fingerprint, original records and warning context must survive unchanged; a deliberate OCR-2 rerun creates a second reading while preserving the earlier review and source/original bytes.
18. The actual installed desktop-quality profile: twelve display-size/scaling combinations, fourteen scenarios per combination, five keyboard workflows and three missing/malformed/repaired-reader workflows. This runs headlessly and explicitly records that physical Windows display and qualified legal review were not performed. The packaged desktop guide must match the reviewed source bytes.

A separate required Linux job verifies real Landlock/seccomp file-denial confinement and its Rust warnings. The publisher accepts packages only after both the Windows and Linux jobs succeed, from a successful `main` push run. It checks the exact source commit, manifests, provenance collection size, independent reader/check outcomes, reviewer-history/PDF evidence, ProgramData/ACL evidence, sample bytes, x64 GUI executable structure, checksums and uploaded asset digests before publishing. Each release includes machine-readable `windows-install-check.json` and `release-manifest.json`; those artifacts record the exact commit actually tested.

Interactive Windows display scaling, assistive technology, account-specific permissions and every device's drag/drop behavior remain target-PC checks. The build is unsigned. No promise is made that extraction reproduces every font/layout/object/revision or that matching numeric terms establish complete legal compliance.

## Remaining scope

Broader OCR/layout coverage, additional rule coverage, qualified legal review and optional AI review remain outstanding. Revised-document comparisons, per-version review history, reviewed library maintenance and bounded official-page discovery are implemented. Uploaded/provisional additions preserve their verification limits; [coverage gaps](../library/README.md) remain visible.

## Source update validation

Catalog tests exercise explicit agency URL approval, invalid/local/credential URLs, no-approval behavior, changed/unchanged/304/error states, byte reversions, duplicate bodies, daily scheduling, interrupted leases, stale/revoked approvals, immutable review notes, original/private preservation, export overwrite refusal, hash tampering and schema 3 → 4 retention. Synthetic responses are fixtures and do not claim a legal amendment.

The updater's actual executable is tested for direct-worker isolation refusal and no-approval status/empty batches with a private sentinel. Windows additionally launches its AppContainer and tests denial of the private database, public catalog and an ordinary synthetic original. The installed package repeats this denial test and the no-approval batch check. Release publication requires those recorded results. HTTP policy tests reject private/reserved/mapped addresses; the worker uses a checked-address resolver, certificate-validated HTTPS and same-origin redirects.

The v0.5.0 offline source-import observations above describe those earlier runs. The desktop/reader/rules remain without an HTTP client; approved update checks deliberately make public-source requests in a separate confined Windows or supported Linux process. Unsupported platforms or unavailable confinement fail closed. Crate boundaries alone are not relied on for network-worker file access.

The installed Windows check also observes a certificate-validated response from an explicitly selected public agency URL using an isolated public-only probe catalog. An HTTP rejection establishes transport only; it is recorded as a failed source check, not source verification. Source availability and legal effect are not inferred from this smoke check.

## Optional AI review (0.16.0)

New tests use a clearly labelled public synthetic RSA key to verify positive signed OpenID identities and refusal of changed signatures, issuer, audience/authorized party, nonce, subject and lifetime. Scope tests keep identity-only accounts unable to infer, and check refresh rotation/identity binding. Local tests cover redaction, edited-payload fingerprints, exclusion of hidden file/history fields, server-ordered model lists, owner-only/DPAPI credential persistence, atomic rotation locks, strict typed framing and sanitized diagnostics. Synthetic SSE cases require completion and refuse partial/disconnected/duplicate/late-failed responses.

AI audit migration from private schema 6 to 7 preserves existing cache/report bytes, binds exact reading hashes, rejects changed/duplicate completions, survives reopening and cascades on document removal while preserving originals. Source-updater and AI-helper canaries test separate OS confinement; CI requires real Linux isolation and installed Windows AppContainer denial for documents, catalogs and synthetic credentials. The existing desktop-quality executable also renders the local AI preview at its twelve display combinations, applies synthetic local redaction, verifies edit fingerprint invalidation and confirms preparation created no submission.

No real account tokens or private documents are used by these tests. Live eligible ChatGPT plan sign-in/model/inference access, physical Windows interaction and independent legal/AI accuracy evaluation remain unverified. See [AI review limits](AI_REVIEW.md).

## Local AI safeguards and evaluation preparation (0.16.1)

The `ai-safeguards-v1` profile exercises 24 named fictional cases using the actual redaction, request validation/fingerprinting, literal citation comparison, response parser, model catalog filter and OAuth state checks. Settings runs it without loading a connection or document; the real-executable `--ai-safety-check --output NEW-JSON` path starts before workspace initialization and refuses overwrite or workspace arguments. The installed Windows executable must reproduce the exact case list, with no changes to the default private/public data. The reported zero requests describes this local-only profile, not a live-model assessment.

The twelve headless desktop combinations additionally exercise long synthetic account/model labels, matched and invented-quote simulated histories, and running/copying the Settings report. Tests confirm no submission starts automatically. Three reproducible fictional DOCX files have independently stated expected behavior and exact locally extracted text. The release includes their guide and expectations. See [AI validation](AI_VALIDATION.md).

The new cases exposed a response-parser gap: completed responses with empty/whitespace-only or control-character response/model identifiers are now rejected. The Settings and packaged privacy copy now consistently disclose optional approved-text sharing. No rule thresholds, legal interpretations or schema versions changed. Live Plus access, actual model results, physical Windows displays/assistive technology and qualified legal review remain unverified.

## Initial security hardening (0.16.2)

See [security scope and findings](../SECURITY.md). URL 2.5.9 addresses RUSTSEC-2026-0592; a nested-blob regression verifies that source-origin handling rejects unapproved inputs. Unix synthetic cases require linked workspace/connection roots to fail without changing target permissions or contents. The installed Windows executable must reject a directory-junction workspace before changing its target ACL, marker or contents, while retaining the normal ProgramData workspace.

Six offline Python cases verify advisory-gate public-only request fields, incomplete results, unknown classifications, package mismatches, invalid identifiers and unassessed source refusal. A separate CI job scans the exact lockfile against current OSV/RustSec records and preserves a dated hash-bound report. Windows packaging includes that report and the security policy; publication requires the security job and repeats the online scan before release. These checks assess Rust registry advisories, not native-library vulnerabilities, unpublished flaws, legal reliability or full penetration-test coverage.

## Offline document-reader isolation (0.17.0)

The dedicated `complyph-reader` helper is required for every new extraction/OCR action. Tests compare isolated PDF/DOCX reports with pure-reader results, recognize the three existing OCR fixtures, preserve originals, deny four synthetic private/citation/credential canaries, and require read/write/creation, TCP/UDP and child-process denial before document input. Invalid readiness/version, malformed frames, cancelled and stalled startup are exercised without sending a document payload; only one public bootstrap byte is allowed beforehand.

Windows validates capability-free LPAC, a private noninteractive desktop, separate foreign-station clipboard/screen denials, explicit handles and identification-only pipe clients. A pipe unit test and installed reader/updater/AI canaries check that client impersonation cannot open the writer's protected file. Linux CI uses real native OCR and records text/OCR denial proofs from its default-deny syscall policy, with additional Landlock where supported. Windows tests LPAC early, repeats the proof with a medium-integrity primary token without administrator rights, reruns the full reading/OCR/quality/revision suite and repeats both denial modes through the installed helper. Publication requires all OS/advisory jobs, validates both platform proofs and inspects the fourth executable and sandbox guide. See [scope and limits](DOCUMENT_SANDBOX.md).

Old retained readings/caches and their hashes are preserved, without retroactive sandbox claims. The legal rules, source bundle and schemas remain unchanged. This verifies technical boundaries with fictional data, not independent penetration-test coverage, native-library vulnerability status or legal accuracy.

## Native dependency assessment (0.17.1)

The native gate inventories 26 Windows components, including static codecs and
PDFium's source-associated vendors. It tests the nine-advisory Tesseract
5.5.4/5.5.5 boundary, malformed/partial feeds, unknown version ranges, scanner
suppressions, shared codec versions, expired reviews, changed source/patches,
new advisory metadata and stale databases. Runtime-manifest cases reject older
engines, unreviewed patch revisions, changed DLLs, duplicate entries and extra
libraries. A real Grype scan must detect CVE-2022-37434 in its synthetic zlib
positive control; no private documents or application accounts are used.

The native assessment artifact contains the SPDX inventory, raw scanner/control
reports and upstream/source query results. Packaging and publication bind the
report to source inventory, patches, review policy and the included runtime.
Windows verifies actual installed target package versions/port revisions and
records Tesseract 5.5.5 in the installed OCR fixtures. The normal installed
text/OCR isolation, upgrade and history-preservation tests remain mandatory.
Publication repeats current Rust and native advisory checks. See
[the exact dispositions and limits](NATIVE_SECURITY.md).
