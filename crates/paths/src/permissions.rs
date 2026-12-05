use std::{
    fs::File,
    io,
    path::{Path, PathBuf},
};

/// Keeps validated directory objects alive while path-based consumers use them.
/// Windows handles deny directory rename/deletion for the full lease.
#[derive(Debug)]
pub struct DirectoryGuard {
    path: PathBuf,
    _handles: Vec<File>,
}
impl DirectoryGuard {
    pub fn path(&self) -> &Path {
        &self.path
    }
    pub(crate) fn allow_file_updates(&mut self) -> io::Result<()> {
        #[cfg(windows)]
        {
            use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
            use windows_sys::Win32::Storage::FileSystem::{
                FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_LIST_DIRECTORY,
                FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
            };
            let mut ancestors: Vec<_> = self.path.ancestors().collect();
            ancestors.reverse();
            let mut handles = Vec::with_capacity(self._handles.len());
            for (path, original) in ancestors.into_iter().zip(&self._handles) {
                let file = std::fs::OpenOptions::new()
                    .access_mode(FILE_LIST_DIRECTORY | FILE_READ_ATTRIBUTES)
                    .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
                    .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
                    .open(path)?;
                if file.metadata()?.file_attributes() & 0x400 != 0
                    || crate::FileIdentity::of(&file)? != crate::FileIdentity::of(original)?
                {
                    return Err(redirected());
                }
                handles.push(file);
            }
            // A pinned child file now keeps this chain nonempty. Permit ordinary
            // atomic file replacement while retaining directory-delete denial.
            self._handles = handles;
        }
        Ok(())
    }
    #[cfg(windows)]
    pub(crate) fn handle(&self) -> &File {
        self._handles
            .last()
            .expect("a directory lease contains its root")
    }
}

fn redirected() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "Storage cannot use a linked directory or reparse point. Choose its actual local directory.",
    )
}

pub fn secure_directory(path: &Path) -> io::Result<()> {
    protected_directory(path).map(drop)
}

pub fn pin_directory(path: &Path) -> io::Result<DirectoryGuard> {
    walk(path, false)
}

pub fn protected_directory(path: &Path) -> io::Result<DirectoryGuard> {
    if std::path::absolute(path)?.parent().is_none() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Choose a dedicated application directory.",
        ));
    }
    walk(path, true)
}

pub(crate) fn protected_catalog_directory(path: &Path) -> io::Result<DirectoryGuard> {
    #[cfg(unix)]
    {
        protected_directory(path)
    }
    #[cfg(windows)]
    {
        if std::path::absolute(path)?.parent().is_none() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Choose a dedicated catalog directory.",
            ));
        }
        walk_windows(path, true, true)
    }
}

#[cfg(unix)]
fn walk(path: &Path, protect: bool) -> io::Result<DirectoryGuard> {
    use std::{
        ffi::CString,
        os::{
            fd::{AsRawFd, FromRawFd},
            unix::{ffi::OsStrExt, fs::MetadataExt, fs::OpenOptionsExt, fs::PermissionsExt},
        },
        path::Component,
    };
    let path = std::path::absolute(path)?;
    let mut handles = vec![
        std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open("/")?,
    ];
    let parts: Vec<_> = path
        .components()
        .filter(|c| !matches!(c, Component::RootDir))
        .collect();
    for (index, part) in parts.iter().enumerate() {
        let parent = handles.last().expect("root directory is open");
        if protect {
            let metadata = parent.metadata()?;
            let uid = unsafe { libc::geteuid() };
            if (metadata.uid() != uid && metadata.uid() != 0)
                || (metadata.mode() & 0o022 != 0 && metadata.mode() & 0o1000 == 0)
            {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "Private storage requires trusted directory ancestors with protected entries.",
                ));
            }
        }
        let name = CString::new(part.as_os_str().as_bytes())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Invalid directory name."))?;
        let flags = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
        // SAFETY: parent is a live directory descriptor; name is NUL-terminated.
        let mut raw = unsafe { libc::openat(parent.as_raw_fd(), name.as_ptr(), flags) };
        if raw < 0 && protect && io::Error::last_os_error().kind() == io::ErrorKind::NotFound {
            // Create each missing component relative to its already-open parent.
            let result = unsafe { libc::mkdirat(parent.as_raw_fd(), name.as_ptr(), 0o700) };
            if result != 0 && io::Error::last_os_error().kind() != io::ErrorKind::AlreadyExists {
                return Err(io::Error::last_os_error());
            }
            raw = unsafe { libc::openat(parent.as_raw_fd(), name.as_ptr(), flags) };
        }
        if raw < 0 {
            let error = io::Error::last_os_error();
            return Err(match error.raw_os_error() {
                Some(libc::ELOOP | libc::ENOTDIR) => redirected(),
                _ => error,
            });
        }
        // SAFETY: successful openat returns one owned descriptor.
        let directory = unsafe { File::from_raw_fd(raw) };
        if protect && index + 1 == parts.len() {
            if directory.metadata()?.uid() != unsafe { libc::geteuid() } {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "The application directory belongs to another account.",
                ));
            }
            directory.set_permissions(std::fs::Permissions::from_mode(0o700))?;
        }
        handles.push(directory);
    }
    Ok(DirectoryGuard {
        path,
        _handles: handles,
    })
}

