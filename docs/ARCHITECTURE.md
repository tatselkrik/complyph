# Architecture

## Current implementation

ComplyPH 0.18.0 is a native Rust desktop application using egui/eframe. It combines the private PDF/DOCX text reader and workspace with 19 preserved references with explicit provenance across seven compliance domains. Twenty focused numeric comparisons across seven domains, saved reports, separate reviewer tracking and offline PDF exports are implemented. Local PDF/DOCX legal-source import is implemented. Reviewed source metadata/identity, comparison/adoption/restoration, rule revalidation and approved-page publication inventories are implemented. Online checks use Windows AppContainer or supported Linux Landlock/seccomp isolation. Bounded local PDF OCR and optional local folder intake are implemented.

| Component | Responsibility | Private-data dependency |
| --- | --- | --- |
| `complyph-desktop` | Native workspace, file selection, source filters, reader, and original export | Uses both stores |
| `complyph-core` | Private references, content snapshots, text cache, settings, and migrations | Owns private workspace |
| `complyph-extract` | In-memory PDF/DOCX parsing and structured text locations | Receives bytes only; no file/network I/O |
| `complyph-reports` | Pure local PDF rendering from a captured review/history, bundled fonts and atomic new-file export | Receives private snapshot; no HTTP/original-file access |
| `complyph-ocr` | Trusted runtime/model preparation, memory PDF rendering and OCR; no HTTP | Parses document bytes only after helper confinement |
| `complyph-reader` | Dedicated helper, bounded readiness/result protocol and offline OS policy | Receives private bytes only after protection proof |
| `complyph-checks` | Pure, source-pinned numeric rules with context gates; no I/O | Receives extraction/context values |
| `complyph-library` | Public catalog, domains, snapshots, provenance, integrity, and migration | No private-workspace dependency |
| `complyph-paths` | Shared current/legacy data-root discovery | File/directory existence and process-name checks; no document/database content reads |
| `complyph-updater` | Public-catalog coordinator, scheduler inputs and OS-confined HTTP worker | Public catalog only |

The desktop and private-processing crates have no HTTP client or telemetry. Separate confined helpers handle approved public-source updates and explicitly approved OpenAI requests. Offline checking requires neither helper. Initial bundled-source acquisition is a maintainer activity involving public publications only.

## Private document versions and comparisons

Private schema 6 adds explicit document groups, immutable file-version/readings, exact review-to-reading links and link-correction events. Every successful cache write retains its reading in the same transaction. Review persistence accepts the actual reading used, so another window refreshing the cache cannot change the association. A file hash identifies bytes; a separate fingerprint includes the complete extracted report and OCR metadata. Original files remain in place.

The native version window and diagnostic actions share the private core API. Linking is explicit and stale-safe; unlinking keeps all readings and review history. Two existing multi-file histories are never merged implicitly. Text comparison has a 20,000-line/500 ms computation budget and bounded location-aware display; full readings remain available. Both selected review/history streams are captured in one SQLite read transaction. Rule IDs match findings; differing scopes, periods, sources, rule packs, reading methods, missing exact-reading associations or additional extraction warnings prevent a direct correction classification. Missing clauses, omitted checks and human resolution labels never establish a correction.

Historical connected reviews can load their exact retained reading without opening an original file. Fresh numeric review uses the current original, requires new confirmations and binds a separate result. Comparison PDF/JSON exports are atomic new-file writes; PDF retains both selected histories and JSON also retains complete readings. Old review JSON and source hashes are not rewritten. Schema-5 migration retains valid current caches and labels legacy reviews whose exact reading was not recorded.

## Local storage and upgrades

Windows uses `%ProgramData%\ComplyPH`, normally `C:\ProgramData\ComplyPH`, with a protected current-owner/SYSTEM/Administrators ACL. The desktop, before opening a window/store, detects a single legacy LocalAppData or known Public workspace and copies databases through SQLite backup into a protected staging directory. It checks schema bounds, integrity and source stability before same-volume rename activation. It never copies live WAL files directly, merges populated destinations or deletes originals. Other running review-app processes block migration. A folder picker resolves ambiguity/custom locations. Explicit import closes active connections, refuses a populated target and retains an unused target as backup with rollback on failure. A migration marker records the old path. Linux retains prior local discovery. The updater refuses pending private migration and only handles its public catalog.

