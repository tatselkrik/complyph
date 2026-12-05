/// Restrict late Windows DLL searches before parsing arguments or private input.
/// Explicit absolute-path OCR loads retain their own reviewed search flags.
pub fn harden_dll_search() -> std::io::Result<()> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::LibraryLoader::{
            LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories,
        };
        // SAFETY: process-wide policy with a fixed OS-defined search location.
        if unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) } == 0 {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok(())
}
