//! Per-read noninteractive window station; never changes the desktop application's UI ACLs.
use super::*;
use windows_sys::Win32::System::StationsAndDesktops::*;
pub(super) struct PrivateDesktop {
    pub name: String,
    pub original_name: String,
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
        let mut station =
            unsafe { CreateWindowStationW(wide(&name).as_ptr(), 1, 0x000f037f, &attributes) };
        if station.is_null() && unsafe { GetLastError() } == ERROR_ACCESS_DENIED {
            // Standard users may request a system-generated name. CREATE_ONLY
            // rejects any existing station, so an ordinary UI is never reused.
            station = unsafe { CreateWindowStationW(std::ptr::null(), 1, 0x000f037f, &attributes) };
        }
        if station.is_null() {
            return Err(error("create a fresh noninteractive window station"));
        }
        let name = match object_name(station) {
            Ok(name) if name != original_name => name,
            _ => {
                unsafe {
                    CloseWindowStation(station);
                }
                return Err("The launcher requires a fresh private window station.".into());
            }
        };
        if unsafe { SetProcessWindowStation(station) } == 0 {
            unsafe {
                CloseWindowStation(station);
            }
            return Err(error("select its private launcher station"));
        }
        let mut result = Self {
            name,
            original_name,
            original,
            station,
            desktop: std::ptr::null_mut(),
        };
        result.desktop = unsafe {
            CreateDesktopW(
                wide("Reader").as_ptr(),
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
        || object_name(desktop).as_deref() != Ok("Reader")
    {
        return false;
    }
    let mut flags: USEROBJECTFLAGS = unsafe { std::mem::zeroed() };
    let mut needed = 0;
    if unsafe {
        GetUserObjectInformationW(
            station,
            UOI_FLAGS,
            (&mut flags as *mut USEROBJECTFLAGS).cast(),
            std::mem::size_of_val(&flags) as u32,
            &mut needed,
        )
    } == 0
        || flags.dwFlags & 1 != 0
    {
        return false;
    }
    // Test clipboard and screen rights separately; a combined access mask is insufficient.
    for access in [0x00000200, 0x00000004] {
        let other =
            unsafe { OpenWindowStationW(wide(&expected.foreign_station).as_ptr(), 0, access) };
        if !other.is_null() {
            unsafe {
                CloseWindowStation(other);
            }
            return false;
        }
        if unsafe { GetLastError() } != ERROR_ACCESS_DENIED {
            return false;
        }
    }
    true
}
