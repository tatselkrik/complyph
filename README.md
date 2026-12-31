<p align="center">
  <img src="docs/design/complyph-banner.svg" alt="ComplyPH — Philippine compliance document review" width="100%">
</p>

**ComplyPH** helps HR teams review Philippine workplace documents on a Windows PC. Open a PDF or Word document, compare flagged wording with the relevant provision, and decide what needs follow-up. Reading and checking work offline without an account or subscription.

**[Download the latest Windows release](https://github.com/tatselkrik/complyph/releases/latest)** · [0.21.1 changes](docs/releases/v0.21.1.md) · [Privacy](PRIVACY.md) · [Security](SECURITY.md)

**ComplyPH 0.21.1** keeps questions and more exceptions open for HR review. For example, “Normal working hours shall be 9 hours per day?” asks about a figure. ComplyPH keeps the question mark with the evidence and asks you to inspect the wording before drawing a conclusion.

The screenshots use fictional documents. Read [Windows backup and recovery](#windows-backup-and-recovery) before opening an existing workspace.

![Automatic flags beside a highlighted working-hours clause in a fictional agreement](docs/screenshots/workspace-flags.png)

## Review a document

1. Choose **Review → Choose document** or drop a local PDF or DOCX into the window. The first review runs in memory. Try a sample on the overview to explore without using a personnel file.
2. Select **View passage** on a flag. In the example above, the agreement says nine hours. Check the surrounding wording and open **Legal basis** to read the cited provision offline.
3. Expand **HR review** to confirm who is covered, record an exception, or leave a question open. **Advanced checks** shows all 20 checks. Verify conflicting figures, missing text and OCR against the original before saving.
4. Decide what to keep. Switching pages leaves the current session open.

| Choose | What happens |
| --- | --- |
| **End session** | Discards unsaved work. Existing history stays available. |
| **Save reading** | Keeps the file path, extracted text and reading details for later comparison. |
| **Save review… → Confirm and save** | Keeps the reading, your decisions and the findings together in a report. |

On a smaller screen, switch between **Document text** and **Findings**. Use **Ctrl+O** to open a file, **Ctrl+F** to search and **F1** for the offline user guide.

### When the wording changes the answer

In this FAQ, the working hours appear in a question. The sentence after the meal break limits the policy to a pilot group. Both findings show **Needs review**. Check who the policy covers and whether it actually sets these terms. See [more examples and limitations](docs/SYNTHETIC_ACCURACY.md).

![Saved FAQ with working hours and a meal break marked for HR review](docs/screenshots/workspace-questions.png)

## Review a TugmaPH offer

1. In [TugmaPH 0.3.0 preview](https://github.com/tatselkrik/tugmaph/releases/tag/v0.3.0) or a compatible build, open **Interviews → Offers** and choose **Save DOCX for ComplyPH**. Use a private folder outside watched folders. The Word file is unencrypted. It contains the offer wording and excludes private decision notes.
2. Choose **Open in ComplyPH** and select your trusted `ComplyPH.exe`. If the button is unavailable, use **Choose document** in ComplyPH to open the DOCX.
3. Read the highlighted wording alongside the automatic flags. Choose **Save review** to keep your assessment or **End session** to discard it.

Ending the session leaves the exported DOCX on disk. Save the offer separately in TugmaPH if you want to keep it there. The apps do not sync findings or hiring decisions.

## Return to saved work

![Review overview with four fictional documents, saved reviews and the latest findings](docs/screenshots/workspace-overview.png)

- **Documents** lets you add a linked revision and compare what changed. Saved readings remain available when the original file moves.
- **Reports** reopens the evidence used for a saved review. Add a note, track a follow-up or export a PDF. A resolved status records an HR decision. It leaves the automated result intact. [Reports and tracking](docs/REPORTS.md)
- **Legal library → Browse** searches by title, instrument or issuer. Filter by domain and open **Read source**. **Updates** checks only approved sources online. **Advanced** includes local source import and [library maintenance](docs/LIBRARY_MAINTENANCE.md).

[Saved review in dark mode](docs/screenshots/workspace-review-dark.png) · [Browse the legal library](docs/screenshots/workspace-library.png) · [Compact view](docs/screenshots/workspace-compact.png)

## What the checks cover

The [20 focused checks](docs/INITIAL_CHECKS.md) use a [library of 19 references](library/README.md) across labor, occupational safety, data privacy, tax, SSS, PhilHealth and Pag-IBIG. Examples include working hours, leave and stated contribution rates. Coverage depends on the period, facts and exceptions. The library has gaps and can miss later amendments.

### Reviewing a 2027 document

1. Open **HR review** or **Advanced checks**. For each dated check, enter a date in the period the term applies to. Check the applicable amendments and exceptions and record your basis.
2. The [11 extended checks](docs/INITIAL_CHECKS.md#2027-review-dates) cover probation, worker safety, breach notification, taxable compensation, SSS and Pag-IBIG through December 2027.
3. For PhilHealth, verify the premium rate, income floor and ceiling against the applicable issuance. The three comparisons stop at December 2026. A matching passage for a covered 2027 date shows **Needs review**. Save the review to record your assessment in the notes.

![A saved 2027 review asking HR to verify three PhilHealth figures in a fictional contribution policy](docs/screenshots/workspace-2027.png)

**HR makes the final assessment.** A document with no flags may still contain issues. The checks have no independent legal validation and cannot certify compliance.

**[AI review is a future preview](docs/AI_REVIEW.md).** You can try local redaction and view previous results. Live sign-in, model refresh and sending are disabled. Redaction can miss identifiers.

## Storage and privacy

One-time review leaves unsaved readings out of **Documents**. Separately enabled watched folders register files automatically, so keep one-time files outside them. Adding a linked revision saves it.

Under **Settings → Manage storage**, inspect saved documents and remove selected history. Automatic cleanup starts off. If enabled, the 7, 30 or 90 day period runs from the last saved activity. Viewing a report does not reset it. Cleanup leaves original files, exports, backups and the library in place. It cannot guarantee secure erasure.

### Windows backup and recovery

**Before upgrading**, close ComplyPH and keep a protected copy of your entire workspace. Since 0.19.0, ComplyPH encrypts the private Windows database with SQLCipher. It verifies an encrypted backup before switching an existing database. Older builds cannot open the converted database.

1. Choose **Settings → Create encrypted backup**. Keep the complete snapshot folder together, including `private/workspace.key`. Keep a copy on a separate protected drive.
2. To restore, use the same Windows profile on this PC. From an empty workspace choose **Settings → Import an existing workspace** and select the folder containing `private`.
3. If unlocking fails, preserve the files and recover the matching key and database. Losing the Windows profile can make every copy unreadable.

Windows protects the key for your profile. Programs running as you can still access saved data. Protect your originals, exported reports, clipboard contents and earlier plaintext copies separately. [Storage and access limits](docs/FILE_ACCESS.md)

## Install on Windows x64

Choose the installer or extract the complete portable ZIP and open `ComplyPH.exe`. Compare your download with **SHA256SUMS.txt** on the release page. The Windows files are unsigned and may trigger SmartScreen. Both packages include local English OCR. The OCR and PDF components use the JPEG 2000 codec without its optional network server. ComplyPH renders PDF pages from memory without using zlib’s gzip file writer. The [Windows dependency review](docs/NATIVE_SECURITY.md) covers both components and their limitations.

The [Windows dependency review](docs/NATIVE_SECURITY.md#openjpip-server-coverage) covers both the source and version checks for the optional OpenJPIP server, which is excluded from the OCR and PDF builds. The review expires January 28, 2027 for new builds. Installed copies continue to work offline.

**Accessibility.** Linux builds use zbus 6.10.0 for screen reader communication to address [RUSTSEC-2026-0724](https://rustsec.org/advisories/RUSTSEC-2026-0724.html) and [RUSTSEC-2026-0740](https://rustsec.org/advisories/RUSTSEC-2026-0740.html). Windows continues to use UI Automation.

## Build from source on Windows

Install Git, the pinned Rust toolchain with MSVC, Visual Studio C++ Build Tools, the Windows SDK and native Windows Perl for the SQLCipher build. Run in PowerShell with Perl on PATH.

```powershell
git clone https://github.com/tatselkrik/complyph.git
Set-Location complyph
cargo build --workspace --locked
cargo run --locked
```

For OCR, run `scripts/prepare-ocr-windows.ps1` and set `COMPLYPH_OCR_DIR` to the absolute path of `target/ocr-runtime` before launching the debug build. See the [build and packaging guide](docs/BUILD.md) for tests and installer requirements.

## License

Application source is [MIT licensed](LICENSE). Fonts, dependencies and legal publications retain their respective terms. Agency names do not imply government endorsement.
