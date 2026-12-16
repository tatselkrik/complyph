//! Private desktop per read. Never modify an existing station or desktop ACL.
use super::*;
use windows_sys::Win32::{
    Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom},
    System::{StationsAndDesktops::*, WindowsProgramming::PUBLIC_OBJECT_BASIC_INFORMATION},
    UI::WindowsAndMessaging::{
        CWF_CREATE_ONLY, WINSTA_ACCESSCLIPBOARD, WINSTA_ACCESSGLOBALATOMS, WINSTA_CREATEDESKTOP,
        WINSTA_ENUMDESKTOPS, WINSTA_ENUMERATE, WINSTA_EXITWINDOWS, WINSTA_READATTRIBUTES,
        WINSTA_READSCREEN, WINSTA_WRITEATTRIBUTES, WSF_VISIBLE,
    },
};

const STATION_FULL: u32 = 0x000f037f;
const READ_CONTROL: u32 = 0x20000;
const SHARED_LAUNCHER_ACCESS: u32 =
    READ_CONTROL | (WINSTA_CREATEDESKTOP | WINSTA_READATTRIBUTES) as u32;

fn desktop_name() -> Result<String, String> {
    // CreateDesktop can open an existing object by name. Use a separate,
    // unpredictable name even if another launcher runs at the same time.
    let mut nonce = [0u8; 16];
    if unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            nonce.as_mut_ptr(),
            nonce.len() as u32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    } != 0
    {
        return Err("The private desktop name could not be generated.".into());
    }
    Ok(format!("Reader.{:032x}", u128::from_le_bytes(nonce)))
}

fn trusted_owner(station: HWINSTA, user: &str) -> bool {
    let mut owner = std::ptr::null_mut();
    let mut descriptor = std::ptr::null_mut();
    // The returned SID points into the descriptor. Keep it alive during comparison.
    if unsafe {
        GetSecurityInfo(
            station,
            SE_WINDOW_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut descriptor,
        )
    } != ERROR_SUCCESS
    {
        return false;
    }
    let _guard = Local(descriptor);
    if owner.is_null() {
        return false;
    }
    (unsafe {
        IsWellKnownSid(owner, WinLocalSystemSid) != 0
            || IsWellKnownSid(owner, WinBuiltinAdministratorsSid) != 0
    }) || text_sid(owner).as_deref() == Ok(user)
}

fn acquire_station(
    name: &[u16],
    attributes: &SECURITY_ATTRIBUTES,
) -> Result<(HWINSTA, bool), String> {
    // Non-admin callers may only use the OS-generated name for their logon session.
    let named =
        unsafe { CreateWindowStationW(name.as_ptr(), CWF_CREATE_ONLY, STATION_FULL, attributes) };
    if !named.is_null() {
        return Ok((named, false));
    }
    if unsafe { GetLastError() } != ERROR_ACCESS_DENIED {
        return Err(error("create its named window station"));
    }
    acquire_logon_station(attributes)
}

fn acquire_logon_station(attributes: &SECURITY_ATTRIBUTES) -> Result<(HWINSTA, bool), String> {
    let generated = unsafe {
        CreateWindowStationW(std::ptr::null(), CWF_CREATE_ONLY, STATION_FULL, attributes)
    };
    if !generated.is_null() {
        return Ok((generated, false));
    }
    if unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
        return Err(error("create its logon window station"));
    }
    // Only this exact collision permits sharing. Windows chooses the station,
    // and ignores the creation descriptor if it exists. Never edit its ACL.
    let shared =
        unsafe { CreateWindowStationW(std::ptr::null(), 0, SHARED_LAUNCHER_ACCESS, attributes) };
    if shared.is_null() {
        return Err(error("access the noninteractive logon station"));
    }
    Ok((shared, true))
}