```text
private/workspace.sqlite3   Private document references, text caches, preferences, review runs and reviewer actions and folder intake, retained document readings, revision links and AI audit history; schema 7
library/catalog.sqlite3    Public sources, versions, domains, originals, reading text, maintenance events, rule assessments and publication inventories; schema 5
```

The installer detects a registered earlier installation and upgrades its existing installation directory. It replaces known legacy executable/shortcut branding and the uninstall registration. It does not remove original documents or application-data directories.

Document references use canonical paths. Duplicate registration refreshes metadata without adding another entry. Removing an entry cascades to its text cache and saved reports and preserves the original file. Private migration 1 → 2 adds the cache table; 2 → 3 adds review history without replacing existing document records or preferences. Migration 3 → 4 adds separate reviewer actions and preserves original report JSON. Newer database schemas and malformed saved preferences are rejected without destructive replacement.

## Public source catalog

[The starter manifest](../library/starter/manifest.json) defines stable source keys, seven domain IDs, original and resolved publication URLs, acquisition/verification dates, hashes, extraction methods, applicability notes, and known gaps. [The library notes](../library/README.md) define verification scope and inventory.

On catalog open, migrations preserve schema 1 entries and versions. A local transaction imports original bytes and derived reading text into source snapshots, relates sources to domains, and records the immutable bundle identity. Sources can belong to several domains. Repeated and concurrent opens must not duplicate the bundle.

Original bytes and reading text are SHA-256 checked against their metadata before import, after reopen, and before export. A damaged snapshot produces an integrity error. Export uses a new file and refuses to overwrite an existing path.

Verification establishes publication provenance, document identity, and content integrity. It does not establish complete amendments, current applicability, OCR accuracy, or a legal conclusion. A bundled verification timestamp is separate from a successful runtime-update check; the latter remains unset.

Signed/issued dates are recorded only where established. Unknown effective dates remain unknown. Conditional effectivity clauses and applicability notes are preserved. Source retrieval is not treated as legal effectivity.

## Interface

The interface and application logic are Rust; operating-system components and bundled SQLite also contain native code in other languages. The egui file browser, fonts, and icons are local.

The Legal library page filters sources by domain, searches titles/instruments/issuers, displays reading text in bounded sections, searches within a source, and exports an exact original. Reading sections are display chunks, not source page citations. Active source HTML is never rendered.

## Planned checking pipeline

1. Inspect the locally extracted PDF/DOCX text and original document-location references (implemented).
2. Select review domains and collect required local context and evidence, including the period under review.
3. Resolve applicable source and rule versions for that period.
4. Evaluate explicit, versioned rules and produce findings with passages, source provisions, missing facts, and review status.
5. Preserve evaluated domains, coverage, evidence, source versions, and rule versions in reports.

The source/domain layer and twenty initial rules across seven domains are implemented. Rules use seven pinned agency sources; the desktop validates raw/text hashes, current document hash, human-confirmed scope and extraction quality before saving a local review. See [rule scope/validation](VALIDATED_CHECKS.md). Broader domain coverage and additional legal-period profiles remain planned. Rules must be reviewed data and Rust logic. Money calculations need exact decimal arithmetic. Missing evidence must remain a missing-evidence state.

## Private document reading

The desktop inspects selected paths in memory. The interactive reader receives no workspace handle. It takes a bounded local snapshot, runs the confined parser or OCR worker, rechecks the original hash and returns the result to the current session. Late replies cannot replace a newer selection. A missing original never silently substitutes a cached reading.

Saving a reading or confirming a review rechecks the current file. One SQLite transaction registers a new entry if needed, stores the exact reading and version, refreshes the cache and binds any review. Saved history remains accessible after the file moves. Explicit revision import, configured folder intake and developer commands retain their own persistence policies. No schema migration is needed.

Untrusted document parsing runs in the dedicated reader helper. The desktop keeps the document path out of the command line. Bytes go to stdin and a bounded JSON result returns through stdout; stderr is discarded. The child receives no inherited credentials/proxy configuration. No shell, Python, office installation, downloaded model, HTTP client, or API is used. The public library and updater do not depend on `complyph-core` or `complyph-extract`.

