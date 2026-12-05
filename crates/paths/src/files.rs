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
    let options = options(true);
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
