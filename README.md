<p align="center">
  <img src="docs/design/complyph-banner.svg" alt="ComplyPH — Philippine compliance document review" width="100%">
</p>

<p align="center">
  <a href="https://github.com/tatselkrik/complyph/releases/tag/v0.18.0"><img src="https://img.shields.io/badge/version-0.18.0-142B49?style=flat-square" alt="Version 0.18.0"></a>
  <img src="https://img.shields.io/badge/desktop-Windows%20x64-2474ab?style=flat-square" alt="Windows x64">
  <img src="https://img.shields.io/badge/built%20with-Rust-a75b40?style=flat-square" alt="Built with Rust">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-32624A?style=flat-square" alt="MIT license"></a>
  <a href="https://github.com/tatselkrik/complyph/actions/workflows/ci.yml"><img src="https://github.com/tatselkrik/complyph/actions/workflows/ci.yml/badge.svg" alt="Windows checks"></a>
</p>

<p align="center"><strong>Philippine compliance review, on your computer.</strong><br>
Inspect document text beside findings, follow evidence to its original location, and read the supporting legal provision offline.</p>

![Review overview with four fictional documents and a summary of the latest saved review](docs/screenshots/workspace-overview.png)

<p align="center"><sub>Development build after 0.18.0 · Fictional documents</sub></p>

**In development** — The navy and gold sidebar keeps the current section visible. Open a document to see [automatic flags beside the highlighted passage](docs/screenshots/workspace-flags.png). In a narrow window, switch between **Document text** and **Findings** without leaving the review. **Documents** and **Reports** group saved files and reviews by row, with dates and status labels.

[0.18.0 review](docs/screenshots/complyph-review.png) · [0.18.0 overview](docs/screenshots/complyph-overview.png) · [0.18.0 dark mode](docs/screenshots/complyph-review-dark.png) · [Offline provision viewer](docs/screenshots/complyph-provision.png)

## About

**ComplyPH** is a free, open-source Rust desktop application for reviewing Philippine workplace documents against a local reference library. It reads PDF and DOCX files locally and provides 20 focused checks across seven compliance domains with visible applicability, evidence and source citations. Offline use requires no AI model, account, API key or subscription. HR reviews the evidence and decides how to follow up.

The library spans Labor, DOLE OSHS, Privacy/NPC, BIR, SSS, PhilHealth and Pag-IBIG. The [initial twenty-check set](docs/INITIAL_CHECKS.md) covers seven labour terms, OSH seminar hours and PPE charges, breach-notification timing, an annual taxable-compensation band, and stated contribution rates/base limits. Each comparison requires the relevant confirmed facts and evidence. New profiles require an explicit review-period date and recorded applicability basis, with supported periods through CY2026. This is initial coverage; full-domain and payroll/remittance assessments remain future work.

## Features

- **Checks across seven domains:** a finite initial set with explicit coverage/exception/period/basis gates and exact offline legal provisions.
- **Service incentive leave:** confirm employee coverage, qualifying service and exceptions; record the basis, inspect the annual paid entitlement and open Article 95 / Book III Rule V offline.