The dedicated reader broker validates readiness before writing a document frame, cancels obsolete jobs and bounds input/results and elapsed lifetime. Linux closes nonstandard descriptors and installs a default-deny seccomp allowlist, adding empty Landlock protection when supported. Windows creates ephemeral capability-free LPAC with explicit inherited handles and identification-only pipe clients; a kill-on-close job is attached before resuming the process. Ordinary parsing retains a 20-second elapsed / 12-second CPU limit; OCR retains 120 / 90 seconds. Memory bounds remain 1 GiB on Linux and 512 MiB on Windows. Trusted OCR libraries/model are prepared before input; parsing, rendering and recognition occur after confinement. Unavailable protection fails closed. The source downloader and AI transport keep distinct networking policies. See [sandbox design](DOCUMENT_SANDBOX.md).

Input is limited to 32 MiB. PDFs use pdf-extract/lopdf, keep physical page numbers, reject password protection, and limit pages to 300. Empty text pages are identified; an entirely textless PDF is **Needs OCR**. Columns, font mappings, table layout, images, and reading order can be imperfect. No partial PDF parsing error is reported as fully read text.

DOCX uses ZIP and namespace-aware streaming XML, with no archive extraction to disk. It reads `word/document.xml`, header/footer parts, and foot/endnotes. Locations identify the original part, 1-based paragraph, and table/row/cell where available. Headers/notes are supplementary parts, not inferred page content. Text runs, Unicode, tabs, line breaks, and visible hyperlink labels are preserved. Deleted/moved-from text, text boxes, comments, images, and embedded content are omitted. Field instructions are ignored. Macros, external relationships, and document links are never executed/fetched; DTDs and non-predefined XML entities are rejected.

DOCX limits are 2,048 archive entries, 64 MiB declared expanded bytes, 16 MiB per selected XML part, 128 nesting levels, and 12,000 paragraphs. Both formats stop at 4 MiB of extracted text. Known failures have explicit statuses; a crash or exhausted worker is shown as a local reading failure with the original preserved.

Cache data lives only in `private/workspace.sqlite3`, under a foreign key that deletes it with the document entry. The GUI uses text-only selectable labels, location navigation, search, and bounded display chunks. Legal checks separately require supported scope, reading integrity and pinned source integrity. No compliance result can be inferred from a successful text read.

The developer-only `--read-file PATH --output NEW-JSON-FILE [--data-dir PATH]` route exercises the same worker/cache pipeline without opening a window. It refuses to overwrite an existing file. Installer smoke tests use it only with bundled synthetic data; its JSON output contains private text if a developer deliberately selects a private document.

## Manual source import

Manual source import uses the same bounded child parser as private reading, without registering a private document. Source metadata validation and transactional writes live in `complyph-library`, which has no private-store, parser or HTTP dependency. Public schema 3 adds explicit manual-pending/user-checked provenance. The selected public bytes and location-labelled reading text are saved with their hashes, domains, dates and verification notes; absolute local source paths are omitted. Manual URLs cannot replace bundled entries. New same-URL file hashes append immutable versions; duplicates retain their recorded metadata. User checks never become agency-download verification or activate a rule. See [legal sources](LEGAL_SOURCES.md).

## Connected review navigation

The Review workspace presents the local reader and findings in separate scrolling panes. Evidence actions resolve the exact structured location and whitespace-normalized text against the saved document hash. Matching ranges retain original UTF-8 byte offsets, select the appropriate display chunk and drive highlight/scroll positioning. A different document hash, missing location or unmatched passage disables navigation rather than guessing. Repeated matches are explicit.

Supporting provisions are read by source key, raw hash and reading-text hash from preserved catalog snapshots. Rule mappings select complete article boundaries and related implementing rules; quotation checks prevent opening the wrong provision. The offline viewer also exposes the full saved source. It does not follow an external agency link or replace a historical source with the latest version. Reports can reopen this connected view while retaining their recorded scope and evidence.

## Source update coordinator

Public schema 4 adds explicit URL approvals, per-source attempts/validators/leases, immutable downloaded bytes and review records. No watch is enabled during bundle import. Downloading or recording a legacy review note does not activate a candidate. Deliberate adoption changes the reference pointer; affected rules remain held until the required assessment. Checking thresholds remain trusted compiled Rust/data. SHA-256 is checked before exporting a downloaded copy or reusing a conditional-comparison body.

