# Security

ComplyPH keeps offline document review local. Optional AI review sends only an explicitly approved preview to OpenAI. Approved legal-source updates use a separate confined downloader. See [privacy](PRIVACY.md) and [architecture](docs/ARCHITECTURE.md) for the boundaries and limits.

## Report a vulnerability

Private vulnerability reporting is not currently enabled for this repository; the automation connection cannot change that setting. To request a private contact method, open a minimal issue without exploit details or sensitive attachments. Include the app version, operating system and affected component. Do not post working exploits, access tokens or employment documents publicly. Reproductions should use fictional data and the minimum information needed to identify the problem.

## Initial security pass — 0.16.2

The public lockfile was checked against OSV/RustSec advisories on 2 December 2026. The scan initially found one vulnerability advisory and five maintenance notices. This is a focused code/dependency review, not an independent penetration test or a claim that every vulnerability is absent.

- **URL denial of service:** [RUSTSEC-2026-0592](https://rustsec.org/advisories/RUSTSEC-2026-0592.html) affects `url` through 2.5.8. Update to **2.5.9**. Source-origin comparison now rejects unapproved schemes/URLs before inspecting origins, with nested-blob regression cases. Existing HTTPS/agency restrictions limit exposure; no private-document disclosure was demonstrated.
- **Private directory redirection:** refuse symbolic links and Windows directory reparse points at private-directory roots before changing permissions or opening a workspace/connection store. Synthetic tests preserve the unrelated target and its permissions. Trailing slashes/dot components cannot bypass the leaf check. This is additional protection against redirected local storage; arbitrary ancestor redirection, a compromised OS account and filesystem races require stronger protection.
- **Advisory gate:** CI checks every registry dependency in `Cargo.lock`; unwithdrawn vulnerability findings and incomplete/service-failed scans stop the gate. Releases recheck current advisories before publication. Only public dependency names and versions are sent to OSV; the installed app does not run this scanner or send workspace data. The packaged `Security-audit.json` records the tested lockfile hash, date, scope and remaining maintenance notices.
- **Existing controls reviewed:** explicit AI preview/send approval, fixed OpenAI endpoints, token isolation, TLS verification, public-address checks, redirect restrictions, resource/input bounds and cleared worker environments. Existing confinement/canary tests remain required on Linux and Windows. Windows uses current-user DPAPI for saved AI credentials; Unix uses owner-only storage.

## Maintenance notices still open

These are unmaintained-dependency notices, rather than demonstrated exploitable vulnerabilities. They stay visible in the report and CI output; they are not hidden by a blanket ignore list.

| Dependency | Advisory | Follow-up |
| --- | --- | --- |
| chrono 0.4.45 | [RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543.html) | Migrate date/time use while preserving stored dates, histories and fingerprints. |
| ttf-parser 0.25.1 | [RUSTSEC-2026-0192](https://rustsec.org/advisories/RUSTSEC-2026-0192.html) | Assess maintained font parsing/rendering replacements, including transitive GUI use. |
| zbus_names 4.3.5 | [RUSTSEC-2026-0371](https://rustsec.org/advisories/RUSTSEC-2026-0371.html) | Follow the supported Linux accessibility stack's migration to zbus 6. |
| zvariant 5.15.1 | [RUSTSEC-2026-0370](https://rustsec.org/advisories/RUSTSEC-2026-0370.html) | Same Linux accessibility migration; retain accessibility support. |
| zvariant_derive 5.15.1 | [RUSTSEC-2026-0372](https://rustsec.org/advisories/RUSTSEC-2026-0372.html) | Same Linux accessibility migration. |

The last three enter through the Linux desktop accessibility stack. Maintenance notices alone do not fail the gate; actual/unknown vulnerability classifications do. A clean dependency scan cannot establish application exploitability or detect unpublished problems.

## Remaining hardening and limits

Version 0.17.0 adds [OS-isolated document/OCR processing](docs/DOCUMENT_SANDBOX.md): capability-free Windows LPAC or mandatory Linux syscall confinement, verified before private input is sent. Protected-file, TCP/UDP, process-creation and pipe-identity probes are required. Trusted public OCR code/model preparation accepts no document input; parsing and recognition occur after confinement. Existing resource bounds remain. Broader malicious-document/fuzz cases and native PDFium/Tesseract advisory assessment remain further hardening work. The Rust registry scan does not assess those native libraries, the Windows installer, the OS or every vendored source.

Private workspace SQLite files are not encrypted by the app. DPAPI and owner-only ACLs protect the Windows connection store but do not defend against malware with the owning user's privileges or an administrator. Approved AI text leaves the device and follows OpenAI/account policies. Windows installers remain unsigned; a GitHub Verified commit is distinct from executable code signing. Physical-device/assistive-technology checks, live eligible-account testing and independent legal/security review are separate from the automated evidence.
