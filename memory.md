# ComplyPH project memory

This file holds reusable project decisions and verified lessons. Current instructions and current source override historical entries.

## 2026-12-04

- Native dependency version matches require assessment against the pinned build features. PDFium build 8165 selects Chromium ICU `a0ea93436c528ca316a6e698e483e258839101a5`, whose `UCONFIG_ONLY_HTML_CONVERSION=1` excludes the x11-compound-text implementation and registration implicated in CVE-2026-137326. The exact advisory review, evidence, expiry and source bindings are maintained in `packaging/native/reviews.json` and `docs/NATIVE_SECURITY.md`. Reassess when those inputs change.
- CLI acceptance fixtures should reuse the complete review context in `examples/expected-checks.json`, as the existing document/reading checks do. `complyph_checks::Context` requires `normal_hours`, `ordinary_overtime` and `night_differential`; an incomplete fixture is rejected before document review.

## 2026-12-05

- SQLite migration sources need a shared-write identity lease rather than the exclusive read lease used for executable copies. The committed-WAL migration regression verifies that legitimate writer handles remain supported. Selected document aliases retain normal target semantics; private storage and executable/runtime paths use the stricter link policy documented in `docs/FILE_ACCESS.md`.
- Windows `SetSecurityInfo` propagates inheritable directory ACLs to existing child objects, so refusing a hard-linked file afterward does not preserve its ACL. Directory hardening uses a target-only operation while its validated path chain is pinned; files/sidecars/connection records are validated before individual handle-based protection. Preserve the refused-link ACL and accepted-legacy-file regressions in `docs/FILE_ACCESS.md`.

## 2026-12-06

- Kirk explicitly adopted the Windows CI checking process as a standing habit: validate affected code and test helpers before publishing, catch failures early, and require the full Windows job to pass on the exact candidate before moving it to `main`. Follow the **CI habit** section in `AGENTS.md`; existing release gates remain required.

## 2026-12-07

- Synthetic accuracy expectations belong to a hand-authored oracle, independently of engine output. Preserve qualifiers and exact evidence locations when comparing numeric terms; semicolon splitting, soft wraps and overlapping daily-hours/weekly-rest topics reproduced errors. The finite profile and deterministic test-only fixture workflow are documented in `docs/SYNTHETIC_ACCURACY.md`. Unsupported paraphrases retain manual-review outcomes; legal thresholds and source/scope definitions stay separately controlled.
- Windows protocol fault tests use test-only unconfined actors with simulated readiness and the production broker/job lifecycle. Treat them as recovery coverage, never LPAC isolation proof or a substitute for real native/installed checks. The finite profile and its limits are documented in `docs/WINDOWS_READER_RECOVERY.md`.
- Normal Windows SQLite sidecar deletion can transiently produce OS access-denied errors before the last handle closes. Private-file validation retries within 250 ms and fully revalidates each attempt; permanent denial and recreated hard links remain refusals. Preserve the real legacy-disposition and negative controls in `docs/CONCURRENT_FILES.md`.
- A Windows read lease pins the opened file identity and denies content writes through aliases; it need not freeze every spare hard-link name. A spare-name rename reproduced without changing canonical identity or bypassing the content lease. Test the opened path/content guarantees and include successful operations after release.

## 2026-12-08

- The Rust OSV gate is version-based even when a matched advisory's relevant feature is disabled. The 8 December scan caught serde_json advisories after the prior release; updating to fixed 1.0.157 cleared them while preserving the gate. Feature analysis is evidence, not an exemption from that gate. Compatible AccessKit adapter updates can be adopted without upgrading eframe/the dialog, but do not themselves remove the zbus 5 maintenance notices; keep upstream migration constraints in `docs/DEPENDENCY_MAINTENANCE.md`.
- Sidecar stress-test telemetry can itself see Windows deletion-pending access denial. Treat that existence observation as unknown, not absence, and still execute full private-file validation. Deterministic observer controls must preserve unexpected probe errors and all real validation failures; counters require actual present/absent observations.
- GitHub Actions results and the **Verified** commit badge are independent. The connector's Git-data `create_commit` path produced unsigned commits even though prior commits were GitHub-signed. Do not assume API-created commits are signed; check GitHub's `commit.verification` separately. Follow the **Commit signatures** publication guard in `AGENTS.md`.
- Kirk explicitly adopted commit signing as a standing habit: sign every future commit and verify GitHub's signature result before promotion. Existing unsigned commits do not need to be changed. Follow **Commit signatures** in `AGENTS.md`.

