# Native dependency security

ComplyPH 0.17.1 updates the bundled OCR engine to **Tesseract 5.5.5**, which
fixes nine upstream advisories affecting 5.5.4. It also applies upstream fixes
to the pinned Leptonica 1.87.0 and OpenJPEG 2.5.4 builds. New OCR work refuses
an older Tesseract runtime before accepting document input. Historical extracted
text and saved reviews remain readable.

## What the assessment covers

The Windows release has a source-associated inventory of **26 components**:
Tesseract, Leptonica and its codecs, PDFium, and the components associated with
PDFium's pinned source/producer metadata. This includes statically linked JPEG.
Eighteen components have reviewed CPE identities; the remainder have narrower
source-commit or upstream-advisory coverage. The inventory records those limits.

Build and publication checks use hash-pinned Grype 0.122.1 with a fresh advisory
database, published upstream GitHub advisories, and OSV source-commit queries.
A synthetic, vulnerable zlib 1.2.11 control must detect CVE-2022-37434. Scanner
errors, stale reports, missing feeds and unreviewed matches block publication.
This tooling reads public dependency metadata and never opens private document
workspaces. It does not run in the desktop or add app network requests.

## Fixes and reviewed version matches

| Component / notice | Disposition for this Windows x64 release |
| --- | --- |
| Tesseract: nine advisories for 5.5.4 | Upgrade to upstream 5.5.5. Legacy OCR, curl/archive, graphics and OpenMP are disabled. |
| Leptonica CVE-2026-137063 | Apply upstream `c493a776…`: check stream size before creating/copying the byte array. |
| OpenJPEG CVE-2026-6192 and OSV-2025-219 | Apply upstream `839936aa…` and `91d08b11…` to the separate codec. The pinned PDFium copy already contains equivalent patches 0050 and 0047. |
| OpenJPEG/OpenJPIP CVE-2026-147812 | The optional OpenJPIP server is excluded by the pinned OCR features and PDFium codec target; this is a build-specific assessment, not an upstream patch claim. |
| HarfBuzz CVE-2026-113679 / CVE-2026-113680 | Experimental WebAssembly shaper requires `HAVE_WASM`, which the pinned PDFium build does not enable. |
| HarfBuzz GHSA-r62p-jr5f-3mjm | Reported path is layout-table font subsetting/instancing. PDFium defines `HB_NO_SUBSET_LAYOUT`; ComplyPH exposes rendering, with no font-subsetting or generated-font output. |
| simdutf GHSA-2hcf-vh97-g9vq | Affects LoongArch64 LASX, outside the x64 release architecture. |
| zlib CVE-2026-85091 in PDFium's base | Affected gzip-file writer is outside the enabled memory-only rendering API. The unused base writer remains affected; this is a call-surface assessment, not a patch claim. |
| GHSA-g857-hhfv-j68w | Concerns the Ruby zlib gem, which is absent. Generic version/CPE matching confuses it with the C zlib library. |
| ICU CVE-2026-137326 | The pinned Chromium ICU build defines `UCONFIG_ONLY_HTML_CONVERSION=1`, excluding the affected x11-compound-text converter implementation and registration. |

