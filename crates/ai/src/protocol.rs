use crate::{
    auth::{Credentials, Exchange},
    review::WireRequest,
    stream::RemoteError,
};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
/// The desktop and isolated helper must agree, even with an existing connection.
pub const LIVE_REVIEW_ENABLED: bool = false;
pub const PREVIEW_NOTICE: &str =
    "Live AI review is unavailable. Sign-in and sending are disabled. Offline checks still work.";

pub const MAX_REQUEST_BYTES: usize = 1024 * 1024;
pub const MAX_WIRE_BYTES: usize = 2 * 1024 * 1024 + 8196;
pub const WORKER_SECONDS: u64 = 130;
#[cfg(windows)]
pub const PROFILE_NAME: &str = "ComplyPH.AIReview";
#[cfg(windows)]
pub const DIRECTORY_PREFIX: &str = "ComplyPH-AI-network";
#[cfg(windows)]
pub const EXECUTABLE_NAME: &str = "ComplyPH-AI-network.exe";
#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Probe {
        files: Vec<std::path::PathBuf>,
    },
    Exchange {
        exchange: Exchange,
    },
    Refresh {
        credentials: Credentials,
    },
    Models {
        access_token: String,
    },
    Infer {
        access_token: String,
        request: WireRequest,
        approved_sha256: String,
    },
    Revoke {
        client_id: String,
        refresh_token: String,
    },
}
#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Reply {
    Data,
    Failed {
        message: String,
    },
    ApiError {
        error: RemoteError,
    },
    Probe {
        app_container: bool,
        isolation: String,
        all_files_denied: bool,
        files_tested: usize,
    },
}
pub fn read_request() -> Result<Request, String> {
    let mut bytes = vec![];
    std::io::stdin()
        .lock()
        .take(MAX_REQUEST_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "The AI transport input could not be read.")?;
    if bytes.len() > MAX_REQUEST_BYTES {
        return Err("The AI request exceeded its local limit.".into());
    }
    decode_request(&bytes)
}

fn decode_request(bytes: &[u8]) -> Result<Request, String> {
    let request = serde_json::from_slice(bytes)
        .map_err(|_| "The AI transport request is invalid or contains unsupported fields.")?;
    // Keep the isolation diagnostic and explicit sign-out of old accounts available.
    if LIVE_REVIEW_ENABLED || matches!(request, Request::Probe { .. } | Request::Revoke { .. }) {
        Ok(request)
    } else {
        Err(PREVIEW_NOTICE.into())
    }
}
pub fn encode(reply: &Reply, body: &[u8], mut output: impl Write) -> Result<(), String> {
    let header =
        serde_json::to_vec(reply).map_err(|_| "The AI transport result could not be encoded.")?;
    if header.len() > 8192 || body.len() > 2 * 1024 * 1024 {
        return Err("The AI transport output exceeded its bound.".into());
    }
    output
        .write_all(&(header.len() as u32).to_le_bytes())
        .and_then(|_| output.write_all(&header))
        .and_then(|_| output.write_all(body))
        .map_err(|_| "The AI transport result could not be written.".into())
}
pub fn decode(bytes: &[u8]) -> Result<(Reply, Vec<u8>), String> {
    if bytes.len() < 4 || bytes.len() > MAX_WIRE_BYTES {
        return Err("The AI transport output size is invalid.".into());
    }
    let n = u32::from_le_bytes(bytes[..4].try_into().expect("four bytes")) as usize;
    if n > 8192 || n + 4 > bytes.len() {
        return Err("The AI transport header is invalid.".into());
    }
    let reply: Reply = serde_json::from_slice(&bytes[4..4 + n])
        .map_err(|_| "The AI transport result is invalid.")?;
    let body = bytes[4 + n..].to_vec();
    if !matches!(reply, Reply::Data) && !body.is_empty() {
        return Err("Unexpected AI transport bytes.".into());
    }
    Ok((reply, body))
}

#[cfg(test)]
mod preview_tests {
    use super::*;

    #[test]
    fn preview_refuses_live_requests_but_preserves_probe_and_revocation() {
        let model = br#"{"type":"models","access_token":"synthetic"}"#;
        assert_eq!(decode_request(model).err().as_deref(), Some(PREVIEW_NOTICE));
        assert!(decode_request(br#"{"type":"probe","files":["fixture"]}"#).is_ok());
        assert!(
            decode_request(br#"{"type":"revoke","client_id":"fixture","refresh_token":"fixture"}"#)
                .is_ok()
        );
    }
}
