# Isolated document processing

ComplyPH 0.17.0 runs every new PDF/DOCX extraction and PDF OCR operation in the dedicated `complyph-reader` helper. Ordinary use needs no command prompt, sign-in or sandbox setup. Keep the helper and OCR directory with the installed/portable app.

## Document handoff

The desktop opens the selected local original and keeps its bytes in memory. It starts the helper with typed format/OCR options and synthetic protection-test metadata, without the original filename, path or hash. The pipe begins with one fixed public bootstrap byte; this carries no document information.

Before receiving a document frame, the helper must establish OS confinement and demonstrate protected-file read/write/creation denial, denied TCP/UDP access and denied child-process creation. On Windows it also tests the input pipe's client-impersonation boundary. Only a bounded readiness frame with the expected profile/version and successful checks allows the broker to send document bytes. Pre-input stage diagnostics contain fixed stage identifiers only, with strict ordering and a bounded frame count; no document content or identifiers are included.

The helper returns a bounded typed result through local pipes. Missing protection, unsupported kernels/platforms, invalid readiness, cancellation and timeouts stop the operation. There is no resource-limits-only parser fallback. Private document bytes are not written into the temporary runtime directory.

## Windows

The broker creates an ephemeral **less-privileged AppContainer (LPAC)** with **zero capabilities**. It opts out of broad ALL APPLICATION PACKAGES access. Only the selected standard pipe handles are inherited; private workspace/credential/document handles are not inherited. Detached startup uses these explicit pipes and does not create a hidden console host that would require another child process. An explicit child-process restriction and a kill-on-close job apply before the suspended process starts, limiting memory, CPU time and child-process count.

From 0.17.3, a protected per-user mutex coordinates the complete profile lifecycle across application processes, including worker termination and profile/runtime cleanup. Windows document requests queue in the trusted broker before transferring document bytes. Waiting supports cancellation and has its own bounded deadline; an abandoned or unavailable coordination object fails closed. Workers never inherit the mutex. Each request still receives a fresh LPAC and must independently demonstrate every readiness denial before receiving a document.

A trusted launcher creates a randomly named private desktop for each worker, with a protected per-container ACL and low integrity label. It first requests a fresh noninteractive window station. If Windows denies a named station to a standard user, the launcher requests a fresh system-named station. Only a collision on that second request (Windows error 183) allows use of the logon session's existing noninteractive station. The launcher rejects the original station, visible stations and untrusted owners. It never changes the existing station's permissions. See [Windows station creation](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-createwindowstationw).

On that collision path the launcher applies all eight [Windows job UI restrictions](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-jobobject_basic_ui_restrictions) to the suspended worker after job assignment. The worker checks the effective restrictions, its initial station handle's access mask and independent denials of sensitive station rights before readiness. If any check is unavailable or fails, the reader receives no document bytes. The restrictions block clipboard use, foreign UI handles and desktop switching, and isolate global atoms.

Before resuming the LPAC child, the launcher closes all of its document-pipe handles; it never reads the bootstrap or document frames. Only the confined child holds the reading end when readiness can be emitted. The launcher waits for the child and cleans up its desktop objects. An outer kill-on-close job limits the launcher/worker pair, and the worker has its own one-process job and explicit child-process restriction. The helper checks its private station/desktop identity, noninteractive flag, and separate denial of clipboard and screen rights on the launcher's original station before readiness.

A private temporary runtime contains a hash-verified copy of the trusted helper and, for OCR, the public model/DLL files. The container receives read/execute access to these resources. The declared native codec dependency closure is loaded by absolute package paths before Tesseract, with handles retained through recognition. The Windows codecs are built without optional DLL activation manifests; their C APIs have no side-by-side assembly dependencies, so startup does not require a registry grant. Packaging and publication verify that these manifests are absent. Native source versions, the renderer and model remain pinned. Other private files remain subject to LPAC access checks; system DLLs and OS-approved public resources are distinct from private documents. Windows LPAC is required; unsupported Windows versions fail closed. The broker requires successful LPAC process-creation attributes, and the helper checks its AppContainer token and zero capabilities. Before readiness it must open its explicitly granted code file while being denied a protected synthetic file granted to ALL APPLICATION PACKAGES only. This checks the LPAC exclusion in practice without relying on the unsupported class-46 user-mode token query.

