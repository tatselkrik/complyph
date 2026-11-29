//! Shared OS confinement with a separate AI container identity and limits.
#[cfg(windows)]
#[path = "../../updater/src/sandbox/windows.rs"]
mod windows;
#[cfg(windows)]
pub use windows::Launcher;
#[cfg(target_os = "linux")]
#[path = "../../updater/src/sandbox/linux.rs"]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::{Launcher, enter_isolation};
#[cfg(not(any(windows, target_os = "linux")))]
pub struct Launcher;
#[cfg(not(any(windows, target_os = "linux")))]
impl Launcher {
    pub fn new() -> Result<Self, String> {
        Err("AI review requires Windows AppContainer or supported Linux confinement.".into())
    }
    pub fn run(
        &self,
        _: &crate::protocol::Request,
    ) -> Result<(crate::protocol::Reply, Vec<u8>), String> {
        Err("The isolated AI transport is unavailable.".into())
    }
}
pub fn require_isolation() -> Result<(), String> {
    #[cfg(windows)]
    {
        windows::require_isolation()
    }
    #[cfg(target_os = "linux")]
    {
        linux::require_isolation()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Err("An isolated AI transport is required before networking.".into())
    }
}
