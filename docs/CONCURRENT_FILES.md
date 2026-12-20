# Concurrent file stress — local development

`concurrent-files-v1` adds finite local-filesystem contention coverage using only
disposable synthetic files and saved reviews. It is development work, not a
published release or a remote CI result.

| Coverage | Bounded workload and required result |
| --- | --- |
| Snapshot validation | Sixteen rounds of seven competing-thread changes cover append, truncate, equal-length overwrite with changed time, equal-size/equal-time replacement, removal and timestamp-restored writes through the original path and a hard link. All 112 captures must refuse the changed or missing input, then accept a stable retry with the expected bytes and SHA-256. |
| Exclusive verified copies | Sixteen rounds of four contenders for one destination. Exactly one succeeds; all copies preserve source bytes, destination bytes and the winner's held identity. Existing-target refusal and successful copy after handle release/removal are separate controls. |
| Windows pinned files | Sixteen rounds of four contenders, each attempting canonical/alias writes and opened-path rename/delete. All 256 operations must produce sharing violations and preserve bytes. After release, writes, deletion and rename must work. A spare alias may be renamed while the content lease still blocks writes through that renamed alias. |
| WAL/reviewer contention | Twelve close/reopen rounds with four workspace connections, a concurrent sidecar validator and passive checkpoints. All contenders capture the same reviewer revision before release: exactly one note commits and three stale submissions return explicit conflicts per round. |
| Windows deletion controls | Real legacy delete-pending state, permanent access denial from a read-only file, and a hard link recreated during retry. Deletion may recover; persistent denial and the recreated link must remain errors. |
| Database opening | Eight rounds for each workspace and catalog sidecar name, with both insertion and replacement. All 96 linked paths must be refused without changing unrelated data or permissions. |
| Edits during byte comparison | Five timed positions through each of two names for the same file. All ten changed captures must fail and all stable retries must match the edited bytes and SHA-256. |

## Changes while opening a database

The workspace and public library check the WAL, shared-memory and rollback
journal paths before opening SQLite. They now repeat the checks after opening
and before returning the connection for its first statement. A failed second
check drops the connection. The existing Windows deletion retry policy applies
to both passes.

The test uses a stand-in for the open call so a competing thread can install a
synthetic hard link at a known point without exposing SQLite to that link.
It verifies both passes separately, compares the unrelated file's bytes and
Windows DACL or Unix mode, then requires successful ordinary recreation and
deletion. The separate WAL workload below uses actual SQLite connections.

The WAL test observes both live and absent WAL/SHM phases, including actual
last-connection cleanup and subsequent recreation. It validates WAL, SHM and
journal paths while normal connections/checkpoints run. After every round it
reopens the workspace and compares the original review, initial acknowledged
event, all accepted notes, retained reading, original document bytes and history
counts; SQLite `integrity_check` must return `ok`. Conflicting notes must never
overwrite the winner. There are 12 accepted additional notes and 36 conflicts;
this is intentional reviewer history, not unchanged event counts.

The presence observer has an explicit unknown state for a Windows access-denied
metadata probe during deletion. It still performs full private-file validation;
unknown observations increment neither the present nor the absent counter.
Stable phases must supply real observations. Deterministic regressions require
validation for unknown probes, reject persistent validation denial and preserve
unexpected probe errors. This corrects an intermittent observer panic caught by
the 8 December main CI run without reducing the contention workload or weakening
production validation.

## In-place saves with restored timestamps

An equal-length overwrite reproduced a stale snapshot when the writer restored
the modification time. Both the file identity and metadata still matched.
The reader now rewinds the same handle and compares the captured bytes in
32 KiB chunks before checking final metadata and pathname identity. This costs
one extra read of up to 32 MiB per capture, without a second document-sized
allocation. A mismatch or early end requires a fresh capture. Five single-byte
edits exercise the first byte, chunk boundaries and the short last chunk.
Stable retries must return the edited bytes and matching digest.

An additional regression changed byte zero after the comparison had already
passed it. Restoring modification time left the previous capture looking valid.
Snapshots now compare the open handle's change time before reading and after
comparison (Windows `ChangeTime` or Unix `ctime`). The synchronized cases
edit both upcoming and already compared regions, including just after the
final short chunk. The writer must establish a distinct change-time tick
within five seconds. A metadata-only change may also require a retry.

A separate test holds the reported change time constant and restores modification
time after overwriting one byte between the two reads. It exercises offsets 0,
32767, 32768 and 65536 and checks a stable retry each time. The byte comparison
catches these edits even on the simulated coarse clock. A write behind the
comparison cursor can still be missed if no timestamp advances. ComplyPH keeps
the original available to other editors throughout the read.

## Demonstrated Windows deletion failure

The initial repeated WAL run caught `Access is denied` while validating a closing
SHM file. A deterministic regression using `FileDispositionInfo` reproduced the
same error before the fix. Microsoft documents that a legacy deletion-pending
file can reject new opens until the last handle closes with
[`ERROR_ACCESS_DENIED`](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-deletefilew).

Private-file validation now retries that Windows OS error for at most a 250 ms
retry window, sleeping 5 ms between attempts. Each failed attempt releases its
handle; every retry reopens and fully validates the current pathname. Success
requires a validated file or actual `NotFound`. Persistent denial returns an
error. Custom link/owner refusals are not retried, linked files remain refused
before permission changes, and Unix validation behavior is unchanged. This does
not clear file attributes, take ownership or relax ACL requirements.

The deterministic deletion regression closes the held handle only after the
first real failed validation. Its ordering does not depend on a guessed delay.
The permanent-denial control verifies the retry bound, unchanged bytes and the
read-only attribute; the replacement-link control requires a fresh link refusal.
Existing refused-link ACL and accepted-legacy-storage regressions remain required.

## Running and limits

On Windows, run the early CI profile:

```powershell
cargo test -p complyph-paths --lib --locked
cargo test -p complyph-paths --test storage_boundaries --locked
cargo test -p complyph-core --lib snapshot_tests --locked
cargo test -p complyph-paths -p complyph-core --test concurrent_files --locked
```

Windows CI runs the storage tests early. Linux includes storage boundaries in
the broader package suite and runs the snapshot and contention checks early.
Windows sharing and deletion controls only run on Windows.

Two reads and a change-time check cannot provide an atomic snapshot. Edits
within a single filesystem clock tick, timestamps that do not reflect the
change and writes after the final observation can escape detection. The
sidecar checks do not pin paths for SQLite. Later replacements, network
filesystems, process/OS crashes and exhaustive scheduling remain outside this
finite profile. The validator's retry deadline bounds retrying, not OS call or
scheduler latency. Neither these tests nor private handles protect against a
compromised owning account, administrator or OS.

The separate [synthetic process-crash profile](PROCESS_CRASH_RECOVERY.md) covers
terminated SQLite writers with pending/committed WAL state and preserved review
history. OS crashes, power loss and network-filesystem durability remain outside
both finite profiles.
