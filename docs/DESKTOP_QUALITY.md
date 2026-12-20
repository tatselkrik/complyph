# Desktop controls and quality

ComplyPH 0.15.0 adds an initial desktop-quality pass. It changes presentation and keyboard handling; the twenty numeric rules, nineteen-reference collection, private schema 6 and public schema 5 are unchanged. Windows storage remains `C:\ProgramData\ComplyPH`.

## Smaller displays

The desktop supports a minimum client size of 640 × 480 logical points. The native backend applies the monitor’s display scaling. A compact icon rail replaces the wide sidebar when space is limited; hovering an icon shows its section name. Long document names no longer push the version-history window outside the viewport.

Wide review windows retain independently scrolling document and findings panes. Smaller windows use **Document text / Findings** tabs with vertical scrolling. Selecting a finding’s passage opens Document text, selects its original location and brings the highlight into view. The exact offline supporting-provision window, document versions, library maintenance, source-intake form and file picker are bounded to the available viewport.

## Keyboard controls

| Key | Action |
| --- | --- |
| Tab / Shift+Tab | Move between available controls. |
| Enter / Space | Activate a focused button or document row. |
| F1 | Open the offline User guide for the current page. Select another topic without leaving the workspace. |
| Ctrl+1–5 | Open Review, Documents, Legal library, Reports or Settings. |
| Ctrl+O | Open the document picker. |
| Ctrl+F | Focus filename search, an open document’s text search, or legal-source search. Browse and Updates have separate filters. Inside a reference, search its text. In compact review, open the document tab first. |
| Escape | Cancel document removal or dismiss the file picker. Inner picker edits dismiss before the whole picker. |

Custom navigation, document rows and action buttons expose keyboard focus. Search and edited metadata/note fields have descriptive accessibility names or associated labels. The file picker confines keyboard navigation to its modal layer; page shortcuts do not navigate behind it. The removal confirmation initially focuses **Keep document**, so Enter preserves the entry and its history. Removal still requires deliberate activation of **Remove entry**.

## Reading failures

A missing original or malformed document cannot produce a new numeric review. **Read again** retries the current original locally after it is restored or repaired. Reading attempts never silently rerun the checking rules or alter historical findings, reviewer actions or exact retained readings. A late reply from a cancelled earlier read cannot replace a selected historical reading.

## Restart after abrupt desktop termination

Run the separate test-only profile with
`cargo test --locked -p complyph-desktop --bin complyph app::quality::crash -- --nocapture`.
It uses the desktop app's egui controls and an isolated synthetic workspace.
Each child navigates to Reports and opens a saved review. Three children edit
document notes and three edit the daily-hours finding. The latter select a
follow-up status and type the reason. The parent waits up to 90 seconds for
confirmation of the expected saved history, then terminates only that child.

| State at termination | Expected after restart |
| --- | --- |
| Draft with Save enabled | No new history entry |
| Saved note | One entry with the original reviewer and text |
| Saved note followed by another draft | Only the saved entry |
| Unsaved change to Acknowledged | Unresolved, with no new event |
| Saved change to Acknowledged | One event from Unresolved to Acknowledged with the saved reason |
| Saved Acknowledged followed by unsaved Resolved | Still Acknowledged, with only the first event |

The parent moves the original document before restarting the app. Reports
must reopen as the remembered page. In finding cases, the control must show
the saved status. The test saves a new note or a transition to Resolved, clicks
**Open connected review**, checks the exact retained reading and review
fingerprint, then reopens storage to check the event target, previous and new
statuses, unchanged automated review, history and original bytes.
Unsaved text is transient. These tests do not add automatic draft recovery.

This is a headless test build. The child entry point is absent from shipped
binaries. The test does not exercise a physical display, an OS crash or power
loss. The [SQLite writer tests](PROCESS_CRASH_RECOVERY.md) separately cover
termination during an open transaction.

## Acceptance profile

The developer-only `--desktop-quality-check --output NEW-JSON --data-dir UNUSED-FIXTURE-DIRECTORY` action requires a new result file and unused fixture directory. It creates fictional data and drives the actual shipped egui rendering/input/accessibility path without opening a native display. It does not use an existing workspace or approve network URLs. Ordinary users do not need this command.

The `initial-desktop-quality-v1` profile covers:

- Twelve combinations of physical client sizes **1280 × 960**, **1920 × 1080**, **2560 × 1440**, and native scales **100%, 125%, 150%, 200%**. Each exercises fourteen page/review/form/dialog scenarios, validates navigation and window bounds, and checks exercised text-input names.
- Five keyboard workflows: page shortcuts/focus, contextual search and typing, modal picker navigation/Escape, safe confirmation/Enter/Escape, and Tab/Enter/Space document navigation with reopening a retained version in its document tab.
- Three recovery workflows: missing-original retry, malformed Word content blocking review, and repaired reading preserving saved review JSON, fingerprints, reviewer events and historical text.
- Separate regressions for late reader replies and exact passage navigation, plus contrast checks on the application’s text/focus color pairs.

The actual installed Windows executable repeats the profile before publication. Release evidence records the tested source commit and individual results. This is headless UI acceptance with native-scale inputs, not an interactive test of a physical Windows monitor or a screen reader. The native Linux interface is also inspected manually using fictional files.

## Remaining verification

The [Windows device check](VERIFICATION.md#windows-desktop-check) covered one PC, including a two-file drop and keyboard focus. Mixed-DPI monitor changes, screen-reader speech, high-contrast preferences and account-specific behavior still require representative target-PC checks. The local Linux session exposes only an X11 window fallback, so a complete assistive-technology reading order is not established. Additional layout/reading failure cases, qualified Philippine legal review and evaluation of optional AI review remain roadmap #6 work. Synthetic technical tests do not certify legal completeness.

In 0.16.0 the same twelve display combinations additionally render the optional AI preview window with synthetic text and an isolated test connection store. Preparing/redacting locally creates no submission, and editing changes its approval fingerprint. The original fourteen layout scenarios, five keyboard and three reader-recovery workflows remain required. These checks do not authenticate or exercise live plan usage.

In 0.16.1 each combination also checks long synthetic account/model labels, two simulated result histories (matched and invented source quotes), and the Settings **Run local AI checks / Copy safeguard report** controls. Evidence records 12 connected-label cases, 24 history cases and 12 Settings cases separately from the original fourteen scenarios. No provider response, authentication or plan access is simulated as a successful live test. Private schema 7 and public schema 5 remain unchanged.