The desktop starts the packaged coordinator with the public-library directory only. It polls due watches every minute and checks at most 20 per batch. A lease prevents duplicate concurrent requests; expired interrupted leases can retry. Completed attempts use a 24-hour daily interval; manual checks can retry failures sooner. The desktop owns a kill-on-close job for the coordinator and all descendants.

For each URL, the coordinator starts a resource-limited AppContainer process through STARTUPINFOEX security capabilities and an explicit inherited-handle list. The network child confirms its AppContainer token before reading a request or constructing an HTTP client. It has InternetClient capability, no private-network/library capabilities, an executable directory with read/execute access only and no catalog path. Its framed pipe protocol carries a small public request, a bounded response header and at most 32 MiB of body bytes. HTTPS uses Rustls/WebPKI; credentials, proxies, cookies and request bodies are excluded. The resolver rejects private/reserved addresses and passes the checked addresses directly to the connector. Redirects are same-origin HTTPS and limited to three. The parent verifies URL origin, payload type, size and hash before committing a change.

Linux uses a separately confined Landlock ABI 3+/seccomp worker with protected DNS-only file access, cleared inherited descriptors/environment and parent-death/resource guards. Other unsupported platforms/kernels fail closed. Publication discovery inventories qualifying links from explicitly approved static HTML pages; it never follows those links or determines legal effect. Public schema 5 adds explicit active-version pointers, version-bound metadata/identity events, immutable candidate readings, reviewed adoption/restoration/dismissal, complete-provision dependencies, stale-safe rule assessments and durable legal-change holds. Updated profile activation remains separate from source adoption. Historical findings resolve their own immutable source hashes. See [maintenance](LIBRARY_MAINTENANCE.md). See [source updates](SOURCE_UPDATES.md).

## Reviewer tracking and report export

Private schema 4 stores `review_actions` separately from original `review_runs.value` JSON. Each action records a self-reported reviewer name, required note, time, optional rule ID and before/after status. The default human status is Unresolved, independent of the original automated outcome. Notes apply to one saved review; new reviews never inherit resolved statuses. Corrections and reopened issues append new entries. Deleting a document cascades through its reviews and tracking, preserving the original file.

A fingerprint hashes the stored original JSON bytes and saved row identifiers/timestamp, so deserialization defaults do not invalidate historical reports and reused row IDs cannot accept stale actions. An immediate transaction checks that fingerprint and the latest revision for the targeted document-note/finding stream before appending. A stale editor must load and review the latest state; another finding’s update does not block an independent action. SQLite triggers reject in-place action changes and updates to a tracked review. This history is not an authenticated signature or tamper-proof log against a machine owner who can alter the database.

PDF export captures the original review, document name and all actions in one read transaction. The renderer uses `lopdf` and embedded Lato TrueType fonts with explicit Unicode/GID mappings. A4 layout wraps text and paginates; limits are 200 pages and 8 MiB of input text. Unsupported glyphs fail explicitly, with complete JSON available as the alternative. An export worker receives only the captured DTO and destination path; it never opens the original or a legal catalog. A temporary file in the destination directory is completed and synced before new-file persistence; existing paths are refused. PDF strings are encoded as text, without actions, links, attachments, scripts or external resources. PDF reports identify the saved scope, evidence, legal quote, source/rule hashes and history cutoff; they do not establish current legal currency.

The diagnostic routes `--review-state`, `--review-action` and `--export-review-pdf` exercise the same store/renderer as the native controls. JSON metadata is bounded and rejects unknown fields; a new output is required before an action is written. Normal use needs no command prompt. See [reports](REPORTS.md).

## OCR and watched intake

Private schema 5 adds a single opt-in folder configuration and path/signature/hash intake ledger. Polling is nonrecursive and performed off the UI thread. Stable-file observations use monotonic time, a ten-second quiet period, completion markers, writer-excluding Windows opens and bounded/fair batches. Transactions recheck the configuration generation before registration; a paused/replaced/forgotten watch cannot commit queued work under an obsolete generation. Content duplicates are checked against live local files. Removal retains an unchanged-path tombstone; forgetting intake clears it. No review/OCR is started by intake.

