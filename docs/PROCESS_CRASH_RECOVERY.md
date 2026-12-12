# Synthetic process-crash recovery

`sqlite-process-recovery-v1` exercises abrupt termination against disposable
synthetic workspaces. It runs three cases four times each with fresh databases.
Six terminations exercise cold reopening. Six more keep an older reader active.

| Case | State at the explicit crash barrier | Required recovery |
| --- | --- | --- |
| Pending transaction | Sixty-four uncommitted review notes; a small SQLite cache forces real WAL frames. | Preserve the initial event; discard every pending note. |
| Committed transaction | A reviewer note committed through the public workspace API, with WAL frames still present. | Preserve the initial event and the exact committed event. |
| Committed then pending | The committed note followed by sixty-four uncommitted notes in a new transaction. | Preserve both committed events; discard all pending notes. |

Before termination, a separate read-only connection must see only committed
events. The writer reports its barrier after checking its pending row count and
actual WAL frames. Pending cases require WAL growth beyond the size recorded
before the pending transaction, even after a committed note. The parent then
terminates its own still-running test process
and waits for termination; the actor is never allowed to exit normally. A cleanup
guard reaps the owned actor on failure. Barriers and normal sidecar cleanup have
30-second bounds. The child runs without a visible window on Windows.

In the additional rounds a read-only transaction establishes a one-event view
before the actor starts. It must still see exactly one event after termination
and after a recovery write. Ending the transaction must expose the expected
committed count and the exact new event ID through that same connection.

After each crash the production workspace opener must recover successfully,
retaining the original review, reading, initial event, committed event, finding
status, history counts and original document bytes. SQLite `integrity_check`
must return `ok`, and `foreign_key_check` must find no errors. A fresh reviewer
action must commit and remain present after another reopen. Windows deletion
observations remain unknown until actual absence is observed; access-denied
telemetry is never treated as proof that a sidecar vanished.

Run from the repository root:

```text
cargo test -p complyph-core --test crash_recovery --locked -- --nocapture
```

The existing Windows and Linux jobs run the check early, before expensive build
and installation steps, and the workspace suite includes it. The helper entry
point returns immediately during ordinary tests; only the parent supplies the
synthetic marker, nonce and temporary workspace used by an actor.

This finite profile tests process termination and recovery under local SQLite
WAL semantics. It does not simulate OS crashes, power loss, storage-controller
caches, network-filesystem durability or corrupt-file repair. It is separate
from [reader fault recovery](WINDOWS_READER_RECOVERY.md),
[concurrent-file stress](CONCURRENT_FILES.md), real confinement and physical
Windows desktop checks. No production schema or recovery policy changes.