pub(super) struct PrivateDesktop {
    pub name: String,
    pub original_name: String,
    pub desktop_name: String,
    pub shared: bool,
    original: HWINSTA,
    station: HWINSTA,
    desktop: HDESK,
}
fn object_name(object: HANDLE) -> Result<String, String> {
    let mut needed = 0;
    unsafe {
        GetUserObjectInformationW(object, UOI_NAME, std::ptr::null_mut(), 0, &mut needed);
    }
    if !(2..=2048).contains(&needed) {
        return Err("The reader desktop name is unavailable.".into());
    }
    let mut value = vec![0u16; (needed as usize).div_ceil(2)];
    if unsafe {
        GetUserObjectInformationW(
            object,
            UOI_NAME,
            value.as_mut_ptr().cast(),
            needed,
            &mut needed,
        )
    } == 0
    {
        return Err(error("read its desktop name"));
    }
    let end = value
        .iter()
        .position(|v| *v == 0)
        .ok_or("The reader desktop name was invalid.")?;
    String::from_utf16(&value[..end]).map_err(|_| "The reader desktop name was invalid.".into())
}
pub(super) fn current_path() -> Result<Vec<u16>, String> {
    let station = object_name(unsafe { GetProcessWindowStation() })?;
    let desktop = object_name(unsafe { GetThreadDesktop(GetCurrentThreadId()) })?;
    Ok(wide(format!("{station}\\{desktop}")))
}
impl PrivateDesktop {
    pub fn new(sid: &str) -> Result<Self, String> {
        let original = unsafe { GetProcessWindowStation() };
        if original.is_null() {
            return Err(error("locate its launcher station"));
        }
        let original_name = object_name(original)?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| "The reader clock is unavailable.")?
            .as_nanos();
        let name = format!("ComplyPH.Reader.{}.{stamp}", std::process::id());
        let user = owner_sid()?;
        let policy = wide(format!(
            "O:{user}D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;{user})(A;;GA;;;{sid})S:(ML;;NW;;;LW)"
        ));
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
            return Err(error("prepare its private desktop policy"));
        }
        let descriptor = Local(descriptor);
        let attributes = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            bInheritHandle: 0,
        };
        let desktop_name = desktop_name()?;
        let (station, shared) = acquire_station(&wide(&name), &attributes)?;
        let name = match object_name(station) {
            Ok(name)
                if !name.eq_ignore_ascii_case(&original_name)
                    && noninteractive(station)
                    && (!shared || trusted_owner(station, &user)) =>
            {
                name
            }
            _ => {
                unsafe {
                    CloseWindowStation(station);
                }
                return Err(
                    "The launcher requires a separate trusted noninteractive station.".into(),
                );
            }
        };
        if unsafe { SetProcessWindowStation(station) } == 0 {
            let message = error("select its noninteractive launcher station");
            unsafe {
                CloseWindowStation(station);
            }
            return Err(message);
        }
        let mut result = Self {
            name,
            original_name,
            shared,
            desktop_name,
            original,
            station,
            desktop: std::ptr::null_mut(),
        };
        let desktop = wide(&result.desktop_name);
        result.desktop = unsafe {
            CreateDesktopW(
                desktop.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                0,
                0x000f01ff,
                &attributes,
            )
        };
        if result.desktop.is_null() {
            return Err(error("create its private desktop"));
        }
        Ok(result)
    }
}
impl Drop for PrivateDesktop {
    fn drop(&mut self) {
        unsafe {
            SetProcessWindowStation(self.original);
            if !self.desktop.is_null() {
                CloseDesktop(self.desktop);
            }
            CloseWindowStation(self.station);
        }
    }
}
pub(super) fn verified(expected: Option<&crate::protocol::WindowsDesktop>) -> bool {
    let Some(expected) = expected else {
        return false;
    };
    let station = unsafe { GetProcessWindowStation() };
    let desktop = unsafe { GetThreadDesktop(GetCurrentThreadId()) };
    if station.is_null()
        || desktop.is_null()
        || object_name(station).as_deref() != Ok(expected.station.as_str())
        || object_name(desktop).as_deref() != Ok(expected.desktop.as_str())
    {
        return false;
    }
    if !noninteractive(station)
        || expected
            .station
            .eq_ignore_ascii_case(&expected.foreign_station)
    {
        return false;
    }
    if expected.shared_station
        && !(restricted_job()
            && bounded_station_handle(station)
            && access_denied(
                &expected.station,
                &[
                    WINSTA_READSCREEN as u32,
                    WINSTA_ACCESSCLIPBOARD as u32,
                    WINSTA_CREATEDESKTOP as u32,
                    WINSTA_WRITEATTRIBUTES as u32,
                    WINSTA_ACCESSGLOBALATOMS as u32,
                    WINSTA_EXITWINDOWS as u32,
                    0x10000,
                    0x40000,
                    0x80000, // DELETE, WRITE_DAC, WRITE_OWNER
                ],
            ))
    {
        return false;
    }
    access_denied(
        &expected.foreign_station,
        &[WINSTA_READSCREEN as u32, WINSTA_ACCESSCLIPBOARD as u32],
    )
}

// A combined access request can be denied while a single right is granted.
fn access_denied(name: &str, rights: &[u32]) -> bool {
    let name = wide(name);
    rights.iter().all(|&access| {
        let handle = unsafe { OpenWindowStationW(name.as_ptr(), 0, access) };
        if !handle.is_null() {
            unsafe {
                CloseWindowStation(handle);
            }
            return false;
        }
        unsafe { GetLastError() == ERROR_ACCESS_DENIED }
    })
}

// Reopening by name does not test the handle Windows assigned at startup.
// Disallow station modification and security management on that handle too.
// The job isolates global atoms and blocks clipboard access, foreign UI
// handles and desktop switching even if the initial handle includes UI rights.
const WORKER_STATION_RIGHTS: u32 = READ_CONTROL
    | (WINSTA_ENUMDESKTOPS
        | WINSTA_ENUMERATE
        | WINSTA_READATTRIBUTES
        | WINSTA_ACCESSCLIPBOARD
        | WINSTA_ACCESSGLOBALATOMS
        | WINSTA_READSCREEN) as u32;

