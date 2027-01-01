# Dependency maintenance

## Linux accessibility — 1 January 2027

Version 0.22.0 selects zbus and zbus_macros 6.12.0 and zbus_utils 6.3.0.
The update addresses a D-Bus deadlock in [RUSTSEC-2026-0752](https://github.com/RustSec/advisory-db/blob/main/crates/zbus/RUSTSEC-2026-0752.md).
The Linux accessibility adapter uses this dependency. Windows keeps its
existing UI Automation adapter. The unused zocket 0.2.2 package was removed.

## Linux accessibility — 31 December 2026

The earlier lockfile selected zbus and zbus_macros 6.10.0 for Linux accessibility.
[RUSTSEC-2026-0740](https://rustsec.org/advisories/RUSTSEC-2026-0740.html)
reports a denial of service affecting the previously selected zbus 6.9.0.
The Windows desktop dependency tree excludes zbus.

[RUSTSEC-2026-0724](https://rustsec.org/advisories/RUSTSEC-2026-0724.html)
supersedes the earlier decision to wait on the Unix adapter. Unknown D-Bus
header fields could interrupt accessibility communication.
Upstream accesskit_unix 0.24.2 still requires zbus 5.

The local `vendor/accesskit-unix` package re-exports the adapter from
[nexaccess-unix 0.3.11](https://crates.io/crates/nexaccess-unix/0.3.11),
an independent fork. It forwards the selected runtime and uses the same AccessKit
types as accesskit_winit. The registry audit treats this fork as a direct
dependency. The Windows adapter remains unchanged.

Check the resolved path with `cargo tree --locked --target x86_64-unknown-linux-gnu -i zbus`.
On Linux run `cargo check --locked -p accesskit_winit`. Before removing the
local patch, verify upstream accepts a fixed version, repeat the dependency
checks and test focus and announcements with a Linux screen reader.

The 0.17.2 pass replaced ComplyPH's direct Chrono and ttf-parser uses and assessed
released GUI/accessibility paths on 3 December 2026. The 8 December reassessment
below is local development, not a new release. Four transitive maintenance
notices remain visible; no claim that they are resolved is made.

## Compatibility review — 13 December 2026

The public crate registry still lists [pdf-extract 0.12.1](https://crates.io/api/v1/crates/pdf-extract/0.12.1/dependencies)
with `lopdf ^0.42`, excluding 0.48.0. [AccessKit Unix 0.24.2](https://crates.io/api/v1/crates/accesskit_unix/0.24.2/dependencies)
requires `zbus ^5.19`, and [AT-SPI common 0.21.2](https://crates.io/api/v1/crates/accesskit_atspi_common/0.21.2/dependencies)
requires `zvariant ^5.15`. Even [AT-SPI 0.30.0](https://crates.io/api/v1/crates/atspi/0.30.0/dependencies)
requires `zbus ^5.5`. The published zbus 6.6.0 release is outside those zbus
ranges. Keep the PDF types, accessibility support and lockfiles unchanged
until compatible upstream releases can be tested.

The local OSV scan of 502 registry packages found zero vulnerability matches,
zero direct maintenance notices and the same four transitive notices below.
The native diagnostic separately returned zero unresolved matches across
15 source queries. Full native and exact-source CI checks are still required.

## Local development reassessment — 8 December 2026

Released public registry metadata was checked again. The lockfile now adopts
the compatible AccessKit release from 6 December without advancing eframe or
changing the patched file dialog:

| Package | Previous lock | Updated lock |
| --- | --- | --- |
| accesskit_winit | 0.34.2 | 0.34.3 |
| accesskit_windows | 0.35.2 | 0.35.3 |
| accesskit_consumer | 0.39.2 | 0.39.3 |
| accesskit_unix | 0.24.1 | 0.24.2 |
| accesskit_atspi_common | 0.21.1 | 0.21.2 |
| accesskit_macos | 0.27.2 | 0.27.3 |
| accesskit_ios | 0.2.2 | 0.3.0 |

The consumer update fixes grafted subtree roots being lost during updates that
omit tree information. The official release coordinates adapter dependencies;
the iOS version change is required by the published winit adapter and is not a
new supported application target. The adapter series requires Rust 1.87, below
ComplyPH's declared 1.95 minimum and pinned 1.100.0 toolchain. AccessKit, X11,
Wayland and existing GUI features remain enabled. See the
[released consumer change](https://github.com/AccessKit/accesskit/blob/6d0a5fef47a2b4a4395b8689eb6db9d35874f7f8/accesskit_consumer/CHANGELOG.md).

The fresh baseline OSV scan also found two new advisories against the locked
`serde_json 1.0.154`:
[RUSTSEC-2026-0649](https://osv.dev/vulnerability/RUSTSEC-2026-0649) concerns
RawValue deserialization from an untrusted map;
[RUSTSEC-2026-0650](https://osv.dev/vulnerability/RUSTSEC-2026-0650) concerns
excessive stack use while parsing crafted Value input. Both are fixed in stable
**1.0.157**, published on 7 December. ComplyPH now pins that version exactly.
The recorded Windows feature graph did not enable `raw_value`,
`arbitrary_precision` or `unbounded_depth`; an advisory match alone is not proof
that this application was exploitable. The version-based gate still requires
the fix and has not been bypassed.

After the updates, the scan covers the same **502 public registry packages**
with **zero known vulnerability matches, zero direct maintenance warnings and
four transitive maintenance warnings**. Only these eight package versions and
their checksums change in the lockfile; no unrelated dependency refresh is
included. This is dated advisory evidence, not a permanent security guarantee.

Local Windows regression suites, desktop units/AI safeguard integration, desktop
build and warning checks validate the update. A broad desktop integration run
hit the previously reproduced native reader station error 183; it is recorded
as failed, not passed. Native/installed checks remain required in exact-candidate
CI. Linux/macOS/iOS execution and interactive assistive-technology checks have
not been performed for these changes. Local evidence is recorded under
`work/dependency-review-2026-12-08` and is not shipped.

## Implemented in 0.17.2

- **Jiff 1.1.0** replaces Chrono in catalog metadata, review dates, desktop
  labels/export filenames and report timestamps. Stored Unix seconds, canonical
  review dates and UTC strings keep their existing representation. Catalog UTC
  strings retain `+00:00` and the previous fractional-second precision. Negative
  Unix fractions keep floor-second semantics. Existing histories are not rewritten.
- **Skrifa 0.50.0** replaces direct PDF font parsing. The bundled Lato font bytes
  are unchanged. A reference captured with the previous renderer checks every
  Unicode scalar value, glyph ID, advance, line metric and bounding metric for
  both fonts. The previous U+FFFF sentinel-to-missing-glyph mapping is now
  explicitly rejected rather than exporting a `.notdef` symbol. Unsupported text
  still has the full JSON export route.
- **Dependency advisory profile v2** records resolved direct registry edges.
  Known vulnerabilities, incomplete scans and direct maintenance notices block
  CI/publication. Transitive notices stay visible in `Security-audit.json` and
  logs. Updating a direct package does not misclassify an older transitive copy
  as direct. Only public package names/versions are sent to OSV.

## Remaining upstream constraints — rechecked 8 December

| Notice | Resolved dependency path | Supported-upgrade assessment |
| --- | --- | --- |
| ttf-parser 0.25.1 | pdf-extract 0.12.1 → lopdf 0.42.0 → ttf-parser | The parser is unconditional in lopdf 0.42.0. Latest stable lopdf is now 0.48.0, using optional Skrifa, but latest stable pdf-extract remains 0.12.1 and still requires lopdf `^0.42`. Updating ComplyPH's lopdf alone would leave the old copy and break the shared Document type used by the extractor, or require a separately reviewed extraction migration. |
| zbus_names 4.3.5 | egui-winit → AccessKit → AT-SPI/zbus 5 | Standalone names moved into zbus 6. The published accessibility stack still requires zbus 5. |
| zvariant 5.15.1 | AccessKit/AT-SPI/zbus 5 | Wire types moved into zbus 6. No compatible published AccessKit migration is available in the assessed versions. |
| zvariant_derive 5.15.1 | zbus 5/zvariant 5 | Same coordinated upstream migration. |

The latest released egui/eframe **0.38.0** still selects
`accesskit_winit ^0.34.2`. Published AccessKit Unix **0.24.2** and AT-SPI common
**0.21.2** still select the affected stack; even published AT-SPI **0.30.0**
selects zbus 5. A GUI version bump therefore does not remove these notices.
The existing dialog port targets egui 0.37. ComplyPH retains that GUI and
keeps AccessKit, X11 and Wayland support enabled. It does not suppress the
notices, remove accessibility or introduce replacement dependency forks.

The remaining four notices describe maintenance status, rather than currently
demonstrated exploitable vulnerabilities. They still require follow-up. Adopt
an official compatible PDF extraction/font update and the coordinated
AccessKit/AT-SPI/zbus 6 migration when available, with the existing extraction,
report, accessibility and sandbox tests. A different reader implementation
requires its own reviewed reading profile.

## Validation and scope

Tests cover catalog timestamp precision and pre-epoch semantics, leap dates,
UTC midnight conversions, local day/year boundaries, unknown timestamps,
complete bundled-font mappings and metrics, PDF text/Unicode/pagination and
retained catalog/revalidation history. Existing installed Windows, document
sandbox, native-advisory, upgrade and preservation checks remain release gates.
Headless layout checks do not replace physical-device/assistive-technology tests.

The workspace stays at `C:\ProgramData\ComplyPH`, private/public schemas 7/5,
20 rules and 19 references. Native OCR/model pins and confinement are unchanged.
The app gains no network requests from these build-time checks. See
[native assessment](NATIVE_SECURITY.md) and [security](../SECURITY.md).

## Upstream evidence

- [Chrono notice and alternatives](https://osv.dev/vulnerability/RUSTSEC-2026-0543)
- [ttf-parser notice and alternatives](https://osv.dev/vulnerability/RUSTSEC-2026-0192)
- [PDF extraction manifest](https://github.com/jrmuizel/pdf-extract/blob/47b792ba04c5f3b6e478072b2efb8e1a2a06ec7e/Cargo.toml)
- [Current pdf-extract releases](https://crates.io/api/v1/crates/pdf-extract)
- [Published pdf-extract 0.12.1 requirements](https://crates.io/api/v1/crates/pdf-extract/0.12.1/dependencies)
- [lopdf 0.48.0 requirements](https://crates.io/api/v1/crates/lopdf/0.48.0/dependencies)
- [egui-winit 0.38.0 dependencies](https://crates.io/api/v1/crates/egui-winit/0.38.0/dependencies)
- [AccessKit winit 0.34.3 dependencies](https://crates.io/api/v1/crates/accesskit_winit/0.34.3/dependencies)
- [AccessKit Unix 0.24.2 dependencies](https://crates.io/api/v1/crates/accesskit_unix/0.24.2/dependencies)
- [AccessKit AT-SPI 0.21.2 dependencies](https://crates.io/api/v1/crates/accesskit_atspi_common/0.21.2/dependencies)
- [AT-SPI 0.30.0 dependencies](https://crates.io/api/v1/crates/atspi/0.30.0/dependencies)
- [zbus merger notice](https://osv.dev/vulnerability/RUSTSEC-2026-0370)