The ICU match was assessed on **4 December 2026** against PDFium's pinned
dependency revision, both ICU library configurations, the converter source and
registration table, and the pinned producer configuration. The review binds the
exact advisory fingerprint and existing native inventory. Its applicability
depends on those source and build identities. The prebuilt-binary provenance
limits described below apply. See the [pinned ICU build](https://chromium.googlesource.com/chromium/deps/icu/+/a0ea93436c528ca316a6e698e483e258839101a5/BUILD.gn#74),
[converter guard](https://chromium.googlesource.com/chromium/deps/icu/+/a0ea93436c528ca316a6e698e483e258839101a5/source/common/ucnv_ct.cpp#19)
and [upstream advisory](https://www.vulncheck.com/advisories/icu4c-through-79.1-use-after-free-and-double-free-via-ucnv-safeclone).

The report retains every reviewed match and its reason. Reviews bind advisory
security content, the inventory, native-call source and build policy. The
current reviews are valid through **28 January 2027 (UTC)**. Changes to a
dependency, advisory or relevant code require earlier revalidation. There are
no blanket severity or “only fixed” filters. Windows target package versions, port revisions, patch hashes, runtime
file hashes, x64 imports and absent DLL activation manifests are verified.

### 29 December 2026 review

On 31 December the OSV source query for CVE-2026-147812 returned an updated
`modified` timestamp. All other fields matched the previously reviewed record.
The two OpenJPEG bindings now cover that exact record. The build features,
source pins, OpenJPIP exclusions and 28 January 2027 expiry are unchanged.

The 30-day renewal covers 23 matches across the same 26-component inventory.
All seven Grype matches in the verified 0.21.0 scan, 14 OSV matches from 15
source queries and two GitHub matches from 14 upstream repositories matched
the recorded component, advisory, feed and fingerprint. The full CI scan
must check the current feeds and the positive control again for each build.

- **Six patched-code matches.** The Leptonica and two OpenJPEG patches in
  the OCR build matched the upstream patch bytes. PDFium patches 0047 and
  0050 retain the corresponding tile-part and allocation bounds checks.
- **Fifteen matches outside the enabled paths.** The pinned ICU conversion
  configuration, HarfBuzz build flags, x64 target, PDF rendering calls and
  both OpenJPEG build configurations still exclude the affected paths.
- **Two package mismatches.** The Ruby zlib gem is absent from both native
  dependency sets.

The renewal preserves all fingerprints, source bindings and dispositions.
After the last covered UTC day, new builds must pass a renewed assessment.
This date does not disable an installed app or expire saved reviews.

### Earlier assessments

On **8 December 2026**, candidate CI detected a changed OSV commit-advisory
fingerprint for Leptonica CVE-2026-137063. The current affected range names
`c493a776e6bc6cfb1d8d15152a0b74f3d15b33fd` as its fixed event. That exact patch
is already applied by the unchanged, hash-bound overlay and rejects oversized
streams before byte-array allocation/copy. The OSV review was revalidated against
the current range and [upstream fix](https://github.com/DanBloomberg/leptonica/commit/c493a776e6bc6cfb1d8d15152a0b74f3d15b33fd).
Only that review's full advisory fingerprint/reason was refreshed. The inventory,
native source/build bindings, other reviews, expiry and fail-closed fingerprint
policy remain unchanged; a fresh full CI scan is still required.

On **10 December 2026**, a fresh candidate scan stopped on seven changed
advisory fingerprints and two new matches for **CVE-2026-147812**. The existing
Leptonica/OpenJPEG fixed events still match their pinned backports; HarfBuzz's
WASM guard and the excluded gzip-writer assessment remain applicable.
The Grype zlib fingerprint gained a Siemens reference. Each affected review was
revalidated against the complete current advisory payload and bound source.

The new notice concerns OpenJPIP's optional server/socket module. The pinned
`tesseract[core]` dependency graph requests neither OpenJPEG `jpip` nor `tools`;
the inventory-hashed port sets `BUILD_JPIP` from that absent feature. PDFium's
[pinned codec target](https://pdfium.googlesource.com/pdfium/+/1f02bc7d908ab301fa2a2babd87226a19311ff38/third_party/BUILD.gn#419)
lists decoder sources without the affected OpenJPIP server. The two exact
[OSV matches](https://osv.dev/vulnerability/CVE-2026-147812) therefore have separate,
build-specific reviews; this does not claim the upstream server code is fixed.
The inventory, build/native source bindings, patch bytes, scanner fingerprint
policy and the original 1 January 2027 expiry were unchanged at that time.
All matches remain visible and a
fresh full CI assessment is required.

On **12 December 2026**, candidate CI stopped on three changed OSV fingerprints.
OpenJPIP CVE-2026-147812 gained duplicate affected-range extraction provenance
and reordered references; its description, affected commits/versions and
server-only scope are unchanged. Zlib CVE-2026-85091 changed record and
signature-modification timestamps while retaining the same affected range,
`gzwrite` description, fixed commit and Vanir code signatures. The exact current
payloads were compared with the prior assessments and the three reviews were
revalidated against the unchanged pinned features/call surface described above.
Only their full fingerprints and reasons changed. Source/build bindings,
inventory, other reviews, scanner policy and expiry remain unchanged; a new
full CI scan is required. The unpatched unused gzip writer remains visible.

Grype review fingerprints use the explicit `vulnerability-content-v1` policy.
Only daily EPSS exploit-probability telemetry and Grype's derived risk value
are excluded from the fingerprint; both remain visible in the report and raw
scanner evidence. Descriptions, severity/CVSS, fixes, references, namespaces,
weaknesses and unknown future fields remain bound. A change to those fields
still requires review. This avoids invalidating unchanged source assessments
because an EPSS date or percentile changes. Upstream GitHub/OSV advisory
fingerprints, review expiry, source bindings and fresh-database gates retain
their existing requirements.

## Early source-advisory preflight

Before publishing a development commit, run this from the repository root with
a new ignored report path:

```text
python scripts/preflight-native-osv.py --output dist/security/native-osv-preflight.json
```

The platform-independent script reuses the full gate's OSV source-commit queries,
overlay checks and exact review matcher. It validates inventory, source/build
bindings and review dates before making requests. New advisories and any changed
OSV payload, including metadata timestamps, remain unresolved until assessed.
It never refreshes review hashes automatically. Exit status is 0 for no unresolved
OSV matches, 1 for matches needing review, and 2 for validation/service errors.
Existing evidence files are never overwritten. Only public source-commit IDs
are sent to OSV; private document storage and native binaries are not opened.

This catches the OSV metadata drift observed during development earlier on
12 December before expensive CI begins. It excludes Grype/CPE and upstream GitHub
advisory feeds. Every report is marked diagnostic and ineligible for release;
the full fresh native gate, source-bound report verifier and exact-source CI
remain required. A clear preflight is dated evidence, not a guarantee that later
CI will pass or that no vulnerabilities exist.

The native report verifier refuses Python optimization (`-O` or
`PYTHONOPTIMIZE`). A synthetic regression demonstrated that optimization removed
the verifier's assertions and previously allowed a diagnostic record through.
Refusing optimization preserves those provenance checks before report parsing;
normal verification and packaging requirements remain unchanged.

## Packaged evidence and limits

The installer and portable ZIP include `Native-audit.json`,
`Native-components.spdx.json`, `Native-inventory.json`, `Native-reviews.json`
and this guide. The release manifest binds their hashes to the tested source.
Both packaging and publication require a report checked within 24 hours and a
database built within five days. Publication repeats the public advisory scan.

PDFium remains build **8165**, with JavaScript and XFA disabled; the English
model hash and OCR limits are unchanged. Native libraries stay inside the
[document sandbox](DOCUMENT_SANDBOX.md). No library is downloaded at app runtime.

This is a project source/feature assessment, not an independent penetration
test or a guarantee against unpublished vulnerabilities. The prebuilt PDFium
archive is hash-pinned and associated with producer/source metadata; it is not
a reproducible-build attestation. Commit queries do not account automatically
for downstream patches. Linux uses the same pinned Tesseract source but relies
on distribution-maintained Leptonica/codecs, outside this Windows inventory.
Rust advisories are checked separately. Broader fuzzing, dependency maintenance
and remaining filesystem-race checks remain further work.

See [the inventory and upstream sources](../packaging/native/README.md),
[Tesseract 5.5.5](https://github.com/tesseract-ocr/tesseract/releases/tag/5.5.5),
and the exact evidence links in `Native-reviews.json`.

On **16 and 18 December 2026**, the source-commit check flagged both OpenJPEG entries
for CVE-2026-147812. Comparing the two OSV payloads showed only a change to
`modified`. The pinned OCR configuration still excludes OpenJPIP, and the
PDFium target still builds the codec without the server. Both reviews now
bind the updated record. The inventory, expiry and full CI requirements are
unchanged.

On **18 December 2026**, the Grype database changed between the pull request
and main scans of the same revision. Its CVE-2026-85091 record now lists
[zlib 1.4](https://github.com/madler/zlib/releases/tag/v1.4) as fixed. The
other change was daily EPSS telemetry. PDFium still embeds the 1.3.2 base.
The bound rendering calls load memory and produce bitmaps without using the
affected gzip file writer. Only the Grype review for this component changed.
Keep checking fix information and reassess any future output path.

On **27 December 2026**, Grype moved the first-observed date for the zlib
1.4 fix from 17 to 24 December. Comparison with the 0.19.0 scan found only
that date and daily risk and EPSS values changed. The native inventory and
PDFium calls are unchanged. The [upstream fix](https://github.com/madler/zlib/commit/df84af25dc1942490e1d1c899a07619152a46148)
concerns the gzip writer. The exact fingerprint was refreshed for this
match only. File output or a new PDFium build still requires reassessment.

## OpenJPIP server coverage

On 1 January 2027 the OSV record for [CVE-2026-147812](https://osv.dev/vulnerability/CVE-2026-147812)
differed from the 31 December assessment only in its modification timestamp.
Both exact source matches were rechecked against the pinned build definitions
below. Neither build includes the server or its socket module. The inventory,
review expiry and full native audit requirements are unchanged.

On 23 December 2026, OSV matched [CVE-2026-157917](https://osv.dev/vulnerability/CVE-2026-157917)
and [CVE-2026-157918](https://osv.dev/vulnerability/CVE-2026-157918) to both
OpenJPEG source revisions. Both advisories concern the optional OpenJPIP
server's auxiliary transport module. The two Windows builds exclude it.

- **OCR** uses [Tesseract core](../scripts/prepare-ocr-windows.ps1#L41).
  [Leptonica](../packaging/native/ports/leptonica/vcpkg.json#L37) requests
  the codec without the optional `jpip` feature. The [port](../packaging/native/ports/openjpeg/portfile.cmake#L16)
  maps that feature to `BUILD_JPIP`. The [upstream build](https://github.com/uclouvain/openjpeg/blob/6c4a29b00211eb0430fa0e5e890f1ce5c80f409f/src/lib/CMakeLists.txt#L5)
  includes the server directory only when that switch is on.
- **PDFium** builds [an explicit list of codec sources](https://pdfium.googlesource.com/pdfium/+/1f02bc7d908ab301fa2a2babd87226a19311ff38/third_party/BUILD.gn#419).
  The list omits OpenJPIP and `auxtrans_manager.c`.

The report retains all four source matches. Each review covers one component and
one exact OSV record under the existing inventory, source checks and expiry.
An installation that enables the server needs a separate assessment.

On 31 December 2026 Grype also matched both advisories by product version
against the same two components. The version records identify the same
optional server module. Four additional reviews bind those exact Grype
records separately from OSV, bringing the scan to 27 matches. The scanner
still reports each match and rejects any unreviewed fingerprint. The
inventory and review expiry are unchanged.

An OSV update for CVE-2026-157918 changed only the modification
timestamp. Both Windows reviews were revalidated against the updated
fingerprint on 23 December 2026. The server exclusions and the expiry
date remain unchanged.

On 27 December 2026 both records added the description as a second source
for the same affected range through 2.5.4. Reference order and modification
times also changed. The four updated fingerprints keep the same server
exclusions, source checks and expiry.
