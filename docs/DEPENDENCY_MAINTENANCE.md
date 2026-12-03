# Dependency maintenance — 0.17.2

This pass replaces ComplyPH's direct Chrono and ttf-parser uses and assesses
released GUI/accessibility upgrade paths as of 3 December 2026. It does **not**
claim that all transitive maintenance notices are resolved.

## Implemented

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

## Remaining upstream constraints

| Notice | Resolved dependency path | Supported-upgrade assessment |
| --- | --- | --- |
| ttf-parser 0.25.1 | pdf-extract 0.12.1 → lopdf 0.42.0 → ttf-parser | The parser is unconditional in lopdf 0.42.0. Released lopdf 0.47.0 uses optional Skrifa, but released pdf-extract 0.12.1 still requires lopdf `^0.42`. Updating ComplyPH's lopdf alone would leave the old copy or require an unreviewed extraction migration. |
| zbus_names 4.3.5 | egui-winit → AccessKit → AT-SPI/zbus 5 | Standalone names moved into zbus 6. The published accessibility stack still requires zbus 5. |
| zvariant 5.15.1 | AccessKit/AT-SPI/zbus 5 | Wire types moved into zbus 6. No compatible published AccessKit migration is available in the assessed versions. |
| zvariant_derive 5.15.1 | zbus 5/zvariant 5 | Same coordinated upstream migration. |

The latest released egui/eframe **0.38.0** still selects
`accesskit_winit ^0.34.2`. Published AccessKit Unix **0.24.1** and AT-SPI common
**0.21.1** still select the affected stack; even published AT-SPI **0.30.0**
selects zbus 5. A GUI version bump therefore does not remove these notices.
The existing dialog port targets egui 0.37. ComplyPH retains that tested GUI and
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
- [lopdf 0.47.0](https://crates.io/crates/lopdf/0.47.0)
- [egui-winit 0.38.0 dependencies](https://crates.io/api/v1/crates/egui-winit/0.38.0/dependencies)
- [AccessKit Unix 0.24.1 dependencies](https://crates.io/api/v1/crates/accesskit_unix/0.24.1/dependencies)
- [AccessKit AT-SPI 0.21.1 dependencies](https://crates.io/api/v1/crates/accesskit_atspi_common/0.21.1/dependencies)
- [AT-SPI 0.30.0 dependencies](https://crates.io/api/v1/crates/atspi/0.30.0/dependencies)
- [zbus merger notice](https://osv.dev/vulnerability/RUSTSEC-2026-0370)
