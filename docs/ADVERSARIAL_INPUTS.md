# Adversarial document regressions

ComplyPH 0.17.4 rejects DOCX archives with duplicate ZIP part names before
extracting text. ZIP readers can select different entries when names repeat;
ComplyPH must not silently choose an operative document part. A synthetic
duplicate `word/document.xml` reproduced a successful reading in 0.17.3.
The ZIP library's name index had already collapsed the duplicates before the
previous per-entry uniqueness check ran. The reader now checks the archive's
duplicate-name metadata before iterating that index.

New Word readings use `word-xml-3`. New read requests revalidate older Word
caches through the confined helper, including a matching file hash with an old
`word-xml-2` reading. Current Word caches remain usable. Historical readings,
reports, timestamps, reviewer notes and statuses retain their original values;
the update does not relabel historical methods. PDF and OCR method/model pins
and database schemas remain unchanged.

If a Word file is rejected, open a trusted local original in Word or another
trusted editor and save a fresh DOCX copy. Compare its contents before reviewing
it. The app does not repair an ambiguous package or pick one duplicate part.

## Finite regression profile

`document-input-regressions-v1` is a deterministic synthetic suite, with no real
personal documents or live accounts. Generated hostile files stay in disposable
test directories and are not included in installed Samples.

| Coverage | Cases and expected behavior |
| --- | --- |
| DOCX container damage | Non-ZIP bytes, truncated central directory, CRC mismatch and duplicate part names: unreadable, with no partial text. |
| Hostile XML | Unclosed XML, undeclared entities, external file/network entities and internal entity expansion: unreadable. |
| DOCX limits | XML depth, paragraph count, text size, ZIP entry count, expanded text-part size and aggregate expanded data: limit reached. |
| PDF damage and limits | Invalid header, truncated object, page overflow, cyclic Form XObjects, excessive drawing operations and oversized expanded content streams: rejected within existing bounds. |
| External PDF action | Supported public text is readable; a synthetic external URI receives no connection. |
| Deterministic mutations | Twelve truncation/byte-change cases per format: bounded report or safe worker failure, followed by a successful fresh reading. A mutation may still be a readable file. |
| OCR preflight/recovery | Malformed container and 21-page input are rejected; a known fictional scan remains readable afterward. |
| Broker input size | A file above 32 MiB is refused before attempting to start an executable. |

The 22 named document cases each run through a real OS-confined helper, check
the exact expected status, and then process a repaired valid document through a
fresh helper. All generated files are below 512 KiB; compressed expansion cases
remain below 128 KiB while declaring/containing data beyond the existing limits.
Tests verify unchanged input/sentinel bytes, bounded output, no successful
connection to a local synthetic resource, and byte-equivalent saved review,
reviewer events and retained reading data across cache changes and reopening.
Only the transient time of capturing a view is excluded from those comparisons.

Seven additional Linux protocol fault cases exercise abrupt exit, forced child
termination, truncated/oversized/trailing replies, timeout and cancellation
after receiving a synthetic document frame. The broker must refuse incomplete
results and terminate/reap the child; subsequent healthy requests must work.
These Python fault fixtures deliberately simulate readiness and run outside
confinement. They test broker lifecycle/error handling and are not isolation
proofs. Windows runs the actual hostile-file/recovery corpus under LPAC. The
separate [Windows reader recovery profile](WINDOWS_READER_RECOVERY.md), currently
local development, adds 24 simulated-readiness failure/cleanup scenarios with
real Windows job control, fresh-worker recovery and saved-history comparisons.
It also is not confinement proof.

## Installed Windows acceptance

`scripts/test-hostile-installed.py` uses the actual installed desktop and a fresh
fictional workspace. It generates a duplicate package independently with Python's
ZIP writer, creates a review and acknowledged reviewer note, then injects an
explicitly synthetic legacy Word-cache fixture. A normal read must bypass that
old cache, reject the duplicate file without partial text, and read the repaired
original afterward. Original hashes, saved review/action/reading rows, the public
catalog and the default workspace must remain intact. The report labels the
legacy-cache fixture and binds its results to the exact CI commit/version.

All four complete branch jobs must pass before integrating the exact tested tree.
All four main jobs and installed Windows acceptance must pass before publication.
The publisher requires the new profile and rejection/recovery/history evidence.

For local development with the prepared native runtime:

```sh
COMPLYPH_OCR_DIR="$PWD/target/ocr-runtime" COMPLYPH_REQUIRE_READER_OCR=1 \
  cargo test -p complyph-extract -p complyph-reader --locked
```

This finite corpus is regression coverage, not an ongoing fuzz campaign or a
complete security assessment of every PDF/XML/codec implementation. Larger
coverage-guided campaigns and the separate filesystem/DLL work remain planned.
