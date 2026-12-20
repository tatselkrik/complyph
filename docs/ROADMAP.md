# Roadmap

This roadmap covers the [0.18.0 candidate](releases/v0.18.0.md). Checked items describe the source tree. See [GitHub Releases](https://github.com/tatselkrik/complyph/releases/latest) for the published build.

## Available desktop features

- [x] Local PDF/DOCX extraction with source locations, content-hash caching and bounded worker processes.
- [x] Side-by-side document and findings panes, highlighted evidence navigation and saved review history.
- [x] Complete supporting provisions and related rules from the exact historical local source.
- [x] Twenty focused numeric checks across seven domains, with confirmed applicability/periods, evidence, exact per-finding sources and preserved rule-pack identity.
- [x] Nineteen preserved references across seven compliance domains, with provenance and coverage gaps.
- [x] Approved-URL source checks on Windows, daily while open; immutable downloaded-change history, change flags, local export and source-review notes.
- [x] Manual PDF/DOCX legal-source intake with official citation URLs, domains, dates, user verification notes and immutable version history.
- [x] Saved local reviews, connected reopening, document/finding notes, Unresolved/Acknowledged/Resolved follow-up history, offline PDF export and full-report JSON copying.
- [x] Local PDF OCR with bundled Windows runtime and a separate accuracy gate.
- [x] Optional local watched-folder intake with pause/resume, stability checks, duplicate detection and persisted local history.
- [x] Windows installation, workspace migration, protected `C:\ProgramData\ComplyPH` storage and preserving uninstall.
- [x] Initial desktop-quality pass: compact layouts, bounded dialogs, keyboard shortcuts/focus, labelled edits and actual-application recovery tests.

## Six work areas

### 1. Initial validated checks across seven domains — complete technically

- [x] Complete the finite [initial twenty-check checklist](INITIAL_CHECKS.md): seven labour comparisons, two OSHS, one privacy/NPC, one BIR, three SSS, three PhilHealth and three Pag-IBIG comparisons.
- [x] Add coverage, exception, review-period and factual-basis gates for the fourteen new checks, including the mutually exclusive Pag-IBIG employee bands.
- [x] Preserve exact source hashes and complete offline provisions per finding, rule-pack identity, historical reviews and independently expected boundary/document cases.

This completes the initial technical milestone, not full coverage of each domain. Qualified legal review remains under item 6. Further labour coverage, OSHS staffing/facility matrices, privacy/security requirements, full tax/contribution calculations, remittance deadlines and special regimes are future expansion. Profiles beyond the supported CY2026 boundary require separate assessment. See [scope and source assessment](INITIAL_CHECKS.md).

### 2. Better reports and review tracking — implemented

PDF reports, document/finding notes and status history have been available since 0.8.0. Existing source-review notes concern downloaded legal references; they remain separate from document/finding notes. See [reports and tracking](REPORTS.md).

- [x] Export readable PDF reports with findings, evidence, scope, citations and document/source/rule versions.
- [x] Add reviewer notes to document reviews and individual findings.
- [x] Track issue statuses such as **unresolved**, **acknowledged** and **resolved**, with a history of reviewer actions.
- [x] Keep human review statuses separate from the original automated finding and its preserved evidence.
- [x] Compare revised document versions and retain the review history for each version.
- [x] Retain extracted readings for overwritten/moved originals, explicitly link/unlink revisions and bind new reviews to exact reading fingerprints.
- [x] Compare findings with scope/source/method differences visible; keep human statuses separate and export comparison PDF/full JSON.

The complete reporting milestone is available in 0.13.0. Comparison covers retained extracted text; images/layouts and legal meaning are not inferred. Missing historical readings remain explicitly unavailable. Broader extraction coverage belongs to item 3 and legal/desktop quality review to item 6.

### 3. Local OCR, folder monitoring and initial reading quality — implemented

Local PDF OCR and optional nonrecursive folder intake are implemented. The finite [supported reading-quality profile](READING_QUALITY.md), with twelve synthetic fixtures, is available in 0.14.0. See [controls and limits](OCR_AND_FOLDERS.md). Folder intake adds document entries; reading, OCR, scope confirmation and review remain deliberate actions.

- [x] Read scanned PDF documents using local OCR, with page locations, low-confidence highlights, visible quality limits and separate text confirmation before checking.
- [x] Improve the defined initial layout/font/embedded-content coverage: spatial PDF paragraphs/two-column text, labelled Word text boxes and alternatives, Unicode mappings, OCR rotation/contrast/mild-skew/layout controls, and explicit manual gates for unresolved content.
- [x] Preserve exact reading warnings/settings across reruns, histories, comparisons and local report exports.
- [x] Add a folder picker for local watched-folder intake.
- [x] Wait for stable writes/completion markers, preserve originals and avoid duplicate/unchanged intake; numeric reviews are not automatic.
- [x] Keep watched-folder processing local; it must never trigger an AI upload automatically.

### 4. Optional AI review — initial implementation

The initial integration is available in 0.16.0 as a separate document action. Local previews, redaction, approval, streaming/result handling and history are tested with synthetic fixtures. Live eligible-account sign-in/inference remains unverified; availability is controlled by OpenAI. See [AI review controls and verification limits](AI_REVIEW.md).

- [x] Keep **offline review as the default**.
- [x] Add a separate **AI review** action for each document.
- [x] Prepare an editable local preview of exactly what will be sent, including approved document passages, instructions and supporting legal excerpts.
- [x] Offer local redaction of names and identifiers, with manual corrections before submission. Redaction assistance must not promise that every sensitive detail has been removed.
- [x] Require an explicit **Send to OpenAI** action for the approved preview; sign-in, document import and folder monitoring must not send document content.
- [x] Integrate the documented **Sign in with ChatGPT** plan-usage route, including eligible Plus accounts, subject to preview availability, account/workspace policy and shared usage limits. Protect credentials and show connection/usage-limit failures without silently switching to paid API billing.
- [x] Display AI results inside ComplyPH, clearly separated from validated rule findings, and check supporting citations against the saved legal references.
- [x] Retain a local audit record of the approved submission and AI response, model and source versions; apply appropriate data-handling and retention information before enabling the feature.

The interface must make the privacy choice clear:

- **Offline review — document stays on this device.**
- **AI review — approved text is shared with OpenAI.**

Sending excerpts and redacting identifiers reduce disclosure; approved text still leaves the PC. Reduced context can also limit the AI review. This integration makes its own requests and does not automatically post into an existing ChatGPT/Codex conversation or access conversation history or memories. See OpenAI's [plan-usage integration](https://developers.openai.com/siwc/token-sharing-open-source) and [eligibility and usage controls](https://learn.chatgpt.com/docs/sign-in-with-chatgpt).

### 5. Library maintenance — implemented

The complete maintenance workflow is available in 0.12.0. See [library maintenance](LIBRARY_MAINTENANCE.md) for the reviewed actions, supported discovery scope and privacy boundary.

- [x] Edit version-bound source metadata, record identity/verification decisions and preserve their reviewer/date/basis history.
- [x] Compare candidate and historical reference versions in-app; deliberately adopt or restore reviewed versions while preserving every earlier snapshot and historical report citation.
- [x] Inventory qualifying issuance links from approved official publication pages, distinguish initial inventory from later discoveries and route citations to local source intake or rule-impact review.
- [x] Track exact rule/source dependencies, hold affected checks, require unchanged-support/scope/evaluation gates for revalidation, retain legal-change holds across unrelated edits/upgrades and bind future findings to the adopted source.
- [x] Add Linux Landlock ABI 3+/seccomp isolation alongside Windows AppContainer; fail closed on unsupported kernels/platforms.

Discovery is a bounded official-page link inventory, not an exhaustive legal search or automatic effectivity determination. A changed requirement still needs a newly implemented and tested rule profile; source adoption does not rewrite thresholds. Qualified Philippine legal review remains under item 6. Private document data never becomes source-updater input.

### 6. Validation, desktop quality and security — partly implemented

- [x] Complete the finite [initial desktop-quality profile](DESKTOP_QUALITY.md): twelve size/scaling combinations, compact review, bounded dialogs, keyboard focus/shortcuts, safe removal defaults and labelled edits.
- [x] Add actual-application missing/malformed-file retry and history-preservation cases, plus late-reader-reply and palette-contrast regressions. Require the installed Windows executable to pass the headless UI profile before publication.

- [x] Add the initial 24-case local AI safeguard profile, Settings check/copy action, three fictional evaluation documents with expected behavior, and installed Windows acceptance. Expand headless AI layouts to synthetic long account/model labels and matched/unmatched results; no live account is used.
- [x] Add the initial [security pass](../SECURITY.md): patched URL dependency, stricter source-origin checks, rejection of linked private-directory roots, CI/publication dependency-advisory gates and installed Windows junction refusal.
- [x] Isolate new PDF/DOCX/OCR operations in a dedicated helper: readiness before private input, capability-free Windows LPAC, default-deny Linux syscall confinement, protected pipe identity and real text/OCR denial tests in CI/installed Windows. See [document sandboxing](DOCUMENT_SANDBOX.md).
- [x] Assess the pinned Windows native OCR/rendering components, update Tesseract, backport Leptonica/OpenJPEG fixes, and require a fresh source-bound native advisory report with visible match reviews for packaging/publication. See [native security](NATIVE_SECURITY.md) for coverage limits.
- [x] Replace direct Chrono/ttf-parser use, verify date/history and bundled-font metric compatibility, and gate direct dependency maintenance notices. Assess released GUI/accessibility upgrades; retain support and document the four remaining upstream transitive notices. See [dependency maintenance](DEPENDENCY_MAINTENANCE.md).
- [ ] Complete upstream PDF/accessibility dependency migrations when compatible supported releases are available.
- [x] Recheck [released dependency ranges](DEPENDENCY_MAINTENANCE.md) on 13 December. The current PDF and accessibility stacks still require the older dependencies.
- [x] **Local development, not yet released:** reassess published PDF/accessibility upgrades on 8 December, adopt the compatible AccessKit adapter update and pin serde_json 1.0.157 to clear two new advisories. Keep the four upstream maintenance notices visible; the PDF and zbus 6 migrations remain pending. See [dependency maintenance](DEPENDENCY_MAINTENANCE.md).
- [x] Complete the finite [adversarial-input regression profile](ADVERSARIAL_INPUTS.md): 22 named document cases, 24 mutations, OCR/input limits, seven Linux post-readiness fault cases, history preservation and installed Windows rejection/recovery. Reject duplicate DOCX parts and revalidate older Word caches on new reads.
- [x] **Local development, not yet released:** add the finite [Windows reader recovery profile](WINDOWS_READER_RECOVERY.md): 24 pre/post-readiness failure and cleanup scenarios, blocked-writer cancellation, real job termination, fresh-worker recovery and retained reviewer/reading history. Simulated readiness is not confinement proof.
- [ ] Expand coverage-guided fuzzing and desktop/OS crash recovery beyond the finite regression profiles.
- [x] Test [headless desktop restarts](DESKTOP_QUALITY.md) with a draft, a saved note and a saved note followed by a draft. Reopen the retained review after moving the original.
- [x] Exercise [interrupted and failed frame writes](READER_FUZZING.md) and [finding status recovery](DESKTOP_QUALITY.md) after abrupt desktop termination. Verify exact output bytes and saved reviewer history.
- [x] Extend [SQLite process-crash tests](PROCESS_CRASH_RECOVERY.md) to twelve writer terminations across pending, committed and mixed WAL states, including six with an older reader active through recovery. Verify preserved history, database integrity and new writes.
- [x] Exercise [fragmented frame reads](READER_FUZZING.md), recoverable interruptions, broken pipes and adjacent frames in the existing reader fuzz target and stable replay.
- [x] **Local development, not yet released:** add the bounded [reader protocol fuzzing profile](READER_FUZZING.md): byte-exact synthetic seeds, independent framing expectations, deny-one-control readiness checks, stable Windows/Linux replay and a short ASan Linux CI campaign with retained failures. Native parser fuzzing and desktop/OS crash recovery remain separate work.
- [x] **Local development, not yet released:** extend the fuzz profile to pure OCR/cache metadata validation, including multibyte text offsets, bounded processing, legacy/current provenance and retained healthy controls. This tests saved metadata eligibility, not recognition accuracy.
- [x] Complete the finite [file-access and Windows loading profile](FILE_ACCESS.md): ancestor validation, permissions under retained file/directory identities, linked database/sidecar refusal with unchanged target ACLs, identity-bound snapshots, retained Windows runtime copies and restricted late DLL search, with synthetic and installed acceptance.
- [x] **Local development, not yet released:** add the finite [concurrent file profile](CONCURRENT_FILES.md): synchronized snapshot changes, competing exclusive copies, Windows pinned-file operations and repeated WAL/reviewer contention with intact history. Reproduce and fix Windows deletion-pending validation while preserving permanent denial and link refusals.
- [x] Reject [timestamp-restored in-place edits](CONCURRENT_FILES.md) detected by comparing two reads of the open file, including edits through a hard link.
- [x] Exercise [edits during byte comparison and sidecar changes during database opening](CONCURRENT_FILES.md). Recheck change time and validate the workspace and catalog sidecars twice.
- [x] [Assess filesystem and startup import limits](FILE_ACCESS.md#development-assessment). Simulate a frozen change clock, recheck SQLite companions during initialization and migration, require local Windows database drives and review direct DLL imports during packaging.
- [ ] Further work includes changes behind the comparison cursor within one clock tick, replacement between SQLite checks, Unix mount classification and verifying actual Windows loader origins before application entry.
- [x] **Local development, not yet released:** add the finite [expanded synthetic accuracy profile](SYNTHETIC_ACCURACY.md): all twenty checks, supported wording/wrapping, unsupported paraphrases, explicit conditions, conflicting figures, missing evidence and incomplete readings, with thirteen real Word/PDF fixtures and regressions for demonstrated misses/false flags.
- [x] Extend [accuracy coverage](SYNTHETIC_ACCURACY.md) to mixed restatements, five more exception forms and truncated Word/PDF containers. Retain qualifying evidence for human review.
- [x] Check for missed issues and false flags across 152 mixed-term scenarios and two additional Word/PDF fixtures, including exceptions next to unrelated adverse terms.
- [ ] Broaden representative cases and independent evaluation beyond that profile and continue investigating missed issues and false flags.
- [x] Prepare the [independent review kit](INDEPENDENT_VALIDATION.md) with twenty rule cards, thirty blind synthetic cases and offline scoring for two trials per case.
- [ ] Obtain qualified Philippine legal review of checking rules and their supporting interpretations; technical tests and legal review remain distinct.
- [ ] Evaluate the optional AI review against independently reviewed cases and verify citation accuracy before making reliability claims.
- [x] Check the installed Windows desktop with synthetic Word and PDF drops, compact and wide navigation, accessible control names and keyboard focus. See the [device check and scope](VERIFICATION.md#windows-desktop-check).
- [ ] Check mixed-DPI monitor changes, high-contrast preferences and screen-reader output on representative Windows devices.