#[cfg(windows)]
fn walk(path: &Path, protect: bool) -> io::Result<DirectoryGuard> {
    walk_windows(path, protect, false)
}

#[cfg(windows)]
fn walk_windows(path: &Path, protect: bool, allow_admin_owner: bool) -> io::Result<DirectoryGuard> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use windows_sys::Win32::{
        Foundation::{ERROR_ALREADY_EXISTS, GetLastError},
        Storage::FileSystem::{
            CreateDirectoryW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
            FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES, FILE_SHARE_READ, READ_CONTROL, WRITE_DAC,
        },
    };
    let path = std::path::absolute(path)?;
    let policy = protect.then(windows::Policy::new).transpose()?;
    let mut ancestors: Vec<_> = path.ancestors().collect();
    ancestors.reverse();
    let mut handles = Vec::with_capacity(ancestors.len());
    for current in ancestors {
        let leaf = current == path;
        let mut options = std::fs::OpenOptions::new();
        options
            .access_mode(
                FILE_LIST_DIRECTORY
                    | FILE_READ_ATTRIBUTES
                    | if protect && leaf {
                        READ_CONTROL | WRITE_DAC
                    } else {
                        0
                    },
            )
            .share_mode(FILE_SHARE_READ)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT);
        let open = || {
            let started = std::time::Instant::now();
            loop {
                match options.open(current) {
                    Err(error)
                        if error.raw_os_error() == Some(32)
                            && started.elapsed() < std::time::Duration::from_secs(2) =>
                    {
                        std::thread::sleep(std::time::Duration::from_millis(2));
                    }
                    result => return result,
                }
            }
        };
        let mut opened = open();
        if opened
            .as_ref()
            .is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
            && let Some(policy) = &policy
        {
            let wide = windows::wide(current);
            let attributes = policy.attributes();
            // SAFETY: the parent is pinned, and this descriptor creates an owner-only child.
            if unsafe { CreateDirectoryW(wide.as_ptr(), &attributes) } == 0 {
                let error = unsafe { GetLastError() };
                if error != ERROR_ALREADY_EXISTS {
                    return Err(io::Error::from_raw_os_error(error as i32));
                }
            }
            opened = open();
        }
        let directory = opened?;
        let metadata = directory.metadata()?;
        if !metadata.is_dir() || metadata.file_attributes() & 0x400 != 0 {
            return Err(redirected());
        }
        handles.push(directory);
    }
    let guard = DirectoryGuard {
        path,
        _handles: handles,
    };
    if let Some(policy) = policy {
        policy.apply(guard.handle(), allow_admin_owner, Some(guard.path()))?;
    }
    Ok(guard)
}

#[cfg(windows)]
pub(crate) fn protect_file(file: &File) -> io::Result<()> {
    // Elevated Windows tokens can create legacy SQLite files owned by the
    // Administrators group even inside an explicitly user-owned directory.
    // Keep that owner; administrators are already outside the privacy boundary.
    windows::Policy::new()?.apply(file, true, None)
}

#[cfg(windows)]
mod windows {
    use super::*;
    use std::os::windows::{
        ffi::OsStrExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    };
    use windows_sys::Win32::{
        Foundation::*,
        Security::{Authorization::*, *},
        System::Threading::*,
    };

