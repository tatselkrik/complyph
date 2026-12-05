//! Explicit-action transport broker. Only an approved request enters the worker pipe.
use complyph_ai::{
    auth::{Credentials, Pending},
    credentials::{Lease, Model, State, Store},
    protocol::{self, Reply, Request},
    review::WireRequest,
    stream::{Completed, RemoteError},
};
use serde::de::DeserializeOwned;
use std::{
    io::{Read, Write},
    net::TcpListener,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

pub enum Failure {
    Local(String),
    Remote(RemoteError),
}
impl Failure {
    pub fn message(&self) -> String {
        match self {
            Self::Local(s) => s.clone(),
            Self::Remote(e) => e.message(),
        }
    }
    fn terminal_auth(&self) -> bool {
        matches!(self,Self::Remote(e) if e.status==Some(401) || matches!(e.code.as_str(),"invalid_grant"|"invalid_client"|"token_revoked"|"refresh_token_reused"|"invalid_refresh_token"|"refresh_token_expired"|"refresh_token_invalidated"))
    }
}
impl From<String> for Failure {
    fn from(s: String) -> Self {
        Self::Local(s)
    }
}
impl From<&str> for Failure {
    fn from(s: &str) -> Self {
        Self::Local(s.into())
    }
}

pub fn exchange<T: DeserializeOwned>(request: &Request, cancel: &AtomicBool) -> Result<T, Failure> {
    let body = worker(request, cancel)?;
    serde_json::from_slice(&body)
        .map_err(|_| Failure::from("The AI worker returned an invalid typed result."))
}
fn worker(request: &Request, cancel: &AtomicBool) -> Result<Vec<u8>, Failure> {
    if cancel.load(Ordering::Relaxed) {
        return Err("The action was cancelled.".into());
    }
    let bytes = serde_json::to_vec(request).map_err(|_| "The AI request could not be encoded.")?;
    if bytes.len() > protocol::MAX_REQUEST_BYTES {
        return Err("The AI request exceeds its transport limit.".into());
    }
    let name = if cfg!(windows) {
        "complyph-ai-network.exe"
    } else {
        "complyph-ai-network"
    };
    let executable = std::env::current_exe()
        .map_err(|_| "The AI worker could not be located.")?
        .with_file_name(name);
    #[cfg(debug_assertions)]
    let executable = if executable.is_file() {
        executable
    } else {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/debug")
            .join(name)
    };
    let executable = complyph_paths::read_file(&executable)
        .map_err(|_| "The AI worker file could not be safely opened.")?;
    let mut command = Command::new(executable.path());
    command.current_dir(
        executable
            .path()
            .parent()
            .expect("worker directory is pinned"),
    );
    command
        .arg("--desktop-request")
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    for name in [
        "SystemDrive",
        "SystemRoot",
        "WINDIR",
        "TEMP",
        "TMP",
        "USERPROFILE",
        "LOCALAPPDATA",
        "APPDATA",
    ] {
        if let Some(v) = std::env::var_os(name) {
            command.env(name, v);
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt;
        let parent = std::process::id() as i32;
        // SAFETY: only async-signal-safe syscalls between fork and exec.
        unsafe {
            command.pre_exec(move || {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0
                    || libc::getppid() != parent
                {
                    return Err(std::io::Error::other("AI lifetime guard failed"));
                }
                Ok(())
            });
        }
    }
    let mut child = command
        .spawn()
        .map_err(|_| "The AI worker could not start. Install the complete ComplyPH package.")?;
    #[cfg(windows)]
    let _job = match crate::source_updates::lifetime_job(&child) {
        Ok(job) => job,
        Err(e) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e.into());
        }
    };
    let mut input = child.stdin.take().expect("piped input");
    let writer =
        std::thread::spawn(move || input.write_all(&[1]).and_then(|_| input.write_all(&bytes)));
    let output = child.stdout.take().expect("piped output");
    let reader = std::thread::spawn(move || {
        let mut bytes = vec![];
        output
            .take(protocol::MAX_WIRE_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map(|_| bytes)
    });
    let start = Instant::now();
    let status = loop {
        if cancel.load(Ordering::Relaxed)
            || start.elapsed() > Duration::from_secs(protocol::WORKER_SECONDS + 10)
        {
            let _ = child.kill();
            let _ = child.wait();
            let _ = writer.join();
            let _ = reader.join();
            return Err("The AI action stopped. A submission already received by OpenAI cannot be recalled. No retry was made.".into());
        }
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => std::thread::sleep(Duration::from_millis(30)),
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = writer.join();
                let _ = reader.join();
                return Err("The AI worker could not be monitored.".into());
            }
        }
    };
    writer
        .join()
        .map_err(|_| "The AI request pipe failed.")?
        .map_err(|_| "The AI request could not be passed to its isolated worker.")?;
    let bytes = reader
        .join()
        .map_err(|_| "The AI result collector failed.")?
        .map_err(|_| "The AI result pipe failed.")?;
    let (reply, body) = protocol::decode(&bytes)?;
    match reply {
        Reply::Data if status.success() => Ok(body),
        Reply::ApiError { error } => Err(Failure::Remote(error)),
        Reply::Failed { message } => Err(Failure::Local(message)),
        _ => Err("The AI worker did not complete its action.".into()),
    }
}