## 2026-12-10

- CI signature verification must target the actual PR head, not GitHub's generated merge commit, and bind the response to that exact SHA. Require the boolean `verified` value and `reason: valid`; do not accept truthy strings or another commit's signature. GitHub's documented GraphQL `createCommitOnBranch` path supports server-side signing; its returned signature and tree still require verification before promotion.

## 2026-12-12

- Keep coverage-guided tooling in the excluded `fuzz/` workspace, with its own lockfile and dated nightly. Stable Windows/Linux replay must include healthy accepted controls as well as malformed seeds; an always-rejecting validator must fail. Retain byte-exact synthetic seeds and minimized failures, preserve the application toolchain, and treat pure protocol/metadata checks separately from real OS confinement, native parsing and recognition accuracy. Follow `docs/READER_FUZZING.md`.
- Native OSV payload metadata can invalidate exact reviews even when dependency versions and affected code are unchanged. Use the diagnostic prepublication check in `docs/COMMIT_WORKFLOW.md` to catch drift early; retain full native CI. A synthetic regression reproduced native-report assertions disappearing under Python `-O`; preserve the optimization-refusal control rather than treating a diagnostic report as qualified evidence.
- SQLite crash fixtures must establish actual WAL frames and committed-only visibility from a separate connection before terminating the owned actor. Small-cache pending writes exercise WAL recovery rather than only discarded application memory. Preserve the full history and post-crash-write controls in `docs/PROCESS_CRASH_RECOVERY.md`; process termination does not establish power-loss or OS-crash durability.

## 2026-12-13

- A same-length save with restored modification time reproduced stale document acceptance even with the original identity intact. Preserve the same-handle byte comparison, alias and tail-byte controls in `docs/CONCURRENT_FILES.md`. The extra read cannot guarantee an atomic snapshot.
- Keep explicit following-condition cues shared by both rule groups. “Only if” reproduced a numeric result despite an attached restriction. Preserve the value, qualifying evidence and paragraph locations, including for adverse terms, as described in `docs/SYNTHETIC_ACCURACY.md`.
- Rewriting a byte after its comparison chunk passed reproduced stale acceptance even with two reads. Preserve the separate change-time check and the distinct-clock-tick precondition in `docs/CONCURRENT_FILES.md`. A metadata-only change may require a retry.
- The headless restart checks exercise saved readings and reviewer history. A restored-original retry also needs a working isolated reader. The desktop diagnostic exposed Windows error 183 during launcher setup in that separate check. Keep failure details and both verification paths in `docs/VERIFICATION.md`.
- Keep the [blind case packet](docs/INDEPENDENT_VALIDATION.md) separate from the rule review and internal expected outcomes. Rebuild after changes to the compiled profile, starter sources or AI instructions. Synthetic scorer tests cannot supply independent legal decisions or live model evidence.
- The approved navy-and-cream [Review workspace](docs/DESIGN.md) includes a summary, filterable cards, linked passages and offline citations. Keep saved outcomes distinct from human follow-up. Show numeric comparisons only for compatible saved rules with unambiguous values.

- 2026-12-13 · Use the [shared desktop palette](docs/DESIGN.md) for new views. Older workspace preferences default to light mode. PDF print colors stay independent of the screen theme. Format legal text without changing the byte offsets used by saved citations.

- 2026-12-13 · Test sign-in directly in the installed desktop via **Settings → ChatGPT connection…** without requiring a document. If the initial registration returns `invalid_grant`, [retry with a fresh browser request](docs/AI_REVIEW.md) using only the issued registration held in memory. Never collect or replay a browser return link.

- 2026-12-13 · The pinned desktop UI omits egui-winit browser handling. Keep account sign-in on the checked OS launch path. The opt-in Windows test `ai_transport::tests::windows_default_browser_visits_local_fixture` verifies a real browser return using a local page without signing in.

- 2026-12-14 · On standard Windows accounts an occupied system-generated station can cause error 183 after named creation is denied. Keep the private desktop and shared-station job checks in [the sandbox design](docs/DOCUMENT_SANDBOX.md). Use `occupied_logon_station_uses_limited_access_and_unique_desktop_names` and the installed restored-original retry to verify this path.
