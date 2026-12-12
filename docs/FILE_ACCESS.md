# File access and Windows loading — 0.17.5

The finite `file-access-loading-v1` profile covers private storage creation,
SQLite/credential files, document snapshots and Windows helper/runtime loading.
Synthetic regressions reproduced five gaps before the fixes: creation through a
junction ancestor, migration-parent creation through an ancestor, migrations of
a hard-linked unrelated database, and acceptance of a replaced document whose
length and modification time matched the original. Installed acceptance also
exposed Windows parent ACL propagation changing an otherwise refused hard-linked
file's permissions; a direct local ACL regression reproduced that fifth case.

## Storage and snapshots

Directory creation walks each component and rejects symbolic links and Windows
reparse points. Unix creation uses `openat`/`mkdirat` relative to an opened parent,
checks trusted ancestor ownership/write permissions and applies mode 0700 through
the opened leaf. Windows opens the directory chain without delete sharing,
rejects reparse attributes and applies owner-only permissions while the inspected
objects and their directory chains remain pinned. Existing private directories must belong to the current account. No ownership
takeover is attempted. A linked ancestor is refused before creating its children.
Windows files created by an elevated token may retain Administrators ownership,
including legacy SQLite files. That trusted group owner is accepted for files
inside the user-owned protected directory; another user's ownership is refused.
The file owner is preserved when its DACL is restricted.
Existing public catalog directories may also retain Administrators ownership;
earlier public-library versions created those directories with ordinary Windows
defaults. This exception does not apply to private workspace/connection roots.

Windows directory updates use the documented target-only `SetFileSecurityW`
operation while every component remains pinned against write/delete sharing.
This older API is used for its nonpropagating behavior: `SetSecurityInfo` would
apply inheritable ACEs to existing, uninspected children, including hard links.
Regular files receive handle-based permissions only after validation. Existing
sidecars/connection records are individually protected; a sidecar concurrently
removed by SQLite is treated as absent. New children inherit the directory policy
at creation. Owners are preserved throughout.

Local development adds the finite [concurrent file profile](CONCURRENT_FILES.md).
It reproduced a Windows deletion-pending sidecar failure. Validation now retries
Windows access-denied errors within a 250 ms window, releasing the failed handle
and revalidating the current path each time. A persistent denial remains an error;
only a validated file or actual absence succeeds. Link and owner checks remain
required. This change is not part of the published 0.17.5 evidence.

Private workspace/catalog databases and the connection lock are opened before
their consumers and retained for the consumer's lifetime. Existing nonregular,
reparse or multiply linked files are refused before file-permission changes.
SQLite also uses `SQLITE_OPEN_NOFOLLOW`; existing WAL, SHM and journal files are
checked for links. On Windows, retained handles deny replacement of the main
database. Directory leases allow ordinary child-file updates after a pinned
child exists, retaining directory-delete denial. Atomic credential saves and
concurrent stores remain supported. Migration uses SQLite's backup API with a
read-only source lease that permits committed WAL activity, preserves its source
permissions and keeps the existing data-version/integrity checks.

Selected document links keep their normal target semantics. A snapshot compares
two bounded reads of the same regular-file handle, then checks size, modification
time, change time and the current pathname's identity (Unix device/inode or Windows volume/file
identifier). This detects the tested replacements and [in-place changes with
restored timestamps](CONCURRENT_FILES.md). Shared documents can still change
after comparison.

## Windows executable and DLL preparation

Each executable restricts late default DLL searches to System32 before processing
arguments or private input. Explicit absolute OCR loads retain their existing
DLL-directory/System32 flags. A separate-process regression first proves that
Windows can load a harmless copied Microsoft DLL from the current directory,
then proves that the restricted policy refuses the same basename.

Desktop network helpers are launched by an absolute, pinned executable path with
their own directory as the working directory. Reader and network-worker runtime
copies use one pinned source handle, exclusive new destinations, bounded copying
and SHA-256 comparison through held handles. Windows retains read-only file leases
until the child exits, denying writes/replacement through other hard-link names.
Reader OCR preparation accepts only the fourteen DLLs and one model in the pinned
native inventory. A cross-check rejects drift between that inventory and the
compiled allowlist. No native version, model or sandbox capability is changed.

These controls use Microsoft's documented [file sharing](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilew),
[handle-based file permissions](https://learn.microsoft.com/en-us/windows/win32/api/aclapi/nf-aclapi-setsecurityinfo),
[target-only directory permissions](https://learn.microsoft.com/en-us/windows/win32/api/securitybaseapi/nf-securitybaseapi-setfilesecurityw)
and [default DLL directories](https://learn.microsoft.com/en-us/windows/win32/api/libloaderapi/nf-libloaderapi-setdefaultdlldirectories).

## Evidence and limits

Rust regressions cover linked ancestors, unrelated hard-linked databases and
sidecars, normal selected aliases, deterministic document replacement, Windows
directory/file leases, verified copies and the DLL search positive/negative
control, unchanged refused-file ACLs and protected accepted legacy files/directories.
Existing migration, atomic credential-save, concurrent storage and
actual sandboxed helper tests remain required.

Installed Windows profile `file-access-installed-v1` requires six refusals:
one linked ancestor, workspace/catalog hard links and three SQLite sidecar hard
links. It compares unrelated target bytes and ACLs, reads a normally selected
document alias and reopens the original saved review unchanged. Packaging records
the profile and publication validates its exact-source evidence. Unit loading
tests and installed storage tests provide different evidence.

This is bounded regression coverage, not a proof against every filesystem race.
Unix directory descriptors do not prevent an owning account from renaming paths;
SQLite and export APIs still consume pathnames. Workspace and library sidecars
are checked before and after opening the database. A later SQLite operation
can still encounter a different file.
Exports retain atomic no-overwrite behavior. Concurrent in-place document writes,
network filesystem semantics and schedules beyond the finite concurrent profile
require further assessment. The DLL policy begins at application entry, after initial executable
imports. It is not executable signing, a full code-integrity policy, or protection
against a compromised owning user, administrator, OS or previously altered package.
