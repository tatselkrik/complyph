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

## Development assessment

These changes follow the published 0.17.5 build.

- **Document saves.** The [frozen-clock test](CONCURRENT_FILES.md) shows which
  edits a second read catches. An edit to bytes already compared can still
  escape detection in the same clock tick. Save and finish editing before review.
- **SQLite companions.** Workspace and catalog opens recheck the main file and
  the current WAL, SHM and rollback journal names after initialization. Import
  checks the existing private destination before deciding it is empty. It
  inspects source files without changing their permissions, checks both sides
  of the backup and uses the catalog's current schema limit (5). The earlier
  limit of 4 rejected current catalogs. Newer schemas are still refused.
  Tests substitute links under all three names for both source databases and
  the private destination, then exercise a clean retry. A replacement between
  checks or a different single-link regular file can still go undetected.
- **Database location.** [SQLite WAL requires local storage](https://sqlite.org/wal.html).
  On Windows, use a local drive for the private workspace, catalog and migration
  source. UNC and device paths are refused. For drive letters the app accepts
  fixed, removable and RAM drives as reported by
  [GetDriveTypeW](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getdrivetypew).
  Tests simulate mapped drives without contacting a share. This check cannot
  establish the behavior of virtual disks or sync providers. On Unix the
  operator must still select a local mount. Selected input documents retain
  their existing sharing rules.
- **Startup imports.** Windows packaging uses MSVC x64
  [DUMPBIN /DEPENDENTS](https://learn.microsoft.com/en-us/cpp/build/reference/dependents)
  to compare each staged executable's direct DLL names with its reviewed list
  in [windows_imports.py](../scripts/windows_imports.py). Missing tools, incomplete
  reports, unreviewed names, extra executables, DLLs or loader overrides in the
  package root stop packaging. OCR libraries stay in their own directory.
  This check cannot establish transitive dependencies, the actual files Windows
  resolves at launch or changes made after installation.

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
SQLite and export APIs still consume pathnames. Even after the final sidecar
check, a later SQLite operation can encounter a different file.
Exports retain atomic no-overwrite behavior. Concurrent in-place document writes,
network filesystem semantics and schedules beyond the finite concurrent profile
require further assessment. The DLL policy begins at application entry, after initial executable
imports. It is not executable signing, a full code-integrity policy, or protection
against a compromised owning user, administrator, OS or previously altered package.
