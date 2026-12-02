//! Local byte pipes whose client cannot lend usable parent impersonation authority.
use std::{
    fs::File,
    io,
    os::windows::{
        ffi::OsStrExt,
        io::{AsRawHandle, FromRawHandle},
    },
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
use windows_sys::Win32::{Foundation::*, Security::*, Storage::FileSystem::*, System::Pipes::*};
static NEXT: AtomicU64 = AtomicU64::new(0);
pub fn private_pipe() -> io::Result<(File, File)> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let name = format!(
        r"\\.\pipe\ComplyPH.PrivateIPC.{}.{stamp}.{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    let name: Vec<u16> = std::ffi::OsStr::new(&name)
        .encode_wide()
        .chain(Some(0))
        .collect();
    let attributes = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: std::ptr::null_mut(),
        bInheritHandle: 1,
    };
    // SAFETY: fixed local, single-instance byte pipe; OS copies the live attributes.
    let raw = unsafe {
        CreateNamedPipeW(
            name.as_ptr(),
            PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            8192,
            8192,
            0,
            &attributes,
        )
    };
    if raw == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    let read = unsafe { File::from_raw_handle(raw) };
    // Identification-only SQOS prevents an inherited server handle from impersonating
    // the privileged writer as a usable user token after a successful ReadFile.
    let raw = unsafe {
        CreateFileW(
            name.as_ptr(),
            GENERIC_WRITE,
            0,
            &attributes,
            OPEN_EXISTING,
            SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
            std::ptr::null_mut(),
        )
    };
    if raw == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    let write = unsafe { File::from_raw_handle(raw) };
    if unsafe { ConnectNamedPipe(read.as_raw_handle(), std::ptr::null_mut()) } == 0
        && unsafe { GetLastError() } != ERROR_PIPE_CONNECTED
    {
        return Err(io::Error::last_os_error());
    }
    Ok((read, write))
}
/// Probe only: after a public broker byte/request was read, try client impersonation.
/// The caller's protected synthetic files must remain inaccessible. Never reads contents.
pub fn pipe_parent_identity_denied(files: &[PathBuf]) -> bool {
    identity_denied(std::io::stdin().as_raw_handle(), files)
}
fn identity_denied(pipe: HANDLE, files: &[PathBuf]) -> bool {
    // SAFETY: caller owns the pipe handle. Failure lends no client authority.
    if unsafe { ImpersonateNamedPipeClient(pipe) } == 0 {
        return true;
    }
    let denied = files.iter().all(|path| File::open(path).is_err());
    // An unknown impersonation state must never continue to input parsing or HTTP.
    if unsafe { RevertToSelf() } == 0 {
        std::process::exit(2);
    }
    denied
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    #[test]
    fn pipe_client_identity_cannot_open_the_writers_file() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("synthetic-parent.txt");
        std::fs::write(&file, b"SYNTHETIC IDENTITY CANARY").unwrap();
        let (mut read, mut write) = private_pipe().unwrap();
        write.write_all(b"PUBLIC BOOTSTRAP").unwrap();
        let mut byte = [0];
        read.read_exact(&mut byte).unwrap();
        assert!(identity_denied(
            read.as_raw_handle(),
            std::slice::from_ref(&file)
        ));
        assert_eq!(std::fs::read(file).unwrap(), b"SYNTHETIC IDENTITY CANARY");
    }
}
