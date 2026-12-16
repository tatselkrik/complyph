# Windows reader recovery — local development

`windows-reader-recovery-v1` is a finite, synthetic broker regression profile.
It adds 24 failure/cleanup scenarios in three Windows unit-test groups. This
development coverage is not a published release or a remote CI result.

| Group | Scenarios |
| --- | --- |
| Before accepted readiness (8) | A denied protection, wrong version, repeated startup stage, invalid typed header, oversized startup frame, early nonzero exit, startup timeout and startup cancellation. |
| After accepted readiness (15) | Abrupt exit, forced termination, Rust panic, empty successful exit, truncated/oversized/trailing/invalid typed reply, explicit reader refusal, valid reply followed by nonzero exit, valid reply without closing output, timeout/cancellation after input, and timeout/cancellation while the input writer is blocked. |
| Abandoned exchange (1) | Dropping the owned process before sending the bootstrap must terminate the waiting worker. |

The tests compile a small standard-library-only actor with the installed pinned
Rust toolchain. The actor is test support, not a Cargo binary or an installed
Sample. It uses disposable synthetic frame files and a fictional Word document.
No fault switches are added to the production helper.

The actor runs outside AppContainer and deliberately simulates readiness. The
tests exercise the production broker exchange and Windows process/job control,
including the existing kill-on-close job limits. They do **not** prove LPAC
confinement, simulate a parser exploit, or cover a desktop/broker/OS crash. Forced
termination sets a known exit code; it is not a real access-violation exploit.
Actual confined parsing and OCR remain covered by the separate
[adversarial-input](ADVERSARIAL_INPUTS.md) and [sandbox](DOCUMENT_SANDBOX.md) gates.

Every failure/cleanup scenario is followed by a fresh successful synthetic
exchange. Tests observe the real child handle and require it to be signaled before
returning. Invalid or absent readiness must receive only the one-byte public
bootstrap, with no document length or content. After readiness, complete synthetic
input is compared byte for byte; blocked-input cases use a 1 MiB payload that the
actor never reads. Cancellation waits for the relevant observed boundary instead
of an assumed startup delay. A complete reply followed by a nonzero exit must
still fail, and a complete reply without EOF must respect the deadline.

The post-readiness group creates an actual disposable workspace, retained reading,
review and acknowledged reviewer note before failures. Failure returns cannot be
saved as successful readings. The group compares saved reviewer events/statuses
and retained reading data, verifies unchanged original bytes and review count,
saves each healthy recovery reading and checks the retained history again after
reopening. Only the transient time of capturing a workflow view is excluded from
the comparison. This tests saved-data invariants around broker failures; it does
not model interruption during a database write.

Run locally on Windows:

```powershell
rustfmt --edition 2024 --check crates/reader/tests/support/protocol_fault_worker.rs
cargo test -p complyph-reader --lib --locked
```

The same commands run early in **Test, build, and install**, before native runtime
preparation and installation checks. The actor is compiled with warnings denied;
the normal workspace Clippy gate also checks its parent tests. No native OCR
runtime, network access or private documents are needed for these tests.

This profile passed locally on Windows during development. For the separate
native AppContainer checks and the Windows error 183 regression, see
[verification](VERIFICATION.md) and the [reader isolation design](DOCUMENT_SANDBOX.md).
Full exact-candidate Windows
and Linux CI, installed checks and release gates remain required before promotion.
Coverage-guided fuzzing, concurrent-file/sidecar stress and desktop/OS crash
recovery remain separate future work.
