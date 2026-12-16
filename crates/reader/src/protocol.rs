//! Bounded local framing. A validated readiness frame must precede any document.
use complyph_extract::{Format, MAX_INPUT_BYTES, MAX_REPORT_BYTES, OcrSettings, Report};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    io::{Read, Write},
    path::PathBuf,
};
pub const PROFILE: &str = "document-reader-isolation-v1";
pub const MAX_READY: usize = 8192;
pub const BROKER_BYTE: u8 = 0xc7;
pub const MAX_REPLY: usize = MAX_REPORT_BYTES as usize + 64 * 1024;
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Startup {
    pub format: Format,
    pub settings: Option<OcrSettings>,
    pub probe: bool,
    pub canary: PathBuf,
    pub tcp_port: u16,
    pub udp_port: u16,
    #[serde(default)]
    pub windows_desktop: Option<WindowsDesktop>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindowsDesktop {
    pub station: String,
    pub desktop: String,
    pub shared_station: bool,
    pub foreign_station: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ready {
    pub profile: String,
    pub version: String,
    pub mechanism: String,
    pub private_read_denied: bool,
    pub private_write_denied: bool,
    pub file_creation_denied: bool,
    pub tcp_denied: bool,
    pub udp_denied: bool,
    pub network_probe: String,
    pub child_process_denied: bool,
    pub ocr_prepared: bool,
    pub additional_landlock: bool,
    pub parent_impersonation_denied: bool,
    pub lpac_all_packages_denied: bool,
    pub private_desktop_verified: bool,
}
impl Ready {
    pub fn valid(&self, ocr: bool) -> bool {
        self.profile == PROFILE
            && self.version == env!("CARGO_PKG_VERSION")
            && self.mechanism
                == if cfg!(windows) {
                    "windows_lpac_no_capabilities"
                } else {
                    "linux_seccomp_offline"
                }
            && self.private_desktop_verified
            && self.lpac_all_packages_denied
            && if cfg!(windows) {
                matches!(
                    self.network_probe.as_str(),
                    "windows_socket_permission_denied" | "windows_winsock_unavailable"
                )
            } else {
                self.network_probe == "seccomp_socket_denied"
            }
            && self.parent_impersonation_denied
            && self.private_read_denied
            && self.private_write_denied
            && self.file_creation_denied
            && self.tcp_denied
            && self.udp_denied
            && self.child_process_denied
            && self.ocr_prepared == ocr
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum Stage {
    Launcher = 1,
    Token,
    Preparation,
    Confinement,
    Filesystem,
    Tcp,
    Udp,
    ChildProcess,
    PackageAccess,
    Desktop,
    PipeIdentity,
}
pub fn stage(stage: Stage) -> Result<(), String> {
    write_json(
        &Handshake::Stage { stage },
        MAX_READY,
        std::io::stdout().lock(),
    )
}
pub fn stage_label(value: u8) -> &'static str {
    match value {
        1 => "trusted launcher",
        2 => "security token",
        3 => "public OCR preparation",
        4 => "OS confinement",
        5 => "filesystem checks",
        6 => "TCP denial",
        7 => "UDP denial",
        8 => "child-process denial",
        9 => "LPAC access control",
        10 => "private desktop",
        11 => "pipe identity",
        _ => "startup",
    }
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Handshake {
    Stage { stage: Stage },
    Ready { proof: Ready },
    Failed { message: String },
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Reply {
    Read {
        report: Box<Report>,
    },
    Probe {
        proof: Ready,
        files_tested: usize,
        all_files_denied: bool,
    },
    Failed {
        message: String,
    },
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Probe {
    pub files: Vec<PathBuf>,
}
pub fn write_json(
    value: &impl Serialize,
    max: usize,
    mut writer: impl Write,
) -> Result<(), String> {
    let bytes = serde_json::to_vec(value).map_err(|_| "The reader result could not be encoded.")?;
    write_bytes(&bytes, max, &mut writer)?;
    writer
        .flush()
        .map_err(|_| "The local reader pipe closed.".to_string())
}
pub fn write_bytes(bytes: &[u8], max: usize, mut writer: impl Write) -> Result<(), String> {
    if bytes.len() > max {
        return Err("The local reader input/output limit was exceeded.".into());
    }
    writer
        .write_all(&(bytes.len() as u32).to_le_bytes())
        .and_then(|_| writer.write_all(bytes))
        .map_err(|_| "The local reader pipe closed.".into())
}
pub fn read_bytes(max: usize, mut reader: impl Read) -> Result<Vec<u8>, String> {
    let mut header = [0; 4];
    reader
        .read_exact(&mut header)
        .map_err(|_| "The local reader frame was incomplete.")?;
    let length = u32::from_le_bytes(header) as usize;
    if length > max {
        return Err("The local reader frame exceeded its size limit.".into());
    }
    let mut bytes = vec![0; length];
    reader
        .read_exact(&mut bytes)
        .map_err(|_| "The local reader frame was incomplete.")?;
    Ok(bytes)
}
pub fn read_json<T: DeserializeOwned>(max: usize, reader: impl Read) -> Result<T, String> {
    serde_json::from_slice(&read_bytes(max, reader)?)
        .map_err(|_| "The local reader returned an invalid typed frame.".into())
}
pub const MAX_INPUT: usize = MAX_INPUT_BYTES;

#[cfg(any(windows, test))]
pub(crate) fn windows_quote(value: &str) -> String {
    let mut out = String::from("\"");
    let mut slashes = 0;
    for c in value.chars() {
        if c == '\\' {
            slashes += 1;
            continue;
        }
        if c == '\"' {
            out.push_str(&"\\".repeat(slashes * 2 + 1));
            out.push(c);
        } else {
            out.push_str(&"\\".repeat(slashes));
            out.push(c);
        }
        slashes = 0;
    }
    out.push_str(&"\\".repeat(slashes * 2));
    out.push('\"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frames_reject_oversize_truncation_and_unknown_fields_before_allocating_payload() {
        assert!(read_bytes(1024, &u32::MAX.to_le_bytes()[..]).is_err());
        assert!(read_bytes(1024, &[4, 0, 0, 0, 1][..]).is_err());
        let mut bytes = Vec::new();
        write_json(
            &serde_json::json!({"files":[],"document_text":"SYNTHETIC UNAPPROVED"}),
            1024,
            &mut bytes,
        )
        .unwrap();
        assert!(read_json::<Probe>(1024, &bytes[..]).is_err());
    }
    #[test]
    fn windows_arguments_quote_spaces_quotes_and_trailing_backslashes() {
        assert_eq!(windows_quote(""), "\"\"");
        assert_eq!(
            windows_quote("C:\\Fictional Folder\\"),
            "\"C:\\Fictional Folder\\\\\""
        );
        assert_eq!(
            windows_quote("{\"probe\":true}"),
            "\"{\\\"probe\\\":true}\""
        );
    }
}
