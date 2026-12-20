use crate::{DirectoryGuard, pin_directory, protected_directory};
use sha2::{Digest, Sha256};
use std::{
    fs::{File, OpenOptions},
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

/// Retains the opened file and its validated directory chain.
#[derive(Debug)]
pub struct FileGuard {
    file: File,
    path: PathBuf,
    _directory: DirectoryGuard,
}
impl FileGuard {
    pub fn file(&self) -> &File {
        &self.file
    }
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Check private sidecars before opening SQLite and again before handing
    /// the connection to its first statement. The callback must only open it.
    /// SQLite still owns later creation and removal of these files.
    pub fn open_database<T, E: From<io::Error>>(
        &self,
        open: impl FnOnce(&Path) -> Result<T, E>,
    ) -> Result<T, E> {
        let validate = || self.sidecars(validate_private_file);
        validate()?;
        let connection = open(self.path())?;
        validate()?;
        Ok(connection)
    }

    fn sidecars(&self, check: fn(&Path) -> io::Result<()>) -> io::Result<()> {
        for suffix in ["-wal", "-shm", "-journal"] {
            let mut path = self.path.as_os_str().to_os_string();
            path.push(suffix);
            check(Path::new(&path))?;
        }
        Ok(())
    }

    /// Recheck current names without requesting write access or changing ACLs.
    /// Do not retain sidecar handles across SQLite cleanup or checkpointing.
    pub fn check_database_files(&self) -> io::Result<()> {
        inspect(&self.file, true)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let current = std::fs::symlink_metadata(self.path())?;
            let pinned = self.file.metadata()?;
            if (current.dev(), current.ino()) != (pinned.dev(), pinned.ino()) {
                return Err(ambiguous_file());
            }
        }
        self.sidecars(check_sidecar)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileIdentity {
    volume: u64,
    file: u128,
}
impl FileIdentity {
    pub fn at(path: &Path) -> io::Result<Self> {
        Self::of(&open_input_file(path)?)
    }
    pub fn of(file: &File) -> io::Result<Self> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let metadata = file.metadata()?;
            Ok(Self {
                volume: metadata.dev(),
                file: metadata.ino().into(),
            })
        }
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            use windows_sys::Win32::Storage::FileSystem::{
                FILE_ID_INFO, FileIdInfo, GetFileInformationByHandleEx,
            };
            let mut info: FILE_ID_INFO = unsafe { std::mem::zeroed() };
            // SAFETY: the live file handle and fixed-size output structure are valid.
            if unsafe {
                GetFileInformationByHandleEx(
                    file.as_raw_handle(),
                    FileIdInfo,
                    (&mut info as *mut FILE_ID_INFO).cast(),
                    std::mem::size_of::<FILE_ID_INFO>() as u32,
                )
            } == 0
            {
                return Err(io::Error::last_os_error());
            }
            Ok(Self {
                volume: info.VolumeSerialNumber,
                file: u128::from_le_bytes(info.FileId.Identifier),
            })
        }
    }
}

fn options(writable: bool) -> OpenOptions {
    let mut options = OpenOptions::new();
    options.read(true).write(writable);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC)
            .mode(0o600);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, FILE_SHARE_WRITE,
            SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT,
        };
        options
            .share_mode(FILE_SHARE_READ | if writable { FILE_SHARE_WRITE } else { 0 })
            .custom_flags(
                FILE_FLAG_OPEN_REPARSE_POINT | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
            );
        if writable {
            use windows_sys::Win32::{
                Foundation::{GENERIC_READ, GENERIC_WRITE},
                Storage::FileSystem::{READ_CONTROL, WRITE_DAC},
            };
            options.access_mode(GENERIC_READ | GENERIC_WRITE | READ_CONTROL | WRITE_DAC);
        }
    }
    options
}

fn inspect(file: &File, single_link: bool) -> io::Result<()> {
    regular_file(file)?;
    let mut invalid = false;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        invalid |= file.metadata()?.file_attributes() & 0x400 != 0;
    }
    invalid |= single_link && link_count(file)? != 1;
    if invalid {
        return Err(ambiguous_file());
    }
    Ok(())
}

