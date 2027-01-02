# Roadmap

[0.23.0 changes](releases/v0.23.0.md) · [Latest Windows download](https://github.com/tatselkrik/complyph/releases/latest)

## Included in 0.23.0

- Add [30 numeric comparisons and 16 HR topics](WORKPLACE_CHECKS.md) for Philippine workplace documents. Preserve the 20 original checks and existing review history. Additional terms use the same scope, exception, date and evidence requirements.
- Keep eligibility decisions, local wage orders, payroll computations and case-specific legal interpretation with HR.

## Included in 0.22.0

- Review local files directly in ComplyPH. The app-specific launch option introduced in 0.20.0 has been removed. Existing reviews remain available.
- Keep explicit restrictions with the affected schedule, rate or period. Preserve separate leave flags on the same PDF page.
- Compare Word and PDF results on a fictional shift memo, payroll notice and onboarding guide.

## Included in 0.21.1

- Keep questions and explicit restrictions open for HR review across all 20 checks.
- Keep exceptions in the next paragraph attached to the figure despite trailing whitespace.
- Expand [synthetic coverage](SYNTHETIC_ACCURACY.md) and update the Linux accessibility dependency.

## Included in 0.21.0

- [x] Assess the 14 date-limited checks for [2027 reviews](INITIAL_CHECKS.md#2027-review-dates). Extend 11 through December 2027 and flag unsupported dates during HR review.

## Pending source verification

- [ ] Verify an applicable 2027 PhilHealth schedule before extending the three premium checks. Preserve the earlier schedule for historical reviews.

## Included in 0.20.0

- Update the Linux accessibility adapter while preserving Windows UI Automation.

## Included in 0.19.0

1. Mark AI review as a future preview, disable sign-in and sending, and clarify HR responsibility.
2. Open a document to see tentative flags, inspect passages and offline sources, and review relevant exceptions before explicitly saving. Advanced checks retain the full scope form. Automatic screening does not save a review.
3. Browse saved references by title, instrument, issuer or domain. Updates and Advanced have separate controls. Open the offline User guide from the sidebar or with F1.
4. Desktop review starts in memory. End the session, save a reading for comparison or explicitly save the review with its exact reading. Existing history and opt-in folder intake remain available.
5. Protect the Windows workspace and migration backup with encryption tied to the Windows account. Separate passwords and automatic locking remain deferred.
6. Show storage use and support selective cleanup, clearing history and optional retention. Automatic cleanup starts off.
7. [Windows upgrade checks](VERIFICATION.md#development-workflow-and-upgrade) cover linked readings, HR decisions, offline exports and encrypted recovery from 0.18.0.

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

This completes the initial technical milestone, not full coverage of each domain. HR checks each flag against the source and the facts. The rules have no independent legal certification. Further labour coverage, OSHS staffing/facility matrices, privacy/security requirements, full tax/contribution calculations, remittance deadlines and special regimes are future expansion. Dates outside each check’s supported period need separate assessment. See [scope and source assessment](INITIAL_CHECKS.md).

### 2. Better reports and review tracking — implemented

PDF reports, document/finding notes and status history have been available since 0.8.0. Existing source-review notes concern downloaded legal references; they remain separate from document/finding notes. See [reports and tracking](REPORTS.md).

- [x] Export readable PDF reports with findings, evidence, scope, citations and document/source/rule versions.
- [x] Add reviewer notes to document reviews and individual findings.
- [x] Track issue statuses such as **unresolved**, **acknowledged** and **resolved**, with a history of reviewer actions.
- [x] Keep human review statuses separate from the original automated finding and its preserved evidence.
- [x] Compare revised document versions and retain the review history for each version.
- [x] Retain extracted readings for overwritten/moved originals, explicitly link/unlink revisions and bind new reviews to exact reading fingerprints.
- [x] Compare findings with scope/source/method differences visible; keep human statuses separate and export comparison PDF/full JSON.

The complete reporting milestone is available in 0.13.0. Comparison covers retained extracted text; images/layouts and legal meaning are not inferred. Missing historical readings remain explicitly unavailable. Broader extraction coverage belongs to item 3 and desktop quality testing to item 6.

### 3. Local OCR, folder monitoring and initial reading quality — implemented

Local PDF OCR and optional nonrecursive folder intake are implemented. The finite [supported reading-quality profile](READING_QUALITY.md), with twelve synthetic fixtures, is available in 0.14.0. See [controls and limits](OCR_AND_FOLDERS.md). Folder intake adds document entries; reading, OCR, scope confirmation and review remain deliberate actions.

- [x] Read scanned PDF documents using local OCR, with page locations, low-confidence highlights, visible quality limits and separate text confirmation before checking.
- [x] Improve the defined initial layout/font/embedded-content coverage: spatial PDF paragraphs/two-column text, labelled Word text boxes and alternatives, Unicode mappings, OCR rotation/contrast/mild-skew/layout controls, and explicit manual gates for unresolved content.
- [x] Preserve exact reading warnings/settings across reruns, histories, comparisons and local report exports.
- [x] Add a folder picker for local watched-folder intake.
- [x] Wait for stable writes/completion markers, preserve originals and avoid duplicate/unchanged intake; numeric reviews are not automatic.
- [x] Keep watched-folder processing local; it must never trigger an AI upload automatically.

### 4. AI review — Future preview

The development desktop supports local text selection, redaction, safeguard checks and viewing existing AI history. Live sign-in, model refresh and submission are disabled, including for previously connected accounts. Existing users can sign out in Settings. Offline document checks remain available.

[Earlier releases](AI_REVIEW.md) included an experimental account and submission flow. Synthetic tests cover preview controls, citation matching and simulated results. They do not establish live availability or accuracy.

### 5. Library maintenance — implemented

The complete maintenance workflow is available in 0.12.0. See [library maintenance](LIBRARY_MAINTENANCE.md) for the reviewed actions, supported discovery scope and privacy boundary.

- [x] Edit version-bound source metadata, record identity/verification decisions and preserve their reviewer/date/basis history.
- [x] Compare candidate and historical reference versions in-app; deliberately adopt or restore reviewed versions while preserving every earlier snapshot and historical report citation.
- [x] Inventory qualifying issuance links from approved official publication pages, distinguish initial inventory from later discoveries and route citations to local source intake or rule-impact review.
- [x] Track exact rule/source dependencies, hold affected checks, require unchanged-support/scope/evaluation gates for revalidation, retain legal-change holds across unrelated edits/upgrades and bind future findings to the adopted source.
- [x] Add Linux Landlock ABI 3+/seccomp isolation alongside Windows AppContainer; fail closed on unsupported kernels/platforms.

Discovery is a bounded official-page link inventory, not an exhaustive legal search or automatic effectivity determination. A changed requirement still needs a newly implemented and tested rule profile; source adoption does not rewrite thresholds. Private document data never becomes source-updater input.

### 6. Validation, desktop quality and security — partly implemented

- [x] Complete the finite [initial desktop-quality profile](DESKTOP_QUALITY.md): twelve size/scaling combinations, compact review, bounded dialogs, keyboard focus/shortcuts, safe removal defaults and labelled edits.
- [x] Add actual-application missing/malformed-file retry and history-preservation cases, plus late-reader-reply and palette-contrast regressions. Require the installed Windows executable to pass the headless UI profile before publication.

- [x] Add the initial 24-case local AI safeguard profile, Settings check/copy action, three fictional evaluation documents with expected behavior, and installed Windows acceptance. Check preview-only controls with a synthetic account and matched/unmatched results; no live account is used.
- [x] Add the initial [security pass](../SECURITY.md): patched URL dependency, stricter source-origin checks, rejection of linked private-directory roots, CI/publication dependency-advisory gates and installed Windows junction refusal.
- [x] Isolate new PDF/DOCX/OCR operations in a dedicated helper: readiness before private input, capability-free Windows LPAC, default-deny Linux syscall confinement, protected pipe identity and real text/OCR denial tests in CI/installed Windows. See [document sandboxing](DOCUMENT_SANDBOX.md).
- [x] Assess the pinned Windows native OCR/rendering components, update Tesseract, backport Leptonica/OpenJPEG fixes, and require a fresh source-bound native advisory report with visible match reviews for packaging/publication. See [native security](NATIVE_SECURITY.md) for coverage limits.
- [x] Replace direct Chrono/ttf-parser use, verify date/history and bundled-font metric compatibility, and gate direct dependency maintenance notices. Assess released GUI/accessibility upgrades; retain support and document the four remaining upstream transitive notices. See [dependency maintenance](DEPENDENCY_MAINTENANCE.md).
- [ ] Complete upstream PDF/accessibility dependency migrations when compatible supported releases are available.
- [x] Recheck [released dependency ranges](DEPENDENCY_MAINTENANCE.md) on 13 December. The current PDF and accessibility stacks still require the older dependencies.
- [x] Reassess published PDF/accessibility upgrades on 8 December, adopt the compatible AccessKit adapter update and pin serde_json 1.0.157 to clear two new advisories. Keep the four upstream maintenance notices visible; the PDF and zbus 6 migrations remain pending. See [dependency maintenance](DEPENDENCY_MAINTENANCE.md).
- [x] Complete the finite [adversarial-input regression profile](ADVERSARIAL_INPUTS.md): 22 named document cases, 24 mutations, OCR/input limits, seven Linux post-readiness fault cases, history preservation and installed Windows rejection/recovery. Reject duplicate DOCX parts and revalidate older Word caches on new reads.
- [x] Add the finite [Windows reader recovery profile](WINDOWS_READER_RECOVERY.md): 24 pre/post-readiness failure and cleanup scenarios, blocked-writer cancellation, real job termination, fresh-worker recovery and retained reviewer/reading history. Simulated readiness is not confinement proof.
- [ ] Expand coverage-guided fuzzing and desktop/OS crash recovery beyond the finite regression profiles.
- [x] Test [headless desktop restarts](DESKTOP_QUALITY.md) with a draft, a saved note and a saved note followed by a draft. Reopen the retained review after moving the original.
- [x] Exercise [interrupted and failed frame writes](READER_FUZZING.md) and [finding status recovery](DESKTOP_QUALITY.md) after abrupt desktop termination. Verify exact output bytes and saved reviewer history.
- [x] Extend [SQLite process-crash tests](PROCESS_CRASH_RECOVERY.md) to twelve writer terminations across pending, committed and mixed WAL states, including six with an older reader active through recovery. Verify preserved history, database integrity and new writes.
- [x] Exercise [fragmented frame reads](READER_FUZZING.md), recoverable interruptions, broken pipes and adjacent frames in the existing reader fuzz target and stable replay.
- [x] Add the bounded [reader protocol fuzzing profile](READER_FUZZING.md): byte-exact synthetic seeds, independent framing expectations, deny-one-control readiness checks, stable Windows/Linux replay and a short ASan Linux CI campaign with retained failures. Native parser fuzzing and desktop/OS crash recovery remain separate work.
- [x] Extend the fuzz profile to pure OCR/cache metadata validation, including multibyte text offsets, bounded processing, legacy/current provenance and retained healthy controls. This tests saved metadata eligibility, not recognition accuracy.
- [x] Complete the finite [file-access and Windows loading profile](FILE_ACCESS.md): ancestor validation, permissions under retained file/directory identities, linked database/sidecar refusal with unchanged target ACLs, identity-bound snapshots, retained Windows runtime copies and restricted late DLL search, with synthetic and installed acceptance.
- [x] Add the finite [concurrent file profile](CONCURRENT_FILES.md): synchronized snapshot changes, competing exclusive copies, Windows pinned-file operations and repeated WAL/reviewer contention with intact history. Reproduce and fix Windows deletion-pending validation while preserving permanent denial and link refusals.
- [x] Reject [timestamp-restored in-place edits](CONCURRENT_FILES.md) detected by comparing two reads of the open file, including edits through a hard link.
- [x] Exercise [edits during byte comparison and sidecar changes during database opening](CONCURRENT_FILES.md). Recheck change time and validate the workspace and catalog sidecars twice.
- [x] [Assess filesystem and startup import limits](FILE_ACCESS.md#development-assessment). Simulate a frozen change clock, recheck SQLite companions during initialization and migration, require local Windows database drives and review direct DLL imports during packaging.
- [ ] Further work includes changes behind the comparison cursor within one clock tick, replacement between SQLite checks, Unix mount classification and verifying actual Windows loader origins before application entry.
- [x] Exercise all twenty checks in the [synthetic accuracy profile](SYNTHETIC_ACCURACY.md) with seventeen Word and PDF fixtures. Cover supported wording, wrapping, unsupported paraphrases, questions, explicit conditions, conflicting figures, missing evidence and incomplete readings.
- [x] Extend [accuracy coverage](SYNTHETIC_ACCURACY.md) to mixed restatements, five more exception forms and truncated Word/PDF containers. Retain qualifying evidence for human review.
- [x] Check for missed issues and false flags across 152 mixed-term scenarios and two additional Word/PDF fixtures, including exceptions next to unrelated adverse terms.
- [x] Compare a shift memo, payroll notice and onboarding guide in Word and PDF. Check automatic flags, saved-review outcomes and evidence locations for each term. See [workplace cases](SYNTHETIC_ACCURACY.md#workplace-documents).
- [ ] Broaden representative cases beyond the synthetic profile and seek independent evaluation. Continue investigating missed issues and false flags.
- [x] Prepare the [independent review kit](INDEPENDENT_VALIDATION.md) with twenty rule cards, thirty blind synthetic cases and offline scoring for two trials per case.
- **#8 · Removed from the active plan** — ~~Obtain qualified Philippine legal review of checking rules and their supporting interpretations.~~ HR validates document findings and records follow-up decisions. Independent legal review has not been performed.
- **#9 · Future preview** — Live AI evaluation is deferred. Do not claim reliability without independent evaluation and citation checks.
- [x] Check the installed Windows desktop with synthetic Word and PDF drops, compact and wide navigation, accessible control names and keyboard focus. See the [device check and scope](VERIFICATION.md#windows-desktop-check).
- [ ] Check mixed-DPI monitor changes, high-contrast preferences and screen-reader output on representative Windows devices.