Local IPC uses a single-instance, remote-client-rejecting byte pipe whose client SQOS is limited to identification. This prevents lending usable parent impersonation authority through an inherited server-side stdin handle. The reader's readiness checks test a protected canary during an impersonation attempt and revert before parsing. The source-updater and AI transports use the same hardened pipe creation; their existing Internet capabilities and approval rules remain separate.

Windows socket probes use raw Winsock calls. They record either socket permission denial or an unavailable Winsock API under the independently verified zero-capability LPAC token; both TCP and UDP must fail. This avoids Rust's standard socket initialization panic when Windows denies Winsock setup. No network capability or registry permission is granted to make the probe work.

The process and its temporary profile/runtime are cleaned up when the broker finishes. Application crashes, power loss or OS cleanup failures may leave public runtime/profile remnants; the app does not intentionally store document bytes there. OS privileges, a compromised account, administrator changes and kernel vulnerabilities remain outside this guarantee.

## Linux

After trusted OCR preparation, only the standard input/output/error descriptors remain. A **default-deny seccomp allowlist** permits reviewed memory, clock, signal, thread and standard-I/O operations. File-opening/metadata mutation, sockets/networking, executable launches, process-memory/handle access, namespace changes and unreviewed syscalls are denied. New threads inherit the restrictions; process creation is denied. An empty Landlock ruleset adds another filesystem boundary when ABI 3+ is available. Landlock is optional here because the mandatory syscall policy itself denies file opening; it remains mandatory for the separate downloader's narrower filesystem policy.

The trusted model is hash-checked and native code initialized before any document is accepted. Parsing, PDF loading/rendering and recognition happen after confinement. Public model/code preparation accepts no document input. No document-dependent fonts, configuration files or external resources can be opened on Linux; unsupported content still needs manual review. Native libraries are not fetched at runtime.

The reviewed policy targets Linux x86-64/AArch64; CI exercises x86-64. Seccomp/descriptor isolation must be supported. Unsupported architectures or unavailable enforcement stop reading; the interface can still show retained reports/readings.

## Limits and preserved history

Input remains limited to 32 MiB, ordinary PDF reading to 300 pages, extracted text to 4 MiB and OCR to 20 pages. Worker CPU/memory bounds and 20-second ordinary / 120-second OCR elapsed deadlines remain. The original is rehashed after processing before saving a new reading. Cancellation, crashes and malformed output preserve originals and earlier reviews.

Text/OCR engine identifiers, model/renderer pins, private schema 7 and public schema 5 are unchanged. Old retained readings/caches remain available; they are not retroactively described as sandboxed. Reusing a valid cached reading does not execute a new parser. OCR accuracy confirmation and legal applicability gates remain required.

From 0.17.4, new Word readings use `word-xml-3` and reject duplicate ZIP part names.
A new read request cannot reuse an older Word cache profile; it revalidates the
document in the isolated helper. Historical readings/reviews remain available
with their original method labels. Current Word caches and PDF/OCR behavior stay
available under their existing controls. See [adversarial input tests](ADVERSARIAL_INPUTS.md).

## Verification

Tests use fictional canaries/documents. Both text and OCR modes deny access to private-store, public-catalog, original-document and connection-store canaries. New reader tests compare sandboxed PDF/DOCX results with the pure reader, recognize the three existing OCR fixtures, reject incomplete/oversized frames and invalid readiness, and terminate cancelled/stalled startup without sending a document payload.

The isolation integration suite serializes independent scenarios that share the Windows per-user profile queue. A 12 December main CI run reproduced a healthy canary timing out behind other scenarios' deliberately concurrent workloads. The thread and cross-process concurrency scenarios still run their full four-way probes, with every launch required to succeed and prove its denials. Windows CI starts six harness threads to exercise this scenario coordination; startup diagnostics retain their repeated concurrent cases. Production admission deadlines, cancellation, busy refusals and confinement are unchanged. The suite never retries a failed launch.

Linux CI prepares real native OCR and records both denial proofs. Windows CI tests LPAC startup early and repeats its text-mode denial proof with a medium-integrity primary token, administrator membership disabled and privileges removed, repeats the full reader/OCR/quality/revision workflows, and runs both denial modes through the actual installed helper before publication. Publication requires every OS/advisory gate and validates these proofs and packaged helper/guide. These are technical boundary checks, not an independent penetration test, native-library vulnerability assessment or legal certification.
