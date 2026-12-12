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
cargo test -p complyph-core --lib snapshot_tests --locked
cargo test -p complyph-paths -p complyph-core --test concurrent_files --locked
```

The same commands are configured early in Windows and Linux CI. Windows-specific
sharing/deletion tests are excluded on Linux; Linux still runs competing copies,
synchronized snapshots and the WAL/reviewer profile. The 13 December extension
passed local Windows snapshot, contention and migration tests. Remote CI,
installed acceptance and Linux execution remain pending for this extension.

Snapshot mutations are coordinated between the first read and byte comparison.
An edit after the corresponding comparison chunk can still escape detection if
metadata is restored. The two reads do not provide an atomic snapshot of a
shared editable file. Adversarial sidecar replacement after validation, network
filesystems, process/OS crashes and exhaustive scheduling remain outside this
finite profile. The validator's retry deadline bounds retrying, not OS call or
scheduler latency. Neither these tests nor private handles protect against a
compromised owning account, administrator or OS.

The separate [synthetic process-crash profile](PROCESS_CRASH_RECOVERY.md) covers
terminated SQLite writers with pending/committed WAL state and preserved review
history. OS crashes, power loss and network-filesystem durability remain outside
both finite profiles.
