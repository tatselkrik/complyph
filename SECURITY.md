# Security

ComplyPH keeps offline document review local. AI review is a local future preview. The AI helper accepts isolation tests and explicit token revocation for sign-out. It rejects sign-in exchanges, refresh, model queries and inference. Approved legal-source updates use a separate confined downloader. See [privacy](PRIVACY.md) and [architecture](docs/ARCHITECTURE.md) for the boundaries and limits.

## Report a vulnerability

Private vulnerability reporting is not currently enabled for this repository; the automation connection cannot change that setting. To request a private contact method, open a minimal issue without exploit details or sensitive attachments. Include the app version, operating system and affected component. Do not post working exploits, access tokens or employment documents publicly. Reproductions should use fictional data and the minimum information needed to identify the problem.

## Initial security pass — 0.16.2

The public lockfile was checked against OSV/RustSec advisories on 2 December 2026. The scan initially found one vulnerability advisory and five maintenance notices. This is a focused code/dependency review, not an independent penetration test or a claim that every vulnerability is absent.

- **URL denial of service:** [RUSTSEC-2026-0592](https://rustsec.org/advisories/RUSTSEC-2026-0592.html) affects `url` through 2.5.8. Update to **2.5.9**. Source-origin comparison now rejects unapproved schemes/URLs before inspecting origins, with nested-blob regression cases. Existing HTTPS/agency restrictions limit exposure; no private-document disclosure was demonstrated.
- **Private directory redirection:** refuse symbolic links and Windows directory reparse points at private-directory roots before changing permissions or opening a workspace/connection store. Synthetic tests preserve the unrelated target and its permissions. Trailing slashes/dot components cannot bypass the leaf check. This is additional protection against redirected local storage; arbitrary ancestor redirection, a compromised OS account and filesystem races require stronger protection.
- **Advisory gate:** CI checks every registry dependency in `Cargo.lock`; unwithdrawn vulnerability findings and incomplete/service-failed scans stop the gate. Releases recheck current advisories before publication. Only public dependency names and versions are sent to OSV; the installed app does not run this scanner or send workspace data. The packaged `Security-audit.json` records the tested lockfile hash, date, scope and remaining maintenance notices.
- **Existing controls reviewed:** explicit AI preview/send approval, fixed OpenAI endpoints, token isolation, TLS verification, public-address checks, redirect restrictions, resource/input bounds and cleared worker environments. Existing confinement/canary tests remain required on Linux and Windows. Windows uses current-user DPAPI for saved AI credentials; Unix uses owner-only storage.

## Dependency maintenance — 0.17.2

Direct Chrono use has been replaced with Jiff 1.1.0, and direct PDF font parsing with Skrifa 0.50.0. Date/history and complete bundled-font metric regressions guard compatibility. Dependency-advisory profile v2 blocks direct maintenance notices as well as vulnerabilities and incomplete scans. Reports retain every transitive notice rather than hiding it.

Four transitive maintenance notices remain open. These describe maintenance status rather than demonstrated exploitable vulnerabilities. The current supported GUI/accessibility upgrade does not resolve its three notices; accessibility stays enabled. The PDF extraction stack still pins its older parser dependency. See [the dependency paths, assessed releases and remaining work](docs/DEPENDENCY_MAINTENANCE.md).

| Dependency | Advisory | Follow-up |
| --- | --- | --- |
| ttf-parser 0.25.1 | [RUSTSEC-2026-0192](https://rustsec.org/advisories/RUSTSEC-2026-0192.html) | Migrate the supported pdf-extract/lopdf stack; direct report parsing no longer uses it. |
| zbus_names 4.3.5 | [RUSTSEC-2026-0371](https://rustsec.org/advisories/RUSTSEC-2026-0371.html) | Adopt the coordinated supported AccessKit/AT-SPI migration to zbus 6. |
| zvariant 5.15.1 | [RUSTSEC-2026-0370](https://rustsec.org/advisories/RUSTSEC-2026-0370.html) | Same Linux accessibility migration; preserve accessibility support. |
| zvariant_derive 5.15.1 | [RUSTSEC-2026-0372](https://rustsec.org/advisories/RUSTSEC-2026-0372.html) | Same Linux accessibility migration. |

A clean advisory scan cannot establish application exploitability or detect unpublished problems. The gate remains separate from the native assessment below.

## File access and Windows loading — 0.17.5

The finite [file-access and loading profile](docs/FILE_ACCESS.md) validates complete
private directory chains, applies file permissions through opened handles and
target-only Windows directory permissions under pinned chains, refuses
linked databases/sidecars and pins Windows database/helper/runtime identities.
Migration refuses linked ancestors before parent creation. Snapshots compare two
reads of the same handle and check identity, size, modification time and change
time. The workspace and catalog check sidecars before and after opening SQLite.
Each Windows executable restricts late default DLL
searches to System32. Synthetic regressions and six installed storage-refusal
cases retain normal document aliases, atomic saves and saved reviews.

These protections expand the original root-only directory check. The profile
documents remaining pathname/sidecar, shared-file, initial-import and owning-user
limits. It does not establish complete filesystem-race or executable integrity
coverage.

## Remaining hardening and limits

Version 0.17.0 adds [OS-isolated document/OCR processing](docs/DOCUMENT_SANDBOX.md): capability-free Windows LPAC or mandatory Linux syscall confinement, verified before private input is sent. Protected-file, TCP/UDP, process-creation and pipe-identity probes are required. Trusted public OCR code/model preparation accepts no document input; parsing and recognition occur after confinement. Existing resource bounds remain.

Version 0.17.1 adds the separate [native dependency assessment](docs/NATIVE_SECURITY.md), upgrades Tesseract to 5.5.5 and backports upstream Leptonica/OpenJPEG bounds checks. A source-associated inventory, SPDX report, fresh public advisory scans and time-limited, exact-source match reviews qualify each package. All reviewed matches and coverage limits remain visible; the unused gzip writer in PDFium's zlib base remains affected outside the app's enabled API. This assessment is not a reproducible PDFium build attestation or independent exploit test. The Rust registry scan remains separate. Broader malicious-document/fuzz cases, maintenance migrations and remaining filesystem races require further work; neither scan covers the whole installer or OS.

The published 0.18.0 desktop uses plaintext SQLite. In development, the Windows desktop encrypts the private workspace and its backup snapshots with SQLCipher. A random key is wrapped using current-user DPAPI, alongside the database in workspace.key. Encryption complements the existing access controls. Protect the whole Windows profile. Code running as the user or a privileged administrator remains a risk. An encrypted copy alone is insufficient to recover from profile loss. Do not downgrade after conversion. See [backup and recovery](README.md#windows-backup-and-recovery).

The public library, original documents, exports, old copies, OS-managed storage and developer fixtures remain outside this protection. The Windows connection store uses its own DPAPI protection. Never use developer diagnostics to process sensitive documents. The development preview does not submit AI text. Earlier builds with live controls can share approved text under OpenAI/account policies. Windows installers remain unsigned; a GitHub Verified commit is distinct from executable code signing. Physical-device/assistive-technology checks, live eligible-account testing and independent legal/security review are separate from the automated evidence.
