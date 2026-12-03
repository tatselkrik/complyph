//! Ephemeral capability-free LPAC, explicit inherited pipes and a kill-on-close job.
mod desktop;
mod network;
use crate::{
    process::{Control, Process},
    protocol::Startup,
};
use std::{
    fs,
    io::Read,
    os::windows::{
        ffi::OsStrExt,
        fs::MetadataExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Security::{Authorization::*, *},
    System::{JobObjects::*, Threading::*},
};
fn wide(value: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    value.as_ref().encode_wide().chain(Some(0)).collect()
}
fn error(stage: &str) -> String {
    format!(
        "The isolated reader could not {stage} (Windows error {}).",
        unsafe { GetLastError() }
    )
}
struct Sid(PSID);
impl Drop for Sid {
    fn drop(&mut self) {
        unsafe {
            FreeSid(self.0);
        }
    }
}
struct Local(*mut std::ffi::c_void);
impl Drop for Local {
    fn drop(&mut self) {
        unsafe {
            LocalFree(self.0);
        }
    }
}
fn text_sid(sid: PSID) -> Result<String, String> {
    let mut text = std::ptr::null_mut();
    // SAFETY: sid is a valid OS-provided SID. The returned allocation is released by Local.
    if unsafe { ConvertSidToStringSidW(sid, &mut text) } == 0 {
        return Err(error("format its security identity"));
    }
    let _guard = Local(text.cast());
    let mut length = 0;
    while unsafe { *text.add(length) } != 0 {
        length += 1;
    }
    String::from_utf16(unsafe { std::slice::from_raw_parts(text, length) })
        .map_err(|_| "The reader security identity was invalid UTF-16.".into())
}
fn token() -> Result<OwnedHandle, String> {
    let mut raw = std::ptr::null_mut();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut raw) } == 0 {
        return Err(error("open its security token"));
    }
    Ok(unsafe { OwnedHandle::from_raw_handle(raw) })
}
fn owner_sid() -> Result<String, String> {
    let token = token()?;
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
    let mut buffer = vec![0u64; (needed as usize).div_ceil(8)];
    if unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenUser,
            buffer.as_mut_ptr().cast(),
            needed,
            &mut needed,
        )
    } == 0
    {
        return Err(error("read its owner identity"));
    }
    let user = unsafe { &*buffer.as_ptr().cast::<TOKEN_USER>() };
    text_sid(user.User.Sid)
}

/// Per-user, cross-process coordination. Workers never inherit this handle.
pub(super) struct ProfileLease {
    handle: OwnedHandle,
    // Windows mutex ownership belongs to the acquiring thread.
    _thread_bound: std::marker::PhantomData<std::rc::Rc<()>>,
}
impl ProfileLease {
    pub(super) fn acquire(cancel: &AtomicBool, timeout: Duration) -> Result<Self, String> {
        let owner = owner_sid()?;
        let name = wide(format!("Global\\ComplyPH.DocumentReader.Profile.{owner}"));
        let policy = wide(format!("O:{owner}D:P(A;;GA;;;SY)(A;;GA;;;{owner})"));
        let mut descriptor = std::ptr::null_mut();
        if unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                policy.as_ptr(),
                1,
                &mut descriptor,
                std::ptr::null_mut(),
            )
        } == 0
        {
            return Err(error("protect profile coordination"));
        }
        let descriptor = Local(descriptor);
        let attributes = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            bInheritHandle: 0,
        };
        let raw = unsafe { CreateMutexW(&attributes, 0, name.as_ptr()) };
        if raw.is_null() {
            return Err(error("open protected profile coordination"));
        }
        let handle = unsafe { OwnedHandle::from_raw_handle(raw) };
        let start = Instant::now();
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err("Reading cancelled. The original is unchanged.".into());
            }
            if start.elapsed() >= timeout {
                return Err("The Windows reader is busy. Wait for the other document to finish and try again. No document was sent.".into());
            }
            match unsafe { WaitForSingleObject(handle.as_raw_handle(), 20) } {
                WAIT_OBJECT_0 => {
                    return Ok(Self {
                        handle,
                        _thread_bound: std::marker::PhantomData,
                    });
                }
                WAIT_TIMEOUT => {}
                WAIT_ABANDONED => {
                    unsafe {
                        ReleaseMutex(handle.as_raw_handle());
                    }
                    return Err("Windows reader profile cleanup was interrupted. Try the document again. No document was sent.".into());
                }
                _ => return Err(error("wait for protected profile coordination")),
            }
        }
    }
}
impl Drop for ProfileLease {
    fn drop(&mut self) {
        unsafe {
            ReleaseMutex(self.handle.as_raw_handle());
        }
    }
}

