//! Temporary debug-build-only loader diagnosis. No document is accepted.
use super::*;
use windows_sys::Win32::System::Diagnostics::Debug::*;

pub(super) fn requested(startup: &Startup) -> Result<bool, String> {
    let requested = std::env::var_os("COMPLYPH_READER_LOADER_TRACE").is_some();
    if requested
        && (!startup.probe
            || startup.settings.is_none()
            || std::env::var("GITHUB_ACTIONS").as_deref() != Ok("true"))
    {
        return Err("Loader diagnosis requires a public-code-only disposable CI probe.".into());
    }
    Ok(requested)
}

pub(super) fn enable(child: &Spawned) -> Result<(), String> {
    #[repr(C)]
    struct Basic {
        reserved: usize,
        peb: *mut std::ffi::c_void,
        reserved2: [usize; 2],
        pid: usize,
        reserved3: usize,
    }
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtQueryInformationProcess(
            process: HANDLE,
            kind: u32,
            data: *mut std::ffi::c_void,
            length: u32,
            returned: *mut u32,
        ) -> i32;
    }
    let mut basic: Basic = unsafe { std::mem::zeroed() };
    let mut returned = 0;
    let process = child.process.as_raw_handle();
    if unsafe {
        NtQueryInformationProcess(
            process,
            0,
            (&mut basic as *mut Basic).cast(),
            std::mem::size_of::<Basic>() as u32,
            &mut returned,
        )
    } < 0
        || basic.peb.is_null()
        || returned as usize != std::mem::size_of::<Basic>()
    {
        return Err(
            "The synthetic loader diagnostic could not locate its suspended x64 PEB.".into(),
        );
    }
    // x64 Windows 10+ NtGlobalFlag; temporary diagnosis only, never release code.
    // The target is our own suspended, public-code-only LPAC child.
    let address = unsafe { basic.peb.cast::<u8>().add(0xbc) };
    let mut flags = 0u32;
    let mut count = 0;
    if unsafe {
        ReadProcessMemory(
            process,
            address.cast(),
            (&mut flags as *mut u32).cast(),
            4,
            &mut count,
        )
    } == 0
        || count != 4
    {
        return Err(error("read its synthetic loader flags"));
    }
    flags |= 2; // FLG_SHOW_LDR_SNAPS
    if unsafe {
        WriteProcessMemory(
            process,
            address.cast(),
            (&flags as *const u32).cast(),
            4,
            &mut count,
        )
    } == 0
        || count != 4
    {
        return Err(error("enable its synthetic loader diagnostics"));
    }
    Ok(())
}

pub(super) fn collect(child: &Spawned) -> Result<String, String> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    let mut messages = std::collections::VecDeque::new();
    for _ in 0..8192 {
        if std::time::Instant::now() >= deadline {
            return Err("The public-code-only loader diagnostic timed out.".into());
        }
        let mut event: DEBUG_EVENT = unsafe { std::mem::zeroed() };
        if unsafe { WaitForDebugEventEx(&mut event, 1000) } == 0 {
            if unsafe { GetLastError() } == ERROR_SEM_TIMEOUT {
                continue;
            }
            return Err(error("read its synthetic loader event"));
        }
        let mut status = DBG_CONTINUE;
        let mut exit = None;
        unsafe {
            match event.dwDebugEventCode {
                CREATE_PROCESS_DEBUG_EVENT => {
                    let file = event.u.CreateProcessInfo.hFile;
                    if !file.is_null() {
                        CloseHandle(file);
                    }
                }
                LOAD_DLL_DEBUG_EVENT => {
                    let file = event.u.LoadDll.hFile;
                    if !file.is_null() {
                        CloseHandle(file);
                    }
                }
                EXCEPTION_DEBUG_EVENT => {
                    if event.u.Exception.ExceptionRecord.ExceptionCode == EXCEPTION_BREAKPOINT {
                        enable(child)?;
                    } else {
                        status = DBG_EXCEPTION_NOT_HANDLED;
                    }
                }
                OUTPUT_DEBUG_STRING_EVENT => {
                    let info = event.u.DebugString;
                    let length = usize::from(info.nDebugStringLength).min(2048)
                        * if info.fUnicode == 0 { 1 } else { 2 };
                    let mut bytes = vec![0u8; length];
                    let mut count = 0;
                    if length > 0
                        && ReadProcessMemory(
                            child.process.as_raw_handle(),
                            info.lpDebugStringData.cast(),
                            bytes.as_mut_ptr().cast(),
                            length,
                            &mut count,
                        ) != 0
                    {
                        bytes.truncate(count);
                        let message = if info.fUnicode == 0 {
                            String::from_utf8_lossy(&bytes).into_owned()
                        } else {
                            String::from_utf16_lossy(
                                &bytes
                                    .as_chunks::<2>()
                                    .0
                                    .iter()
                                    .map(|v| u16::from_le_bytes([v[0], v[1]]))
                                    .collect::<Vec<_>>(),
                            )
                        };
                        messages.push_back(message.trim_matches('\0').to_owned());
                        while messages.iter().map(String::len).sum::<usize>() > 5000 {
                            messages.pop_front();
                        }
                    }
                }
                EXIT_PROCESS_DEBUG_EVENT => {
                    exit = Some(event.u.ExitProcess.dwExitCode);
                }
                _ => {}
            }
            if ContinueDebugEvent(event.dwProcessId, event.dwThreadId, status) == 0 {
                return Err(error("continue its synthetic loader event"));
            }
        }
        if let Some(code) = exit {
            return Ok(format!(
                "Public-code-only loader diagnostic exit {code}; no document accepted. {}",
                messages.into_iter().collect::<Vec<_>>().join("\n")
            ));
        }
    }
    Err("The public-code-only loader event count exceeded its bound.".into())
}
