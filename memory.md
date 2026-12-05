# ComplyPH project memory

This file holds reusable project decisions and verified lessons. Current instructions and current source override historical entries.

## 2026-12-04

- Native dependency version matches require assessment against the pinned build features. PDFium build 8165 selects Chromium ICU `a0ea93436c528ca316a6e698e483e258839101a5`, whose `UCONFIG_ONLY_HTML_CONVERSION=1` excludes the x11-compound-text implementation and registration implicated in CVE-2026-137326. The exact advisory review, evidence, expiry and source bindings are maintained in `packaging/native/reviews.json` and `docs/NATIVE_SECURITY.md`. Reassess when those inputs change.
- CLI acceptance fixtures should reuse the complete review context in `examples/expected-checks.json`, as the existing document/reading checks do. `complyph_checks::Context` requires `normal_hours`, `ordinary_overtime` and `night_differential`; an incomplete fixture is rejected before document review.

## 2026-12-05

- SQLite migration sources need a shared-write identity lease rather than the exclusive read lease used for executable copies. The committed-WAL migration regression verifies that legitimate writer handles remain supported. Selected document aliases retain normal target semantics; private storage and executable/runtime paths use the stricter link policy documented in `docs/FILE_ACCESS.md`.
- Windows `SetSecurityInfo` propagates inheritable directory ACLs to existing child objects, so refusing a hard-linked file afterward does not preserve its ACL. Directory hardening uses a target-only operation while its validated path chain is pinned; files/sidecars/connection records are validated before individual handle-based protection. Preserve the refused-link ACL and accepted-legacy-file regressions in `docs/FILE_ACCESS.md`.