fn bounded_station_handle(station: HWINSTA) -> bool {
    type QueryObject =
        unsafe extern "system" fn(HANDLE, i32, *mut std::ffi::c_void, u32, *mut u32) -> i32;
    // Resolve the documented NtQueryObject ABI dynamically from System32.
    // Fail closed if the API or ObjectBasicInformation layout is unavailable.
    let Ok(ntdll) =
        (unsafe { libloading::os::windows::Library::load_with_flags("ntdll.dll", 0x800) })
    else {
        return false;
    };
    let Ok(query) = (unsafe { ntdll.get::<QueryObject>(b"NtQueryObject\0") }) else {
        return false;
    };
    let mut info = PUBLIC_OBJECT_BASIC_INFORMATION::default();
    let size = std::mem::size_of_val(&info) as u32;
    let mut received = 0;
    let status = unsafe {
        query(
            station,
            0,
            (&mut info as *mut PUBLIC_OBJECT_BASIC_INFORMATION).cast(),
            size,
            &mut received,
        )
    };
    status == 0 && received == size && info.GrantedAccess & !WORKER_STATION_RIGHTS == 0
}

fn noninteractive(station: HWINSTA) -> bool {
    let mut flags: USEROBJECTFLAGS = unsafe { std::mem::zeroed() };
    let mut needed = 0;
    let ok = unsafe {
        GetUserObjectInformationW(
            station,
            UOI_FLAGS,
            (&mut flags as *mut USEROBJECTFLAGS).cast(),
            std::mem::size_of_val(&flags) as u32,
            &mut needed,
        )
    };
    ok != 0 && flags.dwFlags & WSF_VISIBLE as u32 == 0
}

const READER_UI_LIMITS: u32 = JOB_OBJECT_UILIMIT_DESKTOP
    | JOB_OBJECT_UILIMIT_DISPLAYSETTINGS
    | JOB_OBJECT_UILIMIT_EXITWINDOWS
    | JOB_OBJECT_UILIMIT_GLOBALATOMS
    | JOB_OBJECT_UILIMIT_HANDLES
    | JOB_OBJECT_UILIMIT_READCLIPBOARD
    | JOB_OBJECT_UILIMIT_SYSTEMPARAMETERS
    | JOB_OBJECT_UILIMIT_WRITECLIPBOARD;

pub(super) fn restrict_job(job: HANDLE) -> Result<(), String> {
    let limits = JOBOBJECT_BASIC_UI_RESTRICTIONS {
        UIRestrictionsClass: READER_UI_LIMITS,
    };
    if unsafe {
        SetInformationJobObject(
            job,
            JobObjectBasicUIRestrictions,
            (&limits as *const JOBOBJECT_BASIC_UI_RESTRICTIONS).cast(),
            std::mem::size_of_val(&limits) as u32,
        )
    } == 0
    {
        return Err(error("enforce private desktop UI restrictions"));
    }
    Ok(())
}

fn restricted_job() -> bool {
    let mut limits = JOBOBJECT_BASIC_UI_RESTRICTIONS::default();
    let mut size = 0;
    unsafe {
        QueryInformationJobObject(
            std::ptr::null_mut(),
            JobObjectBasicUIRestrictions,
            (&mut limits as *mut JOBOBJECT_BASIC_UI_RESTRICTIONS).cast(),
            std::mem::size_of_val(&limits) as u32,
            &mut size,
        ) != 0
            && size == std::mem::size_of_val(&limits) as u32
            && limits.UIRestrictionsClass == READER_UI_LIMITS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn occupied_logon_station_uses_limited_access_and_unique_desktop_names() {
        // Exercise the standard-user path even on a runner allowed to create
        // arbitrary named stations. Never switch this test process's desktop.
        let user = owner_sid().unwrap();
        let policy = wide(format!(
            "O:{user}D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;{user})"
        ));
        let mut descriptor = std::ptr::null_mut();
        assert_ne!(
            unsafe {
                ConvertStringSecurityDescriptorToSecurityDescriptorW(
                    policy.as_ptr(),
                    1,
                    &mut descriptor,
                    std::ptr::null_mut(),
                )
            },
            0
        );
        let descriptor = Local(descriptor);
        let attributes = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            bInheritHandle: 0,
        };
        struct Held(HWINSTA);
        impl Drop for Held {
            fn drop(&mut self) {
                unsafe {
                    CloseWindowStation(self.0);
                }
            }
        }
        let first = Held(acquire_logon_station(&attributes).unwrap().0);
        let (handle, shared) = acquire_logon_station(&attributes).unwrap();
        let second = Held(handle);
        assert!(shared);
        assert_eq!(
            object_name(first.0).unwrap(),
            object_name(second.0).unwrap()
        );
        assert!(noninteractive(second.0));
        assert!(trusted_owner(second.0, &user));
        // The broker can create a desktop. Its handle must fail the worker check.
        assert!(!bounded_station_handle(second.0));
        assert_ne!(desktop_name().unwrap(), desktop_name().unwrap());
    }
}