fn ambiguous_file() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "Storage requires a regular file with an unambiguous local identity.",
    )
}

fn link_count(file: &File) -> io::Result<u64> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Ok(file.metadata()?.nlink())
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_STANDARD_INFO, FileStandardInfo, GetFileInformationByHandleEx,
        };
        let mut info: FILE_STANDARD_INFO = unsafe { std::mem::zeroed() };
        if unsafe {
            GetFileInformationByHandleEx(
                file.as_raw_handle(),
                FileStandardInfo,
                (&mut info as *mut FILE_STANDARD_INFO).cast(),
                std::mem::size_of::<FILE_STANDARD_INFO>() as u32,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(info.NumberOfLinks.into())
    }
}

fn regular_file(file: &File) -> io::Result<()> {
    let regular = file.metadata()?.is_file();
    #[cfg(windows)]
    let regular = {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::{FILE_TYPE_DISK, GetFileType};
        regular && unsafe { GetFileType(file.as_raw_handle()) } == FILE_TYPE_DISK
    };
    if !regular {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Choose a regular document file.",
        ));
    }
    Ok(())
}

/// Open a user-selected input with normal sharing and regular-file validation.
/// Symlinks selected by the user retain their existing target semantics.
pub fn open_input_file(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_FLAG_BACKUP_SEMANTICS, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
            SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT,
        };
        options
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
            .custom_flags(
                FILE_FLAG_BACKUP_SEMANTICS | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
            );
    }
    let file = options.open(path)?;
    regular_file(&file)?;
    Ok(file)
}

pub fn read_file(path: &Path) -> io::Result<FileGuard> {
    let path = std::path::absolute(path)?;
    let mut directory = pin_directory(
        path.parent()
            .ok_or_else(|| io::Error::other("Missing file directory."))?,
    )?;
    let file = options(false).open(&path)?;
    inspect(&file, false)?;
    directory.allow_file_updates()?;
    Ok(FileGuard {
        file,
        path,
        _directory: directory,
    })
}

/// Pin an existing database for SQLite's read-only backup API. Committed WAL
/// writes remain possible, while Windows replacement and linked files do not.
/// This does not change the source database's permissions.
pub fn read_database_file(path: &Path) -> io::Result<FileGuard> {
    crate::require_local_storage(path)?;
    let path = std::path::absolute(path)?;
    let mut directory = pin_directory(
        path.parent()
            .ok_or_else(|| io::Error::other("Missing database directory."))?,
    )?;
    let options = options(false);
    #[cfg(windows)]
    let options = {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};
        let mut options = options;
        options.share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE);
        options
    };
    let file = options.open(&path)?;
    inspect(&file, true)?;
    directory.allow_file_updates()?;
    Ok(FileGuard {
        file,
        path,
        _directory: directory,
    })
}

/// Opens an owner-protected data file before a database or credential consumer.
/// Existing hard links and reparse files are rejected before permission changes.
pub fn protected_file(path: &Path) -> io::Result<FileGuard> {
    protected_storage_file(path, false)
}

/// Protect an existing public catalog, including an Administrators-owned Windows
/// catalog directory created by an earlier elevated version. Private workspace
/// directories retain the stricter current-user ownership requirement.
pub fn protected_catalog_file(path: &Path) -> io::Result<FileGuard> {
    protected_storage_file(path, true)
}

fn protected_storage_file(path: &Path, public_catalog: bool) -> io::Result<FileGuard> {
    let path = std::path::absolute(path)?;
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("Missing file directory."))?;
    let mut directory = if public_catalog {
        crate::permissions::protected_catalog_directory(parent)?
    } else {
        protected_directory(parent)?
    };
    let file = options(true).create(true).truncate(false).open(&path)?;
    inspect(&file, true)?;
    protect_permissions(&file)?;
    directory.allow_file_updates()?;
    Ok(FileGuard {
        file,
        path,
        _directory: directory,
    })
}

fn protect_permissions(file: &File) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        if file.metadata()?.uid() != unsafe { libc::geteuid() } {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Storage belongs to another account.",
            ));
        }
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    #[cfg(windows)]
    crate::permissions::protect_file(file)?;
    Ok(())
}