- **Local AI safeguards:** run 24 fictional checks from Settings without a connection or document upload. Three sample documents and an [evaluation guide](docs/AI_VALIDATION.md) support later live testing; model/legal accuracy remains unverified.
- **AI review · Future preview (development)** — Try local redaction and inspect earlier AI history. Live sign-in and sending are disabled. [Preview guide](docs/AI_REVIEW.md).
- **Connected review:** independently scrolling document and findings panes; click a finding to jump to and highlight its PDF page or Word paragraph/table passage.
- **Offline legal provisions:** open the complete supporting article, related provisions or full preserved source from the exact version used by a saved review.
- **Local OCR:** bundled English recognition with rotation, layout and faint-scan enhancement controls; page references, low-confidence flags and separate accuracy confirmation.
- **Difficult document reading:** spatial PDF paragraphs/two-column text, labelled Word text boxes, Unicode font mapping and visible manual-review warnings for unsupported relationships or omitted content.
- **Watched folder:** opt into local PDF/DOCX intake with a quiet interval, completion/lock checks, duplicate detection and pause/resume controls.
- **OS-isolated parsing:** PDF, DOCX and OCR run in a dedicated helper. A verified confinement handshake precedes document transfer; filesystem, network and process-denial checks are required. [Sandbox design and limits](docs/DOCUMENT_SANDBOX.md).
- **Private document reader:** local extraction, text search, location navigation and content-hash-validated caching. Original files remain in place.
- **Document versions:** explicitly link revisions, retain complete extracted readings, compare text changes and reopen each version’s own reviews and follow-up history.
- **Finding comparison:** compare selected reviews with visible scope/source/method differences; corrected numeric results never inherit earlier resolved statuses. Export comparison PDF or full JSON locally.
- **Windows workspace protection (development)** — Saved work and private backups use SQLCipher. Windows unlocks them for your existing profile without another password. [Backup and recovery](#windows-backup-and-recovery).
- **One-time review (development)** — Open a document, inspect flags and end the session without adding it to Documents. Save a reading for comparison or save the full review when you need a record.
- **Legal library and offline guide (development)** — Start in **Browse** to search saved sources and check their dates. Use **Updates** for approved online checks and **Advanced** to import or maintain references. Open **User guide** from the sidebar or press **F1** for help with the current page.
- **Automatic flags (development)** — Opening a readable file brings possible issues and uncertain terms to the front. Inspect evidence first, then decide which checks apply. Save a report only when needed.
- **Saved reports:** retain the confirmed scope, matched passages, outcomes, rule versions and document/source hashes; reopen a report beside its document.
- **Reviewer notes and tracking:** add document-review and finding notes; track Unresolved, Acknowledged and Resolved follow-up with append-only local history. Original automated findings stay intact.
- **Offline PDF export:** save findings, evidence, exact legal quotes, scope, identifiers and complete reviewer history in a readable report with embedded fonts. No printer or browser is required.
- **Source update checks:** approve official URLs for daily checks while the app is open, or check now. Windows and supported Linux builds confine the network worker; unavailable protection keeps checks offline.
- **Reviewed library maintenance:** edit version-bound metadata and identity decisions, compare references side by side, adopt or restore a reviewed version, and retain every earlier snapshot.
- **Rule revalidation:** hold affected checks after source changes, preserve legal-change assessments and bind revalidated findings to exact adopted sources.
- **Official publication discovery:** inventory issuance links from approved agency pages, distinguish initial inventory from later links, and route references into manual intake or rule-impact assessment.
- **Add legal source:** import local PDF/DOCX references with an official URL, issuing agency, compliance domains, issue/effective dates and verification notes. Retain original bytes and earlier versions.
- **Traceable reference library:** 19 preserved references across seven domains, with source URLs, dates, integrity hashes, provenance labels and visible coverage gaps.
- **Safe workspace storage:** Windows data at `C:\ProgramData\ComplyPH`, automatic migration from detected earlier workspaces and a folder picker for custom locations.
- **Native interface:** navy blue and cream, with compact navigation, document/findings tabs on smaller displays, keyboard shortcuts and locally bundled fonts. No browser is required for ordinary use.

## Install

**[ComplyPH 0.18.0](docs/releases/v0.18.0.md)** brings a redesigned review workspace, clearer PDF reports, improved handling of exceptions and conflicting figures, and fixes for Windows reader startup and workspace imports. Existing workspaces keep their current formats.

Download the [latest published Windows release](https://github.com/tatselkrik/complyph/releases/latest).

| Package | Instructions |
| --- | --- |
| [Installer](https://github.com/tatselkrik/complyph/releases/download/v0.18.0/ComplyPH-Setup-0.18.0.exe) | Close ComplyPH, run the installer, then open the desktop or Start menu shortcut. |
| [Portable ZIP](https://github.com/tatselkrik/complyph/releases/download/v0.18.0/ComplyPH-Windows-x64-0.18.0.zip) | Extract the complete folder and open `ComplyPH.exe`. |
| [Checksums](https://github.com/tatselkrik/complyph/releases/download/v0.18.0/SHA256SUMS.txt) | Compare the package's SHA-256 hash with the published checksum. |

Normal use requires no command prompt or development tools. The current Windows binaries are unsigned and may trigger Microsoft SmartScreen. Updating or uninstalling preserves workspace data and original documents.

## Review a document

**Development workflow after 0.18.0.** The [published build](docs/releases/v0.18.0.md) still uses **Check document** and the scope form first.

1. Choose **Review → Choose document**, or drop a local PDF or DOCX into the app. Try **Synthetic labour issues.docx** from **Samples**. The desktop reads the current file in memory, including any local OCR. With several files, **Next file** discards unsaved work and opens the next selection.
2. Start with **Automatic flags**. Use **View passage** to compare the wording with the original and **Legal basis** to open the cited provision offline. Check conflicting figures, conditions, incomplete text and OCR manually.
3. Expand **HR review** on the relevant card. Confirm applicability, mark an exclusion or leave the question open. Some checks also require the period, factual basis or specific exceptions. **Advanced checks** opens all twenty checks.
4. Choose how to finish. **End session** discards unsaved work. **Save reading** keeps the path and extracted text for comparison without a report. To save the reading and your decisions together, choose **Save review…**, verify the original and any OCR, then **Confirm and save**. Only confirmed checks can produce numeric conclusions.
5. Expand **Document review notes** or a finding’s **Reviewer notes and status**. Enter a reviewer name, note/reason and optional follow-up status, then **Save reviewer update**. Earlier entries remain visible.
6. Select **Export PDF…** and choose a new local filename, or **Copy full report JSON**. Save pending notes first.
7. Use **Reports → Open connected review** to return to a saved assessment. Exact retained readings remain available after originals move or change; older reviews without one show that limitation.

A resolved follow-up status records a human decision and never changes the automated result or certifies compliance. Reviewer names are self-reported. Each saved review has separate tracking; a new review starts fresh. PDF exports contain private excerpts and notes, include all saved actions, and do not recheck current documents or laws. See [reports and tracking](docs/REPORTS.md).

A matching numeric term is not a complete compliance verdict. Unclear applicability, unsupported wording, conflicting values and incomplete extraction remain unresolved. See [supported checks and validation](docs/VALIDATED_CHECKS.md).

On smaller windows the connected review uses **Document text / Findings** tabs; selecting a passage opens the document tab. **Ctrl+1–5** switches sections, **Ctrl+O** chooses a document and **Ctrl+F** focuses the current document/library search. Use Tab / Shift+Tab and Enter / Space for keyboard navigation. See [desktop controls and verification limits](docs/DESKTOP_QUALITY.md).

## AI review · Future preview

**Development change after 0.18.0.** Select **AI preview** on a read document to try local text selection and redaction or view existing history. The preview cannot sign in, refresh models or submit a document, even with a previous connection. Under **Settings → AI review · Future preview**, existing users can sign out. This asks OpenAI to revoke the connection without sending a document.

The [0.18.0 downloads](docs/releases/v0.18.0.md) still have the earlier experimental connection controls. Live account access and AI accuracy have not been verified. See the [preview guide](docs/AI_REVIEW.md).

Use **Settings → AI review safeguards → Run local AI checks** for a local diagnostic. It tests preview, redaction, citation and response safeguards with fictional inputs; it does not sign in, invoke a model or read your documents. See [AI validation](docs/AI_VALIDATION.md) for the three packaged samples and their expected behavior.

## Compare revised documents

Open a saved entry or report, then choose **Version history / compare…**. **Add revised document…** saves the revision and links it for comparison. You can also link an existing entry. To keep changes at the same path, explicitly save the new reading or review.

Choose earlier and revised readings, select their saved reviews, and **Compare selected versions**. Inspect highlighted text changes, both outcomes and their separate follow-up statuses. **Use earlier scope for a fresh review…** copies scope as a starting point and requires new accuracy confirmations; it copies no notes or statuses. Export the captured comparison as PDF or full JSON.

Retained text remains available after originals move or change. Older reviews without a retained reading show that limitation; missing historical text is never reconstructed from a changed original. Comparison covers extracted text and selected assessments, including their method/source/scope differences. See [reports and document versions](docs/REPORTS.md).

## Scanned documents and folder intake

Expand **OCR options** in Review to choose page rotation, reading layout and scan enhancement, then select **Run local OCR** to recognize PDF pages entirely on your computer. Inspect page text and uncertainty highlights, compare every number with the original, and confirm OCR accuracy separately before running checks. The installer includes the runtime; no OCR account or setup command is needed.

Supported spatial PDF/Word layouts, manual-review gates and recorded reading methods are described in [document reading quality](docs/READING_QUALITY.md).

Use **Settings → Watched document folder** to select a local intake folder. Completed PDF/DOCX files appear in Documents after a stability interval; unchanged/duplicate files are skipped. Polling runs while the app is open and never starts OCR or reviews automatically. See [OCR, folder controls and limits](docs/OCR_AND_FOLDERS.md).

## Reference library

| Domain | Reference coverage |
| --- | --- |
| Labor | P.D. 442 reference compilation, DOLE 2022 edition, R.A. 11210 |
| DOLE OSHS | R.A. 11058, OSHS compilation through 2017, D.O. 252-25 |
| Privacy / NPC | R.A. 10173, implementing rules, NPC Circular 2023-06 |
| BIR / Tax | TRAIN, RR 29-2025, dated external citation to a January 2020 tax compilation |
| SSS | R.A. 11199, Circular 2024-006 |
| PhilHealth | R.A. 11223, advisories 2025-0002 and 2026-0050 |
| Pag-IBIG | R.A. 9679, provisional copies of Circulars 460 and 499 |

The collection contains **14 verified agency downloads, 3 identity-checked imported copies and 2 provisional third-party copies**. Preserved-byte and reading-text integrity is checked for all 19. Verification does not certify amendment completeness, present applicability or OCR accuracy. The dated PwC tax compilation is an external citation; its PDF is not redistributed.

### Add a legal source

These steps use the development layout. In the published 0.18.0 build, import and maintenance are on the library page and update controls are in the source reader.

1. Open **Legal library → Advanced → Add legal source** and choose a local PDF or DOCX reference.
2. Enter its title, instrument/number, issuing agency and official HTTPS URL. Choose one or more compliance domains.
3. Record issue/effective dates as `YYYY-MM-DD`, or leave them blank when unknown. Add effectivity, scope and verification notes as needed.
4. Keep **Awaiting verification**, or choose **Identity checked by me** after comparing the copy with the official publication and recording your comparison.
5. Select **Save legal source**, then find it under **Browse** and choose **Read source**. Importing saves the citation locally without a network request.

Manual imports are stored in `library/catalog.sqlite3`, alongside the starter collection and separately from private reviews. Identical files under the same URL keep their original metadata; changed files under that URL create new snapshots and preserve earlier versions. Bundled references cannot be replaced through manual intake. Scans need external OCR before import; the existing reader limits apply.

A user-recorded identity check is distinct from a verified agency download. Importing a reference does not add checking rules or resolve the application's curated coverage gaps automatically. See [source intake and verification](docs/LEGAL_SOURCES.md).

### Check source updates

In **Legal library → Updates**, find the source and expand **Source updates and downloaded history**. Inspect the proposed official URL and select **Approve daily checks**. Use **Check approved sources now** under **Updates** for an immediate batch. Approval is separate from source verification; no URLs are enabled by default.

New response bytes are preserved locally with their hashes and flagged for review. Use **Update review needed → Compare and review candidate** to inspect highlighted differences, read complete sections, compare the original and deliberately adopt or dismiss the candidate. **Advanced → Maintain library** also provides metadata/identity editing, preserved-version restoration, rule revalidation and the source audit history. Earlier downloads and report citations remain available; a download never silently activates a source or checking rule.

Use **Discover official issuances** to approve publication pages. Newly seen links are citations with unestablished publication/effectivity dates; they are not fetched automatically. **Add downloaded legal reference…** opens the existing local source intake, and **Assess rule impact…** links the citation to a reviewed rule assessment. See the [maintenance guide](docs/LIBRARY_MAINTENANCE.md) and [source update controls](docs/SOURCE_UPDATES.md).

Source documents and checking rules are maintained separately. See the [inventory](library/README.md), [source assessment](library/ADDITIONS.md) and [provenance manifest](library/starter/manifest.json).

## Privacy and limitations

In the development desktop, opening a PDF or DOCX normally leaves its name, path, text and findings out of the workspace database. Switching pages leaves the session open. End it, open another file or quit to discard unsaved work. Previously saved versions remain available. The published 0.18.0 desktop still registers files and retains readings automatically.

Saving keeps the local file reference, extracted text and reading metadata. A saved review also records decisions and findings. Separately enabled watched folders still register entries, even during one-time review. Keep one-time files outside watched folders. Revision imports and developer commands that save to a workspace remain persistent. One-time review does not erase originals, clipboard contents, exports or operating-system traces.

Development builds keep AI previews local. Redaction can miss identifiers. The independent source-updater helper receives public URLs only. Opening supporting provisions stays offline. There is no telemetry or hosted ComplyPH backend.

Windows uses `%ProgramData%\ComplyPH`, normally `C:\ProgramData\ComplyPH`. The directory is restricted to its owning account, SYSTEM and Administrators. This is a single-user workspace. The published 0.18.0 installer stores plain SQLite files. The development Windows desktop encrypts the private database on first use. Detected earlier workspaces are copied and checked, with the old data retained as backup. **Settings → Import an existing workspace** handles custom locations and refuses to overwrite a populated destination.

After upgrading from 0.18.0 to the development build, open **Reports** to revisit saved findings and notes or compare versions. Each review keeps its own follow-up status. See the [Windows upgrade check with fictional documents](docs/VERIFICATION.md#development-workflow-and-upgrade).

### Storage and privacy (development)

Open **Settings → Manage storage** to see the private database size, space available for reuse and estimated content size for each saved document. Select entries and choose **Remove selected** or use **Clear all history**. Review the names and counts before confirming. Removing history clears the selected readings, versions, reviews and notes. The database can reuse space without shrinking immediately.

**Automatic cleanup is off by default.** Choose 7, 30 or 90 days, then **Review schedule → Enable cleanup**. At startup ComplyPH checks the time since each document’s last saved activity. Saving a reading, review or follow-up note extends that period. Viewing a report does not. To stop, select **Keep until removed → Turn off cleanup**. Imported workspaces start with cleanup off.

Original files, exports, existing backups and the legal library stay in place. Watched folders keep their intake log so unchanged files stay removed. Cleanup cannot guarantee secure erasure.

### Windows backup and recovery

The development desktop verifies an encrypted backup under %ProgramData%\ComplyPH\backups before switching an existing private database to SQLCipher. The active file and each backup need their matching private/workspace.key. Windows DPAPI protects that key for your Windows profile. Older builds cannot open the converted database.

1. In **Settings**, choose **Create encrypted backup**. Keep the entire new folder together. Each backup is a snapshot, so it retains records even if you later remove them from Documents.
2. To restore, use the same Windows profile on this PC. In an empty workspace choose **Settings → Import an existing workspace** and select the folder containing private. ComplyPH checks the copy and keeps the public library in place for a private-only backup.
3. If the key is missing or the profile cannot unlock it, keep the original files intact. Recover the matching pair or use a complete backup. Losing the Windows profile can make all its copies unreadable. A backup on the same drive cannot recover a failed drive.

Original documents, exports, the public catalog and earlier copies elsewhere are outside this protection. Conversion does not securely erase old disk sectors. Another program running as you can still access unlocked data. Keep Windows and your account secure. Use only synthetic inputs for developer diagnostics, which can create plaintext fixtures.

Workspace import now accepts the current library format and checks SQLite companion files before and after opening each database. On Windows, keep the workspace, library and import source on a local drive. The development Windows package checks the updater’s system libraries separately and tests that the isolated updater cannot open the private database or its key. See the [file access guide](docs/FILE_ACCESS.md) for limitations.

New extraction/OCR uses a dedicated helper with OS confinement. Windows requires capability-free LPAC; Linux uses a mandatory default-deny seccomp policy with additional Landlock protection when available. Missing protection stops reading. Historical text remains available; new Word reads revalidate older cache profiles. See [document sandboxing](docs/DOCUMENT_SANDBOX.md).

Reader limits are 32 MiB input, 300 PDF pages, 4 MiB extracted text and a 20-second worker timeout. PDF OCR is available for up to 20 pages per run, with a 120-second elapsed limit and explicit human confirmation. Recognition estimates do not establish text accuracy. Images, text boxes, layout and revisions can affect coverage. The initial checks are technically tested, not qualified legal certification.

Source checks require Windows AppContainer or supported Linux Landlock/seccomp confinement and explicitly approved URLs. They run daily while the app is open and handle missed checks at the next launch; no background service runs with the app closed. Other unsupported platforms/kernels remain offline. Publication discovery is bounded to approved UTF-8 HTML pages and qualifying links; it does not establish that every relevant issuance was found. Broader rule coverage, screen-reader testing and mixed-DPI monitor checks remain future work. HR decisions concern individual findings. Independent legal review has not been performed. See the [Windows desktop check](docs/VERIFICATION.md#windows-desktop-check) for keyboard, resizing and file-drop results. See [PRIVACY.md](PRIVACY.md) and the [roadmap](docs/ROADMAP.md).

## Build from source

Use the toolchain pinned in `rust-toolchain.toml`. Install [Git](https://git-scm.com/downloads) and [Rust](https://rustup.rs). On Windows, install the Microsoft Visual Studio Build Tools with **Desktop development with C++** and a Windows SDK, and use the MSVC Rust toolchain. Add native Windows Perl (such as Strawberry Perl) to PATH for the OpenSSL build bundled with SQLCipher. Linux development requires a C compiler, `pkg-config`, X11/Wayland development libraries and OpenGL support. SQLite and application fonts are bundled. The Windows OCR package also includes native PDFium/Tesseract libraries and English recognition data; their licences accompany the runtime.

```sh
git clone https://github.com/tatselkrik/complyph.git
cd complyph
cargo build --workspace --locked
cargo run --locked
```

Prepare OCR dependencies for tests: on Windows run `scripts/prepare-ocr-windows.ps1`; on Linux install CMake, Ninja, `pkg-config` and the Leptonica development package, then run `bash scripts/prepare-ocr-linux.sh`. Both build the pinned Tesseract 5.5.5 source. Set `COMPLYPH_OCR_DIR` to the absolute `target/ocr-runtime` directory for debug builds/tests. Runtime resources are downloaded only during this explicit developer setup.

Run the project checks:

```sh
cargo fmt --all --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --release --locked
```

The Windows interface is `target/release/complyph.exe`. Keep `complyph-reader.exe`, `complyph-updater.exe`, `complyph-ai-network.exe` and the OCR folder alongside it; build the complete workspace. The full `ci.yml` workflow in a fork reproduces the installer and its installed Windows checks.

For local packaging, install the free NSIS 3 tools, Python 3.11+ and the MSVC x64 tools with DUMPBIN, and prepare OCR as above. Copy `native-audit.json` and `native-components.spdx.json` from the successful `complyph-security` artifact for the exact checkout into `target/security`. The native report must be less than 24 hours old. It can also be generated on Linux with the explicit public-metadata scanner setup below; the database needs several GB of disk space:

```sh
export GRYPE_DB_CACHE_DIR="$PWD/target/native-advisory-db"
bash scripts/prepare-native-audit.sh target/native-tools
python3 scripts/audit-native.py --grype target/native-tools/grype --output-directory target/security
```

Then generate the matching Rust dependency report and package on Windows:

```powershell
New-Item -ItemType Directory -Force target/security | Out-Null
python scripts/audit-dependencies.py --output target/security/dependency-audit.json
python scripts/verify_native_report.py --directory target/security
.\scripts\package-windows.ps1
```

Developers can use `--data-dir PATH` for isolated storage. The Windows CI workflow builds with MSVC, tests installation/upgrades and publishes verification evidence with release packages. See [verification](docs/VERIFICATION.md) and [architecture](docs/ARCHITECTURE.md).

| Component | Purpose |
| --- | --- |
| `crates/desktop` | Native interface, reader broker and connected review |
| `crates/reader` | Dedicated parser/OCR helper, readiness protocol and OS confinement |
| `crates/core` | Private workspace, text cache, reports and migrations |
| `crates/extract` | Memory-only PDF/DOCX parsing |
| `crates/reports` | Offline PDF layout, bundled-font embedding and new-file export |
| `crates/ocr` | Bounded local PDF rendering, recognition and confidence metadata |
| `crates/checks` | Deterministic rules and applicability gates |
| `crates/library` | Public source snapshots, provenance and integrity |
| `crates/paths` | Workspace discovery and permissions |
| `crates/updater` | Public-catalog coordinator and isolated source downloader |

## License

Application source is [MIT licensed](LICENSE). Fonts use SIL OFL; dependencies and legal publications retain their respective terms. Bundled notices are included with the Windows packages. Agency names do not imply government endorsement.

## Security

See [security controls, advisory findings and reporting](SECURITY.md). CI and publication separately assess Rust dependencies and the [native OCR/rendering stack](docs/NATIVE_SECURITY.md). Packages include dated reports, a native SPDX inventory and visible match-review reasons. Maintenance warnings, narrower native coverage and further parser hardening remain documented. Offline review runs neither scanner and sends no documents to them.

The [dependency maintenance pass](docs/DEPENDENCY_MAINTENANCE.md) replaces direct date/font dependencies and blocks new direct maintenance notices. Four transitive notices remain visible pending compatible upstream PDF/accessibility migrations; accessibility support is retained.

Windows document readers coordinate profile creation and cleanup across application processes, with cancellable, bounded waiting before document transfer. The [CI/startup investigation](docs/CI_FAILURE_INVESTIGATION.md) records the reproduced failures and regression checks. Native review fingerprints retain live risk telemetry without treating daily EPSS dates as changed vulnerability content.

Word files with duplicate ZIP part names are rejected before extraction. A [bounded adversarial-input profile](docs/ADVERSARIAL_INPUTS.md) exercises corrupt documents, compressed-data limits, hostile XML, worker failures and recovery while preserving originals and saved reviews.

The development-only [reader protocol fuzzing profile](docs/READER_FUZZING.md) adds byte-exact synthetic seeds, stable Windows/Linux replay and bounded coverage-guided Linux checks of framing, readiness and saved OCR/cache metadata. It does not launch workers or fuzz native document parsers; real confinement and recovery checks remain separate.
