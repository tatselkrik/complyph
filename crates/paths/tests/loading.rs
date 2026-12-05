#![cfg(windows)]

use std::{fs, path::PathBuf, process::Command};
use windows_sys::Win32::{Foundation::FreeLibrary, System::LibraryLoader::LoadLibraryW};

#[test]
fn windows_search_excludes_current_directory() {
    let name: Vec<u16> = "ComplyPH-SYNTHETIC-loader-control.dll"
        .encode_utf16()
        .chain(Some(0))
        .collect();
    if std::env::var_os("COMPLYPH_SYNTHETIC_DLL_PROBE").is_some() {
        // The positive control maps an unchanged Microsoft system DLL copied
        // under a unique synthetic name. No project DLL or private input is used.
        let control = unsafe { LoadLibraryW(name.as_ptr()) };
        assert!(
            !control.is_null(),
            "The default-search positive control did not load"
        );
        unsafe {
            FreeLibrary(control);
        }
        complyph_paths::harden_dll_search().unwrap();
        let blocked = unsafe { LoadLibraryW(name.as_ptr()) };
        if !blocked.is_null() {
            unsafe {
                FreeLibrary(blocked);
            }
        }
        assert!(
            blocked.is_null(),
            "The restricted search loaded a CWD-only DLL"
        );
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    let windows = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
    fs::copy(
        windows.join("System32/version.dll"),
        temp.path().join("ComplyPH-SYNTHETIC-loader-control.dll"),
    )
    .unwrap();
    let result = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "windows_search_excludes_current_directory",
            "--nocapture",
        ])
        .current_dir(temp.path())
        .env("COMPLYPH_SYNTHETIC_DLL_PROBE", "1")
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "Synthetic loader check failed: {}",
        String::from_utf8_lossy(&result.stdout)
    );
}