/// Validate/protect an existing sidecar or credential record without excluding
/// legitimate SQLite writers or treating a concurrently removed sidecar as live.
pub fn validate_private_file(path: &Path) -> io::Result<()> {
    retry_private_validation(|| validate_file_once(path, true))
}

#[cfg(unix)]
fn check_sidecar(path: &Path) -> io::Result<()> {
    // Closing an extra descriptor can release process-wide SQLite locks.
    use std::os::unix::fs::MetadataExt;
    match std::fs::symlink_metadata(path) {
        Ok(info) if info.is_file() && info.nlink() == 1 => Ok(()),
        Ok(_) => Err(ambiguous_file()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

#[cfg(windows)]
fn check_sidecar(path: &Path) -> io::Result<()> {
    retry_private_validation(|| validate_file_once(path, false))
}

fn validate_file_once(path: &Path, protect: bool) -> io::Result<()> {
    let options = options(protect);
    #[cfg(windows)]
    let options = {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
        };
        let mut options = options;
        options.share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE);
        options
    };
    match options.open(path) {
        Ok(file) => {
            inspect(&file, false)?;
            match link_count(&file)? {
                0 => Ok(()),
                1 if !protect => Ok(()),
                1 => match protect_permissions(&file) {
                    Err(_) if link_count(&file)? == 0 => Ok(()),
                    result => result,
                },
                _ => Err(ambiguous_file()),
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn retry_private_validation(mut validate: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    #[cfg(not(windows))]
    {
        validate()
    }
    #[cfg(windows)]
    {
        use std::time::{Duration, Instant};
        use windows_sys::Win32::Foundation::ERROR_ACCESS_DENIED;
        let started = Instant::now();
        loop {
            let result = validate();
            // A legacy delete-pending file can reject opens or ACL updates with
            // ACCESS_DENIED until its last handle closes. Drop the failed
            // attempt's handle, then revalidate the current path from scratch.
            // Never turn an access error into success or retry a link/owner
            // refusal. A permanent denial retains its error after this bound.
            if result
                .as_ref()
                .err()
                .is_some_and(|error| error.raw_os_error() == Some(ERROR_ACCESS_DENIED as i32))
                && started.elapsed() < Duration::from_millis(250)
            {
                std::thread::sleep(Duration::from_millis(5));
                continue;
            }
            return result;
        }
    }
}

/// Copy from one pinned source handle, then verify and retain a read-only target.
pub fn verified_copy(source: &Path, target: &Path, maximum_bytes: u64) -> io::Result<FileGuard> {
    let source = read_file(source)?;
    let before = source.file.metadata()?;
    if before.len() > maximum_bytes {
        return Err(io::Error::other("The runtime file exceeds its size limit."));
    }
    let target = std::path::absolute(target)?;
    let directory = pin_directory(
        target
            .parent()
            .ok_or_else(|| io::Error::other("Missing copy directory."))?,
    )?;
    {
        let mut output = options(true).create_new(true).open(&target)?;
        let copied = io::copy(&mut source.file().take(maximum_bytes + 1), &mut output)?;
        if copied != before.len() || copied > maximum_bytes {
            return Err(io::Error::other("The runtime file changed during copying."));
        }
    }
    let copied = read_file(&target)?;
    fn digest(mut file: &File) -> io::Result<Vec<u8>> {
        file.seek(SeekFrom::Start(0))?;
        let mut hash = Sha256::new();
        let mut buffer = [0u8; 64 * 1024];
        loop {
            let count = file.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            hash.update(&buffer[..count]);
        }
        Ok(hash.finalize().to_vec())
    }
    let after = source.file.metadata()?;
    if before.len() != after.len()
        || before.modified().ok() != after.modified().ok()
        || digest(source.file())? != digest(copied.file())?
    {
        return Err(io::Error::other(
            "The runtime copy failed its integrity check.",
        ));
    }
    drop(directory);
    Ok(copied)
}

#[cfg(all(test, windows))]
mod sidecar_tests {
    use super::*;
    use std::{
        os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
        time::{Duration, Instant},
    };
    use windows_sys::Win32::Storage::FileSystem::{
        DELETE, FILE_DISPOSITION_INFO, FILE_GENERIC_READ, FILE_SHARE_DELETE, FILE_SHARE_READ,
        FILE_SHARE_WRITE, FileDispositionInfo, SetFileInformationByHandle,
    };

    fn pending_sidecar(path: &Path) -> File {
        std::fs::write(path, b"SYNTHETIC temporary sidecar").unwrap();
        let pending = OpenOptions::new()
            .read(true)
            .access_mode(FILE_GENERIC_READ | DELETE)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
            .open(path)
            .unwrap();
        let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
        // Explicit legacy disposition, rather than optional POSIX unlink,
        // retains the pending name until the last handle is closed.
        assert_ne!(
            unsafe {
                SetFileInformationByHandle(
                    pending.as_raw_handle(),
                    FileDispositionInfo,
                    (&disposition as *const FILE_DISPOSITION_INFO).cast(),
                    std::mem::size_of_val(&disposition) as u32,
                )
            },
            0
        );
        pending
    }

    #[test]
    fn delete_pending_open_is_retried_until_the_real_file_disappears() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("SYNTHETIC-workspace.sqlite3-shm");
        let mut pending = Some(pending_sidecar(&path));
        let mut attempts = 0;
        let result = retry_private_validation(|| {
            let result = validate_file_once(&path, true);
            if attempts == 0 {
                assert_eq!(result.as_ref().err().unwrap().raw_os_error(), Some(5));
                // Release only after observing the real first failed open. This
                // makes the failure/recovery ordering independent of scheduling.
                drop(pending.take());
            }
            attempts += 1;
            result
        });
        result.expect("A disappearing sidecar must not abort validation");
        assert!(attempts >= 2);
        assert!(!path.try_exists().unwrap());
    }

    #[test]
    fn a_hard_link_recreated_during_retry_is_still_refused() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("SYNTHETIC-workspace.sqlite3-wal");
        let unrelated = temp.path().join("SYNTHETIC unrelated.bin");
        let bytes = b"SYNTHETIC unrelated file must not change";
        std::fs::write(&unrelated, bytes).unwrap();
        let mut pending = Some(pending_sidecar(&path));
        let mut attempts = 0;
        let result = retry_private_validation(|| {
            let result = validate_file_once(&path, true);
            if attempts == 0 {
                assert_eq!(result.as_ref().err().unwrap().raw_os_error(), Some(5));
                drop(pending.take());
                std::fs::hard_link(&unrelated, &path).unwrap();
            }
            attempts += 1;
            result
        });
        let error = result.unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(
            error.raw_os_error(),
            None,
            "A link refusal must not be retried as a transient OS denial"
        );
        assert_eq!(attempts, 2);
        assert!(error.to_string().contains("unambiguous local identity"));
        assert_eq!(std::fs::read(&unrelated).unwrap(), bytes);
    }

    #[test]
    fn permanent_access_denial_remains_an_error_after_the_bounded_retry() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("SYNTHETIC-readonly.sqlite3-shm");
        let bytes = b"SYNTHETIC must stay unchanged";
        std::fs::write(&path, bytes).unwrap();
        let original = path.metadata().unwrap().permissions();
        let mut readonly = original.clone();
        readonly.set_readonly(true);
        std::fs::set_permissions(&path, readonly).unwrap();
        let started = Instant::now();
        let result = validate_private_file(&path);
        let elapsed = started.elapsed();
        let after = std::fs::read(&path).unwrap();
        let stayed_readonly = path.metadata().unwrap().permissions().readonly();
        std::fs::set_permissions(&path, original).unwrap();
        assert_eq!(result.unwrap_err().raw_os_error(), Some(5));
        assert!(elapsed >= Duration::from_millis(250));
        assert!(elapsed < Duration::from_secs(3));
        assert_eq!(after, bytes);
        assert!(
            stayed_readonly,
            "Validation must not clear the refused file's attributes"
        );
    }
}
