# Reader protocol fuzzing

The isolated `fuzz/` workspace tests ComplyPH's pure protocol code. It is excluded
from the application workspace, has its own committed lockfile, and does not
change the stable app toolchain or shipped dependencies. Its 73 deterministic
synthetic seeds reuse the message shapes and failure boundaries exercised by the
[Windows recovery tests](WINDOWS_READER_RECOVERY.md).

## Targets and independent expectations

- `reader_frames` compares length headers, payload bytes and consumed positions
  against a small independent wire-format oracle. It checks zero/exact/over-limit
  frames, truncated input, preserved trailing data, output refusal before writing,
  short writes, JSON flush failures and typed handshake/reply/probe/startup
  roundtrips. A second path constructs two valid frames, limits each read to
  three bytes and injects a single interruption or broken pipe at an input-selected
  offset. Interrupted reads must resume and leave the second frame intact.
  Broken pipes must fail at the exact offset even when more bytes are available.
  A matching output test accepts at most three bytes per write. It injects an
  interruption, a broken pipe or a zero-byte write once, then accepts more data.
  Only an interruption may resume. The resulting bytes must match the complete
  frame and a second frame after recovery, or exactly the prefix before a
  permanent failure.
  Stable replay covers every header and body offset for payload lengths 0–64
  and four boundary positions at the 8192-byte maximum. These 2,344 positions
  exercise 7,032 deterministic write faults in addition to the read cases.
- `reader_readiness` decodes arbitrary proofs and tests accepted proofs by changing
  each required boolean and identity control individually. Each change must
  invalidate acceptance. A proof for one OCR mode must fail for the other. The
  optional Landlock field must remain optional. Stable replay requires healthy
  platform/version seeds to be accepted, so rejecting every proof cannot produce
  a passing result. Both Windows socket-denial forms are seeded and replayed.
- `reading_metadata` checks pure saved-reading validators. Healthy current and
  legacy OCR records must remain accepted; mixed provenance, incorrect model,
  renderer or confidence thresholds, missing/misaligned pages, more than twenty
  pages and invalid processing metadata must fail. It checks UTF-8 uncertainty
  boundaries, reversed/overflowing ranges and confidence limits. Processing tests
  cover zero/maximum image dimensions, signed skew extremes and invalid contrast
  bounds. Word cache checks require the current reading profile and keep OCR
  metadata separate from plain-text caches. No OCR recognition is performed.

Inputs are capped at 16 KiB. Frame decoding uses limits of 0, 1, 64 and 8192 bytes;
these bounded protocol targets do not allocate the full document/report limits.
The harness neither launches readers nor calls native document parsers. It tests
proof validation, not whether the operating system actually enforces a claimed
denial. Keep the separate real Linux/Windows isolation, recovery and installer
checks. This finite smoke campaign is not a security certification, sustained
fuzzing campaign or legal/AI accuracy assessment.

## Stable replay on Windows or Linux

From the repository root, using the normal pinned stable toolchain:

```text
python -m unittest discover -s scripts/tests -p test_reader_fuzz.py
python scripts/reader_fuzz_seeds.py
cargo fmt --manifest-path fuzz/Cargo.toml --check
cargo test --manifest-path fuzz/Cargo.toml --lib --locked
cargo clippy --manifest-path fuzz/Cargo.toml --lib --tests --locked -- -D warnings
```

`fuzz/seeds.json` binds every seed's bytes and application version to the reviewed
generator. After an intentional application-version/protocol change, review
`scripts/reader_fuzz_seeds.py`, regenerate with `--write`, and review the resulting
seed/hash diff. Seed expectations are not learned from the fuzz target output.

## Coverage-guided Linux campaign

CI installs the exact versions recorded in `fuzz/toolchain.json`: dated nightly
`nightly-2026-12-11`, `cargo-fuzz 0.13.2`, and locked `libfuzzer-sys 0.4.13`.
On an x86-64 Linux development host, prepare and run from the repository root:

```text
rustup toolchain install nightly-2026-12-11 --profile minimal
cargo install cargo-fuzz --version 0.13.2 --locked
cargo fetch --manifest-path fuzz/Cargo.toml --locked
python scripts/run-reader-fuzz.py --seconds 20 --output-directory dist/reader-fuzz
```

Use a new evidence directory for every run. The runner validates locks before
building with address sanitizer and coverage instrumentation. Cargo-fuzz has no
`--locked` build flag; its build runs offline, and both application and fuzz
lockfile hashes must stay unchanged. Tool installation/fetching happens before
this offline build. The application stable toolchain file remains unchanged.

Each target has a 20-second default campaign, 5-second per-input timeout, 512 MiB
libFuzzer RSS limit, 64 MiB individual allocation limit and 16 KiB input limit.
The runner imposes a separate 600-second build deadline and campaign deadline
30 seconds beyond the requested duration, killing the Linux process group on a
timeout. It accepts 1–300 seconds per target for deliberate longer local runs.
RSS/allocation limits are libFuzzer controls, not OS sandboxing or address-space
limits; ASan needs a large virtual address space. CI also bounds the overall step
and job. A fixed engine seed aids comparison; execution counts and explored paths
can still vary with host speed.

The existing Linux job runs all three targets; no required CI job is removed or
renamed. The Windows job runs seed/regression replay and warning checks. The
security job audits the separate fuzz lockfile as well as the application graph.
Linux evidence in `complyph-reader-fuzz` includes tool/build logs, summary,
generated corpus and failures, even when the campaign fails after startup.

## Investigating a failure

Keep the original `failures/` input and engine log first. A failed/deadline-limited
campaign cannot be reported as passing. Reproduce with the pinned toolchain, for
example (substitute the saved synthetic input path):

```text
cargo +nightly-2026-12-11 fuzz run --fuzz-dir fuzz --features fuzzing reader_frames path/to/saved-input
cargo +nightly-2026-12-11 fuzz tmin --fuzz-dir fuzz --features fuzzing reader_frames path/to/saved-input
```

Use equivalent input/time/memory limits for deliberate reproduction/minimization.
After fixing an actual defect, keep the minimized synthetic case under
`fuzz/regressions/<target>/` and document its cause and fix in the regression
README. Both stable replay and the next campaign include it. No discovered
failure is implied by the initial hand-authored seeds. Never use real documents,
private file paths, credentials or user storage as fuzz input or uploaded evidence.
