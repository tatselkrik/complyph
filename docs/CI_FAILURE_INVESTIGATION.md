# CI and Windows reader startup investigation

The published v0.17.2 application passed all four main CI jobs and its publisher.
Historical failed runs remain visible. They are not deleted, relabeled or
treated as successful verification of their original commits.

## Confirmed historical failures

- **46895352027:** the workflow used `runner.temp` in job-level `env`, where that
  context is unavailable. The historical file reproduces the actionlint error.
  The current fixed `/tmp` scanner cache path validates successfully.
- **46875542530:** the old OCR runtime failed to load `libz.dll` inside LPAC
  with Win32 error 5 / native status `C0000022`. The current runtime has no DLL
  activation manifests; source, installed Windows and native-closure checks pass.
- **46877201627:** a loader-message diagnostic failed while the four normal
  release jobs were skipped. This was a diagnostic attempt, not a release build.

## Advisory gate invalidated by daily telemetry

Run **47065716511** stopped before Windows tests because six reviewed Grype
matches acquired new fingerprints. Comparison with the previous verified raw
scan found unchanged vulnerability content; only EPSS dates/percentiles changed.

The explicit `vulnerability-content-v1` policy excludes only Grype's top-level
`epss` and derived `risk` from review fingerprints. Both remain visible in the
report and raw scanner evidence. All other fields, including unknown future
fields, remain bound. Tests verify that changes to severity, descriptions,
CVSS, fixes, namespaces, references, weaknesses and affected-range information
invalidate review identity. Source/inventory bindings, expiry, scanner version,
database freshness, positive control and upstream GitHub/OSV checks are retained.
The six reviews were migrated only after confirming equal security content;
their dispositions, reasons and supporting source evidence are preserved.

## Concurrent workspace initialization

Run **47072641443** exposed an existing private-workspace startup race in
`simultaneous_private_migrations_do_not_duplicate_or_lose_entries`: SQLite
returned `DatabaseBusy`. A separate bounded reproduction confirmed the failure
at the post-migration `journal_mode=WAL` transition. SQLite may skip its busy
handler when a lock upgrade risks deadlock. The workspace now retries only this
idempotent pragma on `DatabaseBusy`, with a five-second retry budget; schema
migrations and document writes are never replayed. Other errors still propagate.

Regression checks hold a real competing read transaction, confirm the original
busy result, then verify WAL activation and unchanged evidence after release.
The concurrent first-open test now synchronizes four callers across 24 fresh
workspaces and verifies each connection uses WAL. Newer schemas remain rejected
before any journal-mode change.

## Intermittent worker creation observation

Run **47029504805** failed once with Win32 error 2 at trusted launcher startup.
No private document was transferred before that failure.
The stronger v0.17.2 checks passed 48 concurrent probes across branch and main,
as well as normal installed Windows workflows. The longer bounded run
**47067569779** then reproduced failures in both feature graphs: 12 of 18
attempt groups failed, including worker creation with a present image/runtime,
and AppContainer profile-creation HRESULTs `8000FFFF` and `8007000A`.

The Windows broker now coordinates the whole profile lifecycle per user with
a protected, non-inherited global mutex. The lease covers profile creation,
worker execution, profile deletion and runtime cleanup. Waiting is bounded and
cancellable before any document transfer. Concurrent calls remain concurrent
at the API, queue for the isolated reader and retain fresh per-document LPACs.
Independent broker processes and cancellation/deadline cases are tested.

The bounded diagnostic runner compares the reader-only and complete workspace
feature graphs, invoking each exact compiled test executable directly. Each
graph runs the complete reader suite and eight additional concurrent cases:
224 concurrent probes, including independent broker processes, when all tests
complete. Every failed attempt
fails the run; it is not retried or converted to success. Reports retain image
hashes/imports, per-attempt logs and, on failure, bounded AppModel operational
events from the disposable runner. No Security/authentication logs are read.

`reader_only` diagnostics may reuse the exact hash-verified public v0.17.2 OCR
runtime. Full branch/main release checks still rebuild the pinned runtime and
require all four jobs, actual installation and preservation tests. Diagnostic
mode skips normal release jobs and cannot qualify a release.

The run's `complyph-reader-startup-diagnostics` artifact records measured results
and the exact source commit. This addresses the reproduced lifecycle overlap;
it does not guarantee that arbitrary operating-system startup failures are absent.