    pub(super) fn wide(path: &Path) -> Vec<u16> {
        path.as_os_str().encode_wide().chain(Some(0)).collect()
    }
    struct Allocation(*mut std::ffi::c_void);
    impl Drop for Allocation {
        fn drop(&mut self) {
            unsafe {
                LocalFree(self.0);
            }
        }
    }
    pub(super) struct Policy {
        descriptor: Allocation,
        user: Vec<u64>,
    }
    impl Policy {
        fn user_sid(&self) -> PSID {
            // SAFETY: the aligned buffer holds TOKEN_USER and its associated SID.
            unsafe { (*self.user.as_ptr().cast::<TOKEN_USER>()).User.Sid }
        }
        pub(super) fn new() -> io::Result<Self> {
            let mut token = std::ptr::null_mut();
            if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
                return Err(io::Error::last_os_error());
            }
            // SAFETY: OpenProcessToken returned one owned handle.
            let token = unsafe { OwnedHandle::from_raw_handle(token) };
            let mut needed = 0;
            unsafe {
                GetTokenInformation(
                    token.as_raw_handle(),
                    TokenUser,
                    std::ptr::null_mut(),
                    0,
                    &mut needed,
                );
            }
            let mut user = vec![0u64; (needed as usize).div_ceil(8)];
            if unsafe {
                GetTokenInformation(
                    token.as_raw_handle(),
                    TokenUser,
                    user.as_mut_ptr().cast(),
                    needed,
                    &mut needed,
                )
            } == 0
            {
                return Err(io::Error::last_os_error());
            }
            let sid = unsafe { (*user.as_ptr().cast::<TOKEN_USER>()).User.Sid };
            let mut text = std::ptr::null_mut();
            if unsafe { ConvertSidToStringSidW(sid, &mut text) } == 0 {
                return Err(io::Error::last_os_error());
            }
            let text_guard = Allocation(text.cast());
            let mut length = 0;
            while unsafe { *text.add(length) } != 0 {
                length += 1;
            }
            let sid = String::from_utf16(unsafe { std::slice::from_raw_parts(text, length) })
                .map_err(io::Error::other)?;
            drop(text_guard);
            let descriptor: Vec<u16> =
                format!("O:{sid}D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FA;;;{sid})")
                    .encode_utf16()
                    .chain(Some(0))
                    .collect();
            let mut raw = std::ptr::null_mut();
            if unsafe {
                ConvertStringSecurityDescriptorToSecurityDescriptorW(
                    descriptor.as_ptr(),
                    1,
                    &mut raw,
                    std::ptr::null_mut(),
                )
            } == 0
            {
                return Err(io::Error::last_os_error());
            }
            Ok(Self {
                descriptor: Allocation(raw),
                user,
            })
        }
        pub(super) fn attributes(&self) -> SECURITY_ATTRIBUTES {
            SECURITY_ATTRIBUTES {
                nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: self.descriptor.0,
                bInheritHandle: 0,
            }
        }
        pub(super) fn apply(
            &self,
            directory: &File,
            allow_admin_owner: bool,
            pinned_directory: Option<&Path>,
        ) -> io::Result<()> {
            let mut existing = std::ptr::null_mut();
            let mut owner = std::ptr::null_mut();
            let result = unsafe {
                GetSecurityInfo(
                    directory.as_raw_handle(),
                    SE_FILE_OBJECT,
                    OWNER_SECURITY_INFORMATION,
                    &mut owner,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    &mut existing,
                )
            };
            if result != 0 {
                return Err(io::Error::from_raw_os_error(result as i32));
            }
            let _existing = Allocation(existing);
            let mut allowed_owner = unsafe { EqualSid(owner, self.user_sid()) } != 0;
            if !allowed_owner && allow_admin_owner {
                let mut administrators = [0u64; 9];
                let mut length = std::mem::size_of_val(&administrators) as u32;
                if unsafe {
                    CreateWellKnownSid(
                        WinBuiltinAdministratorsSid,
                        std::ptr::null_mut(),
                        administrators.as_mut_ptr().cast(),
                        &mut length,
                    )
                } == 0
                {
                    return Err(io::Error::last_os_error());
                }
                allowed_owner =
                    unsafe { EqualSid(owner, administrators.as_ptr().cast_mut().cast()) } != 0;
            }
            if !allowed_owner {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "This application directory belongs to another Windows account.",
                ));
            }
            if let Some(path) = pinned_directory {
                // SetSecurityInfo propagates inheritable ACEs to existing child
                // objects, including hard links which have not been inspected.
                // SetFileSecurityW changes only this directory. Its entire
                // validated chain is still pinned without write/delete sharing,
                // so the pathname cannot be replaced or changed into a reparse
                // point while this operation reopens it. Future children still
                // receive the policy's inheritable ACEs at creation.
                if unsafe {
                    SetFileSecurityW(
                        wide(path).as_ptr(),
                        DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                        self.descriptor.0,
                    )
                } == 0
                {
                    return Err(io::Error::last_os_error());
                }
                return Ok(());
            }
            let mut dacl = std::ptr::null_mut();
            let mut present = 0;
            let mut defaulted = 0;
            if unsafe {
                GetSecurityDescriptorDacl(
                    self.descriptor.0,
                    &mut present,
                    &mut dacl,
                    &mut defaulted,
                )
            } == 0
            {
                return Err(io::Error::last_os_error());
            }
            // Apply the policy to the inspected handle, never by reopening its name.
            let result = unsafe {
                SetSecurityInfo(
                    directory.as_raw_handle(),
                    SE_FILE_OBJECT,
                    DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    dacl,
                    std::ptr::null_mut(),
                )
            };
            if result != 0 {
                return Err(io::Error::from_raw_os_error(result as i32));
            }
            Ok(())
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};
    #[test]
    fn linked_private_directories_are_refused_without_changing_the_target() {
        let temp = tempfile::tempdir().unwrap();
        let target = temp.path().join("unrelated");
        std::fs::create_dir(&target).unwrap();
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755)).unwrap();
        let link = temp.path().join("private");
        symlink(&target, &link).unwrap();
        for path in [link.clone(), link.join(".")] {
            assert_eq!(
                secure_directory(&path).unwrap_err().kind(),
                io::ErrorKind::PermissionDenied
            );
        }
        assert_eq!(
            std::fs::metadata(&target).unwrap().permissions().mode() & 0o777,
            0o755
        );
        assert_eq!(std::fs::read_dir(&target).unwrap().count(), 0);
    }
}