OCR uses the existing pipe/supervisor model with 90 CPU/120 elapsed seconds, 20 PDF pages and 2,800 pixels per side. PDFium renders from memory without V8/XFA. Tesseract initializes from hash-checked English model bytes and consumes RGB pixels through fixed C APIs; no document filename/URL/configuration is passed to it. The Windows build excludes curl/archive features and uses a static CRT. The Rust application orchestrates native C/C++ libraries with their bundled licences. Recognition metadata and byte-aligned uncertainty ranges are validated before caching. Rule engine 4 requires explicit OCR confirmation, complete page text and supported provenance; the five earlier legal thresholds are unchanged. Historical review JSON is not rewritten. See [implementation and limits](OCR_AND_FOLDERS.md).

## Service incentive leave

Rule engine 4 adds `PH-LAB-095-01`, comparing only explicit annual paid SIL days with five, under reviewer-established employee coverage, qualifying service and exception facts plus a nonempty bounded basis. The three facts default independently to unknown; an established exclusion prevents a threshold conclusion. They are assertions rather than automated eligibility findings. A separate conservative sentence matcher retains semicolons and wrapped lines so attached conditions cannot become unconditional grants. Written day values zero through ten and exact hundredths are supported. Vacation pools, unpaid grants, other periods and conflicting/unsupported clauses remain unresolved.

The native form, saved review and PDF show the three facts and recorded basis. The offline viewer maps the unchanged pinned source to Article 95, Article 82 and the complete Book III Rule V. No source pin, public bundle or database schema changes. Missing SIL context in historical JSON remains unknown; loading never adds new findings or rewrites original report bytes. See [SIL source assessment](SERVICE_INCENTIVE_LEAVE.md).

## Initial cross-domain pack

Engine `complyph-rules-1` keeps the original six findings first and appends fourteen definitions compiled from `crates/checks/src/initial_rules.json`. Each definition binds its comparison, exact pattern/topic, support period, applicability instructions, quote and complete provision boundaries to a preserved agency source. The engine remains a pure function with no filesystem/network/AI access. New scope records default to unknown and require coverage, reviewed exceptions, a valid period date and a bounded factual basis. Unsupported periods remain unresolved; both Pag-IBIG employee bands cannot be confirmed together. OCR uses the same separate provenance/accuracy gate.

The desktop and diagnostic validate all seven source pins before a new review. New findings retain their own source key, hashes, URL and provision locator; the legal viewer reads that exact historical snapshot and verifies the quote inside its stored section boundaries. Original six findings retain the earlier mapping and primary-source fields for compatibility. Reports record per-finding sources, new period/basis data and a SHA-256 of the compiled definitions. Missing fields deserialize safely; loading an older review never adds findings or rewrites its original stored JSON/fingerprint. No database schema or reference bundle change is required.

## Reading-quality profile

`complyph-text-2` collects bounded PDF character geometry, groups supported paragraphs/two-column blocks, flags unestablished image/font/table/form content, and retains Word text-box/part/cell identities with deduplicated alternatives. `complyph-ocr-2` renders/rotates/grayscales/stretches contrast and conditionally corrects mild skew in memory, using bounded typed settings and the pinned offline model. OCR settings and per-page processing metadata survive in readings/reviews; legacy optional fields serialize absent to preserve existing reading hashes. The private/public database versions stay 6/5. New workflow exports capture quality context from the exact immutable reading in the same SQLite transaction as its saved findings/history. Current-versus-historical reader/settings differences are part of comparison method identity. The checking rule implementation/profile and legal bundle are unchanged. See [supported layouts](READING_QUALITY.md).

## Optional AI review (0.16.0)

`complyph-ai` is a local-only library for preview/redaction, approved request fingerprints, OAuth/OpenID validation, protected account storage, typed IPC and bounded SSE parsing. It has no HTTP dependency. `complyph-ai-network` is the separate confined OpenAI transport, with no private-store/catalog/parser dependency. It reuses the downloader sandbox implementation with a distinct Windows profile and protocol limits; the source-updater protocol and limits remain unchanged.

The desktop starts networking only for explicit AI connection/model/send/sign-out actions. Preview preparation is local. An approved immutable request is recorded against an exact retained reading before transmission. Private schema 7 adds append-only AI request/completion records; migration preserves earlier cache/report/action/reading bytes. Public schema 5 remains unchanged. Account-local DPAPI/owner-only connections live outside portable workspaces and use a rotation lock. See [AI review](AI_REVIEW.md) for endpoints, account binding, consent and retention limits.