pub fn load(store: &Store) -> Result<State, String> {
    Ok(store.lock()?.state.clone())
}
fn current_credentials(
    lease: &mut Lease,
    id: &str,
    cancel: &AtomicBool,
) -> Result<Credentials, Failure> {
    let previous = lease
        .state
        .accounts
        .iter()
        .find(|a| a.id == id)
        .and_then(|a| a.credentials.clone())
        .ok_or("Sign in to this connection again.")?;
    if previous.expires_at > complyph_ai::now() + 60 {
        return Ok(previous);
    }
    if previous.refresh_token.is_none() {
        return Err("This connection expired. Continue with ChatGPT again.".into());
    }
    match exchange::<Credentials>(
        &Request::Refresh {
            credentials: previous.clone(),
        },
        cancel,
    ) {
        Ok(next) => {
            next.validate()?;
            if next.identity.issuer != previous.identity.issuer
                || next.identity.subject != previous.identity.subject
                || next.identity.client_id != previous.identity.client_id
            {
                return Err("The refreshed account identity changed. Sign in again.".into());
            }
            lease
                .state
                .accounts
                .iter_mut()
                .find(|a| a.id == id)
                .expect("existing account")
                .credentials = Some(next.clone());
            lease.save()?;
            Ok(next)
        }
        Err(e) => {
            if e.terminal_auth() {
                let a = lease
                    .state
                    .accounts
                    .iter_mut()
                    .find(|a| a.id == id)
                    .expect("existing account");
                a.credentials = None;
                a.models.clear();
                lease.save()?;
            }
            Err(e)
        }
    }
}
pub fn catalog(store: &Store, id: &str, cancel: &AtomicBool) -> Result<String, String> {
    let result = (|| -> Result<String, Failure> {
        let mut lease = store.lock()?;
        let credentials = current_credentials(&mut lease, id, cancel)?;
        if !credentials.plan_enabled() {
            return Err("Signed in, but ChatGPT plan use was not granted. Choose Enable plan usage to request it.".into());
        }
        let models: Vec<Model> = exchange(
            &Request::Models {
                access_token: credentials.access_token,
            },
            cancel,
        )?;
        lease
            .state
            .accounts
            .iter_mut()
            .find(|a| a.id == id)
            .ok_or("Connection unavailable.")?
            .models = models;
        lease.save()?;
        Ok("Account models refreshed. No document was sent.".into())
    })();
    result.map_err(|e| e.message())
}
pub fn connect(
    store: &Store,
    id: Option<&str>,
    consent: bool,
    cancel: &AtomicBool,
    mut browser: impl FnMut(String),
) -> Result<String, String> {
    let result = (|| -> Result<String, Failure> {
        let mut lease = store.lock()?;
        let account = id
            .map(|id| {
                lease
                    .state
                    .accounts
                    .iter()
                    .find(|a| a.id == id)
                    .ok_or("The selected registration is unavailable.")
            })
            .transpose()?;
        let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
            .map_err(|_| "The local sign-in listener could not start.")?;
        listener
            .set_nonblocking(true)
            .map_err(|_| "The sign-in listener could not be protected.")?;
        let port = listener
            .local_addr()
            .map_err(|_| "The callback port is unavailable.")?
            .port();
        let pending = Pending::new(
            lease.state.host_id.clone(),
            format!("http://127.0.0.1:{port}/auth/callback"),
            account.and_then(|a| a.credentials.as_ref()),
            account.map(|a| &a.identity),
            consent,
        )?;
        browser(pending.authorization_url()?);
        let start = Instant::now();
        let code = loop {
            if cancel.load(Ordering::Relaxed) || start.elapsed() > Duration::from_secs(300) {
                return Err("Sign-in stopped. No document was sent.".into());
            }
            let (mut socket, address) = match listener.accept() {
                Ok(v) => v,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(40));
                    continue;
                }
                Err(_) => return Err("The local sign-in callback failed.".into()),
            };
            if !address.ip().is_loopback() {
                continue;
            }
            socket
                .set_read_timeout(Some(Duration::from_secs(2)))
                .map_err(|_| "The callback could not be bounded.")?;
            let mut header = vec![];
            let mut b = [0_u8];
            let header_start = Instant::now();
            while header.len() < 20000
                && !header.ends_with(b"\r\n\r\n")
                && header_start.elapsed() < Duration::from_secs(2)
                && !cancel.load(Ordering::Relaxed)
            {
                if socket.read(&mut b).unwrap_or(0) != 1 {
                    break;
                }
                header.push(b[0]);
            }
            let request = std::str::from_utf8(&header)
                .ok()
                .and_then(|s| callback_target(s, port));
            let parsed = request.map(|target| pending.callback(target));
            let declined =
                matches!(&parsed,Some(Err(message)) if message==complyph_ai::auth::DECLINED);
            let exchange = parsed.and_then(Result::ok);
            let (status, message) = if exchange.is_some() {
                (
                    "200 OK",
                    "Sign-in received. Return to ComplyPH to check the connection.",
                )
            } else {
                (
                    "400 Bad Request",
                    "This sign-in callback was not accepted. Return to ComplyPH or retry sign-in.",
                )
            };
            let response = format!(
                "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{message}",
                message.len()
            );
            let _ = socket.write_all(response.as_bytes());
            if declined {
                return Err(complyph_ai::auth::DECLINED.into());
            }
            if let Some(exchange) = exchange {
                break exchange;
            }
        };
        let credentials: Credentials = exchange(&Request::Exchange { exchange: code }, cancel)?;
        let enabled = credentials.plan_enabled();
        let account_id = lease.state.install(credentials)?;
        lease.save()?;
        drop(lease);
        if enabled {
            match catalog(store,&account_id,cancel){Ok(_)=>Ok("Connected. You're using your ChatGPT plan. OpenAI account limits and credit settings apply. No document has been sent.".into()),Err(e)=>Ok(format!("Signed in. The model list is unavailable: {e}"))}
        } else {
            Ok("Signed in without permission to use your ChatGPT plan. AI sending is disabled; choose Enable plan usage to request consent.".into())
        }
    })();
    result.map_err(|e| e.message())
}
fn callback_target(header: &str, port: u16) -> Option<&str> {
    let mut lines = header.split("\r\n");
    let mut first = lines.next()?.split(' ');
    if first.next()? != "GET" {
        return None;
    }
    let target = first.next()?;
    if first.next()? != "HTTP/1.1" || first.next().is_some() {
        return None;
    }
    let mut hosts = lines
        .filter_map(|l| l.split_once(':'))
        .filter(|(k, _)| k.eq_ignore_ascii_case("Host"));
    let (_, host) = hosts.next()?;
    if hosts.next().is_some() || host.trim() != format!("127.0.0.1:{port}") {
        return None;
    }
    Some(target)
}
pub fn sign_out(store: &Store, id: &str, cancel: &AtomicBool) -> Result<String, String> {
    let mut lease = store.lock()?;
    let account = lease
        .state
        .accounts
        .iter_mut()
        .find(|a| a.id == id)
        .ok_or("Connection unavailable.")?;
    let previous = account.credentials.take();
    account.models.clear();
    account.welcome_seen = false;
    lease.save()?;
    let revoked = previous
        .and_then(|c| c.refresh_token.map(|token| (c.identity.client_id, token)))
        .is_some_and(|(client_id, refresh_token)| {
            worker(
                &Request::Revoke {
                    client_id,
                    refresh_token,
                },
                cancel,
            )
            .is_ok()
        });
    if revoked {
        Ok("Signed out; the refresh token was revoked. The registration is retained for returning sign-in.".into())
    } else {
        Ok("Signed out locally. Remote revocation was not confirmed. Manage connected apps at ChatGPT settings if needed.".into())
    }
}
pub fn send(
    store: &Store,
    id: &str,
    request: WireRequest,
    approved_sha256: String,
    cancel: &AtomicBool,
) -> Result<Completed, String> {
    let result = (|| -> Result<Completed, Failure> {
        if request.fingerprint()? != approved_sha256 {
            return Err("The approved preview changed. Review it again before sending.".into());
        }
        let mut lease = store.lock()?;
        let credentials = current_credentials(&mut lease, id, cancel)?;
        let account = lease
            .state
            .accounts
            .iter()
            .find(|a| a.id == id)
            .ok_or("Connection unavailable.")?;
        if !credentials.plan_enabled() || !account.models.iter().any(|m| m.slug == request.model) {
            return Err("The chosen model is not available to this plan connection. Refresh models and review the preview again.".into());
        }
        exchange(
            &Request::Infer {
                access_token: credentials.access_token,
                request,
                approved_sha256,
            },
            cancel,
        )
    })();
    result.map_err(|e| e.message())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn callback_rejects_wrong_origin_duplicate_host_and_post() {
        let good = "GET /auth/callback?code=fake HTTP/1.1\r\nHost: 127.0.0.1:1234\r\n\r\n";
        assert!(callback_target(good, 1234).is_some());
        assert!(callback_target(good, 1235).is_none());
        assert!(callback_target(&good.replace("GET ", "POST "), 1234).is_none());
        assert!(
            callback_target(
                &good.replace("\r\n\r\n", "\r\nHost: evil.invalid\r\n\r\n"),
                1234
            )
            .is_none()
        );
    }
}
