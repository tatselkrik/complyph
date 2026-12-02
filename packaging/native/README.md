# Native dependency inventory

`inventory.json` records the Windows OCR runtime and the components associated
with the pinned PDFium producer's source metadata. It includes the JPEG codec
linked statically into Leptonica. This is a source-associated inventory, not a
reproducible-build attestation of the third-party PDFium binary.

`scripts/audit-native.py` creates an SPDX inventory and checks a fresh Grype
database, published upstream GitHub advisories and OSV source-commit results.
The synthetic zlib 1.2.11 positive control must detect CVE-2022-37434. Empty,
malformed or unavailable feeds do not qualify a release. Components with no
reviewed CPE have narrower coverage, recorded in the inventory and report.
The scanner and its database run during development/CI, never in the desktop.

The Tesseract overlay is derived from Microsoft's MIT-licensed vcpkg port at
`74f5ea45ca78988784b810ad9bbb148ea7ff76d8`. The three patches are retained.
The overlay pins upstream 5.5.5 and its SHA512, and disables the legacy OCR
engine, graphics and OpenMP. The rest of the vcpkg source remains pinned.
Tesseract's curl/archive features remain disabled, and the Windows C-ABI DLLs
are still built without optional activation manifests for capability-free LPAC.

Leptonica and OpenJPEG overlays retain their original pinned vcpkg ports and
apply the upstream fixes listed in `inventory.json`. Every overlay file is
hash-bound to the inventory; installed target versions and port revisions must
match. `reviews.json` records time-limited, exact-advisory match dispositions.
See [native security](../../docs/NATIVE_SECURITY.md) for their evidence and scope.

Public sources:

- [Tesseract 5.5.5](https://github.com/tesseract-ocr/tesseract/releases/tag/5.5.5)
- [Upstream Tesseract advisories](https://github.com/tesseract-ocr/tesseract/security/advisories)
- [Pinned vcpkg port](https://github.com/microsoft/vcpkg/tree/74f5ea45ca78988784b810ad9bbb148ea7ff76d8/ports/tesseract)
- [PDFium source dependencies](https://pdfium.googlesource.com/pdfium/+/1f02bc7d908ab301fa2a2babd87226a19311ff38/DEPS)
- [PDFium producer](https://github.com/bblanchon/pdfium-binaries/tree/83c18af693945b735503665259b728ba7d409fd0)
- [Grype CPE matching limitations](https://oss.anchore.com/docs/guides/vulnerability/interpreting-results/)