#[cfg(test)]
mod profile_lease_tests {
    use super::*;

    #[test]
    fn queued_profile_acquisition_can_cancel_without_owning_the_lease() {
        let cancel = std::sync::Arc::new(AtomicBool::new(false));
        let _owner = ProfileLease::acquire(&cancel, Duration::from_secs(2)).unwrap();
        let waiter_cancel = cancel.clone();
        let (started, ready) = std::sync::mpsc::channel();
        let waiter = std::thread::spawn(move || {
            started.send(()).unwrap();
            ProfileLease::acquire(&waiter_cancel, Duration::from_secs(2))
                .err()
                .unwrap()
        });
        ready.recv().unwrap();
        cancel.store(true, Ordering::Relaxed);
        assert!(waiter.join().unwrap().contains("cancelled"));
    }

    #[test]
    fn queued_profile_acquisition_has_a_deadline() {
        let _owner =
            ProfileLease::acquire(&AtomicBool::new(false), Duration::from_secs(2)).unwrap();
        let waiter = std::thread::spawn(|| {
            ProfileLease::acquire(&AtomicBool::new(false), Duration::from_millis(25))
                .err()
                .unwrap()
        });
        assert!(waiter.join().unwrap().contains("busy"));
    }
}

fn grant_runtime(path: &Path, container: PSID) -> Result<(), String> {
    let user = owner_sid()?;
    let container = text_sid(container)?;
    set_access_policy(
        path,
        &format!(
            "O:{user}D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FA;;;{user})(A;OICI;GRGX;;;{container})"
        ),
    )
}
fn set_access_policy(path: &Path, policy: &str) -> Result<(), String> {
    let sddl = wide(policy);
    let mut descriptor = std::ptr::null_mut();
    if unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            1,
            &mut descriptor,
            std::ptr::null_mut(),
        )
    } == 0
    {
        return Err(error("prepare its access policy"));
    }
    let guard = Local(descriptor);
    let (mut present, mut defaulted) = (0, 0);
    let mut dacl = std::ptr::null_mut();
    if unsafe { GetSecurityDescriptorDacl(guard.0, &mut present, &mut dacl, &mut defaulted) } == 0 {
        return Err(error("read its access policy"));
    }
    let result = unsafe {
        SetNamedSecurityInfoW(
            wide(path).as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            dacl,
            std::ptr::null_mut(),
        )
    };
    if result != 0 {
        return Err(format!(
            "The reader directory could not be protected (Windows error {result})."
        ));
    }
    Ok(())
}

type CreateProfile = unsafe extern "system" fn(
    *const u16,
    *const u16,
    *const u16,
    *const SID_AND_ATTRIBUTES,
    u32,
    *mut PSID,
) -> i32;
type DeleteProfile = unsafe extern "system" fn(*const u16) -> i32;
struct Profile {
    name: Vec<u16>,
    sid: Sid,
    delete: DeleteProfile,
    _library: libloading::os::windows::Library,
}
impl Drop for Profile {
    fn drop(&mut self) {
        unsafe {
            (self.delete)(self.name.as_ptr());
        }
    }
}
fn profile() -> Result<Profile, String> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| "The reader clock is unavailable.")?
        .as_nanos();
    let name = wide(format!(
        "ComplyPH.DocumentReader.{}.{stamp}",
        std::process::id()
    ));
    // Broker only: do not statically import userenv (and its UI dependencies)
    // into the capability-free worker. Restrict resolution to Windows System32.
    let library =
        unsafe { libloading::os::windows::Library::load_with_flags("userenv.dll", 0x800) }
            .map_err(|_| "Windows profile management could not be loaded from System32.")?;
    let create: CreateProfile = unsafe {
        *library
            .get(b"CreateAppContainerProfile\0")
            .map_err(|_| "Windows AppContainer profile creation is unavailable.")?
    };
    let delete: DeleteProfile = unsafe {
        *library
            .get(b"DeleteAppContainerProfile\0")
            .map_err(|_| "Windows AppContainer profile cleanup is unavailable.")?
    };
    let mut sid = std::ptr::null_mut();
    let code = unsafe {
        create(
            name.as_ptr(),
            name.as_ptr(),
            name.as_ptr(),
            std::ptr::null(),
            0,
            &mut sid,
        )
    };
    if code < 0 || sid.is_null() {
        return Err(format!(
            "Windows could not create the offline reader container (HRESULT 0x{:08X}). No document was sent.",
            code as u32
        ));
    }
    Ok(Profile {
        name,
        sid: Sid(sid),
        delete,
        _library: library,
    })
}
fn verified_copy(source: &Path, target: &Path) -> Result<(), String> {
    if fs::symlink_metadata(source)
        .map_err(|_| "A reader runtime file is missing.")?
        .file_attributes()
        & 0x400
        != 0
    {
        return Err("The reader runtime cannot use reparse-point code/model files.".into());
    }
    fs::copy(source, target).map_err(|_| "A public reader runtime file could not be copied.")?;
    use sha2::{Digest, Sha256};
    fn digest(path: &Path) -> Result<Vec<u8>, String> {
        let mut file =
            fs::File::open(path).map_err(|_| "A reader runtime file could not be verified.")?;
        let mut hash = Sha256::new();
        let mut buffer = [0; 64 * 1024];
        loop {
            let size = file
                .read(&mut buffer)
                .map_err(|_| "A reader runtime file could not be verified.")?;
            if size == 0 {
                break;
            }
            hash.update(&buffer[..size]);
        }
        Ok(hash.finalize().to_vec())
    }
    if digest(source)? != digest(target)? {
        return Err("The public reader runtime copy failed its integrity check.".into());
    }
    Ok(())
}
fn prepare_ocr(source_exe: &Path, runtime: &Path, sid: PSID) -> Result<(), String> {
    let source = source_exe
        .parent()
        .ok_or("The reader package directory is unavailable.")?
        .join("OCR");
    #[cfg(debug_assertions)]
    let source = std::env::var_os("COMPLYPH_OCR_DIR")
        .map(PathBuf::from)
        .unwrap_or(source);
    let target = runtime.join("OCR");
    complyph_paths::secure_directory(&target)
        .map_err(|_| "The OCR runtime could not be protected.")?;
    grant_runtime(&target, sid)?;
    let mut count = 0;
    let mut bytes = 0u64;
    for item in fs::read_dir(&source).map_err(|_| "The packaged OCR directory is missing.")? {
        let item = item.map_err(|_| "An OCR runtime entry could not be inspected.")?;
        let name = item.file_name();
        let Some(text) = name.to_str() else {
            continue;
        };
        if !(text.eq_ignore_ascii_case("eng.traineddata")
            || text.to_ascii_lowercase().ends_with(".dll"))
        {
            continue;
        }
        let metadata = fs::symlink_metadata(item.path())
            .map_err(|_| "An OCR runtime file could not be inspected.")?;
        count += 1;
        bytes = bytes
            .checked_add(metadata.len())
            .ok_or("The OCR runtime exceeded its limit.")?;
        if !metadata.is_file() || count > 64 || bytes > 256 * 1024 * 1024 {
            return Err("The public OCR runtime is invalid or too large.".into());
        }
        let destination = target.join(name);
        verified_copy(&item.path(), &destination)?;
        grant_runtime(&destination, sid)?;
    }
    for file in ["pdfium.dll", "tesseract.dll", "eng.traineddata"] {
        if !target.join(file).is_file() {
            return Err("A required public OCR runtime file is missing.".into());
        }
    }
    Ok(())
}
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct BrokerStart {
    startup: Startup,
    runtime: PathBuf,
    profile_sid: String,
}
pub fn spawn(source: &Path, startup: &Startup, runtime: &Path) -> Result<Process, String> {
    let profile = profile()?;
    grant_runtime(runtime, profile.sid.0)?;
    // This readable-by-AAP canary distinguishes LPAC from ordinary AppContainer.
    // The protected DACL intentionally has no per-container or restricted-package grant.
    let package_canary = runtime.join("all-packages-only.txt");
    fs::write(
        &package_canary,
        b"SYNTHETIC ALL APPLICATION PACKAGES CONTROL",
    )
    .map_err(|_| "The LPAC control file could not be created.")?;
    let user = owner_sid()?;
    set_access_policy(
        &package_canary,
        &format!("O:{user}D:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;FA;;;{user})(A;;GR;;;S-1-15-2-1)"),
    )?;
    let executable = runtime.join("complyph-reader.exe");
    verified_copy(source, &executable)?;
    grant_runtime(&executable, profile.sid.0)?;
    if startup.settings.is_some() {
        prepare_ocr(source, runtime, profile.sid.0)?;
    }
    let (read_in, write_in) = pipe()?;
    let (read_out, write_out) = pipe()?;
    let stderr = fs::OpenOptions::new()
        .write(true)
        .open("NUL")
        .map_err(|_| "The reader error stream could not be opened.")?;
    for (handle, flags) in [
        (write_in.as_raw_handle(), 0),
        (read_out.as_raw_handle(), 0),
        (stderr.as_raw_handle(), HANDLE_FLAG_INHERIT),
    ] {
        if unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, flags) } == 0 {
            return Err(error("limit inherited handles"));
        }
    }
    let metadata = serde_json::to_string(&BrokerStart {
        startup: startup.clone(),
        runtime: runtime.to_owned(),
        profile_sid: text_sid(profile.sid.0)?,
    })
    .map_err(|_| "The reader launcher metadata could not be encoded.")?;
    let launcher_desktop = desktop::current_path()?;
    let child = suspended(Launch {
        executable: &executable,
        runtime,
        mode: "--broker",
        metadata: &metadata,
        handles: [
            read_in.as_raw_handle(),
            write_out.as_raw_handle(),
            stderr.as_raw_handle(),
        ],
        container: None,
        desktop: Some(&launcher_desktop),
        ocr: startup.settings.is_some(),
    })?;
    resume(&child)?;
    drop(read_in);
    drop(write_out);
    drop(stderr);
    Ok(Process {
        input: Some(Box::new(write_in)),
        output: Some(Box::new(read_out)),
        control: Box::new(WindowsControl {
            process: child.process,
            job: child.job,
            _profile: profile,
        }),
    })
}
struct Launch<'a> {
    executable: &'a Path,
    runtime: &'a Path,
    mode: &'a str,
    metadata: &'a str,
    handles: [HANDLE; 3],
    container: Option<PSID>,
    desktop: Option<&'a [u16]>,
    ocr: bool,
}
struct Spawned {
    process: OwnedHandle,
    job: OwnedHandle,
    thread: OwnedHandle,
}
fn resume(child: &Spawned) -> Result<(), String> {
    if unsafe { ResumeThread(child.thread.as_raw_handle()) } == u32::MAX {
        unsafe {
            TerminateJobObject(child.job.as_raw_handle(), 1);
        }
        return Err(error("resume its protected process"));
    }
    Ok(())
}
fn suspended(launch: Launch<'_>) -> Result<Spawned, String> {
    let mut capabilities = SECURITY_CAPABILITIES {
        AppContainerSid: launch.container.unwrap_or(std::ptr::null_mut()),
        Capabilities: std::ptr::null_mut(),
        CapabilityCount: 0,
        Reserved: 0,
    };
    let mut opt_out = 1u32;
    let mut child_policy = 1u32;
    let mut handles = launch.handles;
    let count = if launch.container.is_some() { 4 } else { 1 };
    let mut size = 0;
    unsafe {
        InitializeProcThreadAttributeList(std::ptr::null_mut(), count, 0, &mut size);
    }
    let mut storage = vec![0usize; size.div_ceil(std::mem::size_of::<usize>())];
    let list = storage.as_mut_ptr().cast();
    if unsafe { InitializeProcThreadAttributeList(list, count, 0, &mut size) } == 0 {
        return Err(error("initialize process attributes"));
    }
    struct Attributes(LPPROC_THREAD_ATTRIBUTE_LIST);
    impl Drop for Attributes {
        fn drop(&mut self) {
            unsafe {
                DeleteProcThreadAttributeList(self.0);
            }
        }
    }
    let _attributes = Attributes(list);
    let mut values = vec![(
        PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
        handles.as_mut_ptr().cast(),
        std::mem::size_of_val(&handles),
    )];
    if launch.container.is_some() {
        values.extend([
            (
                PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES,
                (&mut capabilities as *mut SECURITY_CAPABILITIES).cast(),
                std::mem::size_of_val(&capabilities),
            ),
            (
                PROC_THREAD_ATTRIBUTE_ALL_APPLICATION_PACKAGES_POLICY,
                (&mut opt_out as *mut u32).cast(),
                4,
            ),
            (
                PROC_THREAD_ATTRIBUTE_CHILD_PROCESS_POLICY,
                (&mut child_policy as *mut u32).cast(),
                4,
            ),
        ]);
    }
    for (kind, data, length) in values {
        if unsafe {
            UpdateProcThreadAttribute(
                list,
                0,
                kind as usize,
                data,
                length,
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        } == 0
        {
            return Err(error("apply its required process policy"));
        }
    }
    let mut start: STARTUPINFOEXW = unsafe { std::mem::zeroed() };
    start.StartupInfo.cb = std::mem::size_of_val(&start) as u32;
    start.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
    start.StartupInfo.hStdInput = handles[0];
    start.StartupInfo.hStdOutput = handles[1];
    start.StartupInfo.hStdError = handles[2];
    start.StartupInfo.lpDesktop = launch
        .desktop
        .map_or(std::ptr::null_mut(), |value| value.as_ptr().cast_mut());
    start.lpAttributeList = list;
    let mut command = wide(format!(
        "{} {} {}",
        crate::protocol::windows_quote(&launch.executable.to_string_lossy()),
        launch.mode,
        crate::protocol::windows_quote(launch.metadata)
    ));
    let mut environment = Vec::new();
    for name in [
        "APPDATA",
        "LOCALAPPDATA",
        "OMP_NUM_THREADS",
        "OMP_THREAD_LIMIT",
        "SystemDrive",
        "SystemRoot",
        "TEMP",
        "TMP",
        "USERPROFILE",
        "WINDIR",
    ] {
        let value = if name.starts_with("OMP_") {
            Some(std::ffi::OsString::from("1"))
        } else {
            std::env::var_os(name)
        };
        if let Some(value) = value {
            let mut text = std::ffi::OsString::from(name);
            text.push("=");
            text.push(value);
            environment.extend(wide(text));
        }
    }
    environment.push(0);
    let job = job(launch.ocr, if launch.container.is_some() { 1 } else { 2 })?;
    let mut info: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
    // Keep argument storage alive until after the error is captured. A Win32
    // error must be recorded before temporary destruction or diagnostic I/O.
    let executable = wide(launch.executable);
    let runtime = wide(launch.runtime);
    let (created, code) = unsafe {
        let created = CreateProcessW(
            executable.as_ptr(),
            command.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
            EXTENDED_STARTUPINFO_PRESENT
                | CREATE_SUSPENDED
                | DETACHED_PROCESS
                | CREATE_UNICODE_ENVIRONMENT,
            environment.as_ptr().cast(),
            runtime.as_ptr(),
            &start.StartupInfo,
            &mut info,
        );
        (created, if created == 0 { GetLastError() } else { 0 })
    };
    if created == 0 {
        // Inspect only the public prepared runtime, never a document path.
        let image = fs::symlink_metadata(launch.executable);
        let image_present = image.as_ref().is_ok_and(|value| value.is_file());
        let image_bytes = image.as_ref().map(|value| value.len()).unwrap_or(0);
        let directory_present = launch.runtime.is_dir();
        let mode = if launch.container.is_some() {
            "worker"
        } else {
            "launcher"
        };
        return Err(format!(
            "The isolated reader could not create its protected process (Windows error {code}; mode {mode}; prepared image present {image_present}; image bytes {image_bytes}; runtime present {directory_present})."
        ));
    }
    let process = unsafe { OwnedHandle::from_raw_handle(info.hProcess) };
    let thread = unsafe { OwnedHandle::from_raw_handle(info.hThread) };
    if unsafe { AssignProcessToJobObject(job.as_raw_handle(), process.as_raw_handle()) } == 0 {
        unsafe {
            TerminateProcess(process.as_raw_handle(), 1);
            WaitForSingleObject(process.as_raw_handle(), 5000);
        }
        return Err(error("attach limits before execution"));
    }
    Ok(Spawned {
        process,
        thread,
        job,
    })
}
/// Trusted launcher only: accepts public startup metadata, never reads a document.
pub fn broker(encoded: &std::ffi::OsStr) -> Result<u32, String> {
    let encoded = encoded
        .to_str()
        .filter(|s| s.len() <= 24000)
        .ok_or("Invalid reader launcher metadata.")?;
    let metadata: BrokerStart =
        serde_json::from_str(encoded).map_err(|_| "Invalid typed reader launcher metadata.")?;
    let executable =
        std::env::current_exe().map_err(|_| "The reader launcher path is unavailable.")?;
    if executable.parent() != Some(metadata.runtime.as_path())
        || !metadata.runtime.is_absolute()
        || metadata.startup.canary.parent().and_then(Path::parent)
            != Some(metadata.runtime.as_path())
        || !metadata.profile_sid.starts_with("S-1-15-2-")
    {
        return Err("The reader launcher requires its private prepared runtime.".into());
    }
    let mut sid = std::ptr::null_mut();
    if unsafe { ConvertStringSidToSidW(wide(&metadata.profile_sid).as_ptr(), &mut sid) } == 0 {
        return Err(error("read its container identity"));
    }
    let sid_guard = Local(sid);
    crate::protocol::stage(crate::protocol::Stage::Launcher)?;
    let desktop = desktop::PrivateDesktop::new(&metadata.profile_sid)?;
    let mut startup = metadata.startup;
    startup.windows_desktop = Some(crate::protocol::WindowsDesktop {
        station: desktop.name.clone(),
        foreign_station: desktop.original_name.clone(),
    });
    let encoded =
        serde_json::to_string(&startup).map_err(|_| "The worker metadata could not be encoded.")?;
    let kinds = [
        windows_sys::Win32::System::Console::STD_INPUT_HANDLE,
        windows_sys::Win32::System::Console::STD_OUTPUT_HANDLE,
        windows_sys::Win32::System::Console::STD_ERROR_HANDLE,
    ];
    let mut handles = [std::ptr::null_mut(); 3];
    for (index, kind) in kinds.iter().enumerate() {
        handles[index] = unsafe { windows_sys::Win32::System::Console::GetStdHandle(*kind) };
        if handles[index].is_null()
            || handles[index] == INVALID_HANDLE_VALUE
            || unsafe {
                SetHandleInformation(handles[index], HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT)
            } == 0
        {
            return Err(error("prepare its inherited pipe handles"));
        }
    }
    let desktop_path = wide(format!("{}\\Reader", desktop.name));
    let child = suspended(Launch {
        executable: &executable,
        runtime: &metadata.runtime,
        mode: "--worker",
        metadata: &encoded,
        handles,
        container: Some(sid_guard.0),
        desktop: Some(&desktop_path),
        ocr: startup.settings.is_some(),
    })?;
    // Close all launcher copies BEFORE the lowbox runs or can send readiness.
    // The launcher never reads the public bootstrap or any document frame.
    for (index, kind) in kinds.iter().enumerate() {
        if unsafe { windows_sys::Win32::System::Console::SetStdHandle(*kind, std::ptr::null_mut()) }
            == 0
            || unsafe { CloseHandle(handles[index]) } == 0
        {
            return Err(error("close its document pipe copies"));
        }
    }
    resume(&child)?;
    if unsafe { WaitForSingleObject(child.process.as_raw_handle(), INFINITE) } != WAIT_OBJECT_0 {
        return Err(error("wait for the confined worker"));
    }
    let mut code = 1;
    if unsafe { GetExitCodeProcess(child.process.as_raw_handle(), &mut code) } == 0 {
        return Err(error("read the confined worker exit status"));
    }
    drop(child);
    drop(desktop);
    Ok(code)
}
struct WindowsControl {
    process: OwnedHandle,
    job: OwnedHandle,
    _profile: Profile,
}
impl Control for WindowsControl {
    fn status(&mut self) -> Result<Option<bool>, String> {
        let wait = unsafe { WaitForSingleObject(self.process.as_raw_handle(), 0) };
        if wait == WAIT_TIMEOUT {
            return Ok(None);
        }
        if wait != WAIT_OBJECT_0 {
            return Err(error("monitor its worker"));
        }
        let mut code = 1;
        if unsafe { GetExitCodeProcess(self.process.as_raw_handle(), &mut code) } == 0 {
            return Err(error("read its exit status"));
        }
        if code != 0 {
            return Err(format!(
                "The reader exited with Windows status 0x{code:08X}."
            ));
        }
        Ok(Some(true))
    }
    fn stop(&mut self) {
        if self.status().ok().flatten().is_none() {
            unsafe {
                TerminateJobObject(self.job.as_raw_handle(), 1);
            }
        }
        unsafe {
            WaitForSingleObject(self.process.as_raw_handle(), 5000);
        }
    }
}
impl Drop for WindowsControl {
    fn drop(&mut self) {
        self.stop();
    }
}
fn pipe() -> Result<(fs::File, fs::File), String> {
    complyph_paths::private_pipe()
        .map_err(|error| format!("The protected local pipe could not be created: {error}"))
}

fn job(ocr: bool, process_limit: u32) -> Result<OwnedHandle, String> {
    let raw = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
    if raw.is_null() {
        return Err(error("create its process limits"));
    }
    let handle = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        | JOB_OBJECT_LIMIT_ACTIVE_PROCESS
        | JOB_OBJECT_LIMIT_PROCESS_MEMORY
        | JOB_OBJECT_LIMIT_PROCESS_TIME;
    limits.BasicLimitInformation.ActiveProcessLimit = process_limit;
    limits.BasicLimitInformation.PerProcessUserTimeLimit = (if ocr { 90 } else { 12 }) * 10_000_000;
    limits.ProcessMemoryLimit = 512 * 1024 * 1024;
    if unsafe {
        SetInformationJobObject(
            raw,
            JobObjectExtendedLimitInformation,
            (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            std::mem::size_of_val(&limits) as u32,
        )
    } == 0
    {
        return Err(error("configure its process limits"));
    }
    Ok(handle)
}

pub fn require_isolation() -> Result<(), String> {
    let token = token()?;
    // Class 46 is not a supported GetTokenInformation query on current Windows.
    // Mandatory LPAC creation attributes plus the AAP-only access probe enforce LPAC.
    let mut value = 0u32;
    let mut size = 0;
    if unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenIsAppContainer,
            (&mut value as *mut u32).cast(),
            4,
            &mut size,
        )
    } == 0
        || value != 1
    {
        return Err(
            "The document reader requires Windows AppContainer before receiving input.".into(),
        );
    }
    let mut needed = 0;
    unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenCapabilities,
            std::ptr::null_mut(),
            0,
            &mut needed,
        );
    }
    if !(4..=65536).contains(&needed) {
        return Err("The reader capabilities could not be verified.".into());
    }
    let mut buffer = vec![0u64; (needed as usize).div_ceil(8)];
    if unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenCapabilities,
            buffer.as_mut_ptr().cast(),
            needed,
            &mut needed,
        )
    } == 0
    {
        return Err(error("verify zero capabilities"));
    }
    let count = unsafe { *buffer.as_ptr().cast::<u32>() };
    if count != 0 {
        return Err("The document reader refuses network or other capabilities.".into());
    }
    // Suppress OS crash dialogs for this bounded worker only.
    unsafe {
        windows_sys::Win32::System::Diagnostics::Debug::SetErrorMode(0x0001 | 0x0002 | 0x8000);
    }
    Ok(())
}

/// The same directory permits this container's code access, while an AAP-only
/// protected file must be denied. An ordinary AppContainer would receive that grant.
pub fn all_packages_grant_denied(private_canary: &Path) -> bool {
    let Some(runtime) = private_canary.parent().and_then(Path::parent) else {
        return false;
    };
    fs::File::open(runtime.join("complyph-reader.exe")).is_ok()
        && fs::File::open(runtime.join("all-packages-only.txt"))
            .is_err_and(|error| error.kind() == std::io::ErrorKind::PermissionDenied)
}

pub fn private_desktop_verified(expected: Option<&crate::protocol::WindowsDesktop>) -> bool {
    desktop::verified(expected)
}

pub fn network_denials(tcp: u16, udp: u16) -> Result<(bool, bool, &'static str), String> {
    network::denied(tcp, udp)
}
