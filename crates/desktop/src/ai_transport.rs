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
// Constructed only from a validated new-registration callback. Never retain
// the rejected code, its PKCE verifier or a credential in this retry handle.
pub struct RegistrationRetry(String);

impl RegistrationRetry {
    fn apply(self, pending: &mut Pending) -> Result<(), Failure> {
        if pending.client_id.is_some() || pending.expected_subject.is_some() {
            return Err("A new sign-in cannot replace a selected registration.".into());
        }
        pending.client_id = Some(self.0);
        Ok(())
    }
}

pub enum SignInProgress {
    Waiting,
    Exchanging,
    Retry(RegistrationRetry),
}

// The desktop uses egui without its optional browser integration. Dispatch
// only the authorization request built by Pending, never a callback or document link.
pub fn open_sign_in(url: &str) -> bool {
    url.strip_prefix(complyph_ai::AUTHORIZATION)
        .is_some_and(|query| query.starts_with('?') && query.len() > 1)
        && !url.chars().any(char::is_control)
        && launch_browser(url)
}

#[cfg(windows)]
fn launch_browser(url: &str) -> bool {
    use windows_sys::Win32::{
        System::Com::{
            COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
        },
        UI::Shell::ShellExecuteW,
    };
    let wide: Vec<u16> = url.encode_utf16().chain([0]).collect();
    // SAFETY: This is the dedicated sign-in thread. The UTF-16 buffer stays
    // live for the call, and each successful COM initialization is balanced.
    unsafe {
        if CoInitializeEx(
            std::ptr::null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
        ) < 0
        {
            return false;
        }
        let result = ShellExecuteW(
            std::ptr::null_mut(),
            std::ptr::null(),
            wide.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        );
        CoUninitialize();
        (result as isize) > 32
    }
}

#[cfg(not(windows))]
fn launch_browser(url: &str) -> bool {
    let opener = if cfg!(target_os = "macos") {
        "/usr/bin/open"
    } else {
        "/usr/bin/xdg-open"
    };
    let Ok(mut child) = Command::new(opener)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    true
}

pub fn connect_attempt(
    store: &Store,
    id: Option<&str>,
    consent: bool,
    cancel: &AtomicBool,
    browser: impl FnOnce(&str) -> bool,
    retry: Option<RegistrationRetry>,
    mut progress: impl FnMut(SignInProgress),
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
        let mut pending = Pending::new(
            lease.state.host_id.clone(),
            format!("http://127.0.0.1:{port}/auth/callback"),
            account.and_then(|a| a.credentials.as_ref()),
            account.map(|a| &a.identity),
            consent,
        )?;
        if let Some(retry) = retry {
            retry.apply(&mut pending)?;
        }
        // A process-based opener would expose an optional ID token hint in its arguments.
        #[cfg(not(windows))]
        {
            pending.id_token_hint = None;
        }
        if cancel.load(Ordering::Relaxed) {
            return Err("Sign-in stopped. No document was sent.".into());
        }
        if !browser(&pending.authorization_url()?) {
            return Err("ComplyPH couldn't open your browser. Check your default browser and try again. No document was sent.".into());
        }
        progress(SignInProgress::Waiting);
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
        drop(listener);
        progress(SignInProgress::Exchanging);
        let issued = pending
            .client_id
            .is_none()
            .then(|| RegistrationRetry(code.client_id.clone()));
        let credentials: Credentials = match exchange(&Request::Exchange { exchange: code }, cancel)
        {
            Err(Failure::Remote(e))
                if e.code == "invalid_grant"
                    && !cancel.load(Ordering::Relaxed)
                    && let Some(registration) = issued =>
            {
                progress(SignInProgress::Retry(registration));
                return Err("ChatGPT rejected the first sign-in code. Choose Retry sign-in for a fresh browser request. No document was sent.".into());
            }
            result => result?,
        };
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
    #[cfg(windows)]
    #[test]
    #[ignore = "opens a local confirmation page in the user's Windows browser"]
    fn windows_default_browser_visits_local_fixture() {
        let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(launch_browser(&format!(
            "http://127.0.0.1:{port}/browser-check"
        )));
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(20) {
            let Ok((mut socket, _)) = listener.accept() else {
                std::thread::sleep(Duration::from_millis(40));
                continue;
            };
            socket
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut header = Vec::new();
            let mut byte = [0u8; 1];
            while header.len() < 16384
                && !header.ends_with(b"\r\n\r\n")
                && start.elapsed() < Duration::from_secs(20)
                && socket.read_exact(&mut byte).is_ok()
            {
                header.push(byte[0]);
            }
            if !header.starts_with(b"GET /browser-check HTTP/1.") || !header.ends_with(b"\r\n\r\n")
            {
                continue;
            }
            let page = "<!doctype html><title>ComplyPH browser check</title><meta charset=utf-8><link rel=icon href=data:,><main style='max-width:38rem;margin:15vh auto;font:18px system-ui;color:#162d46'><h1>ComplyPH opened your browser.</h1><p>This was a local test. No sign-in started and no document was sent.</p><p>You can close this tab and return to ComplyPH.</p></main>";
            write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{page}",page.len()).unwrap();
            return;
        }
        panic!("The local test page received no browser request");
    }

    #[test]
    fn failed_browser_dispatch_releases_connection_without_waiting() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::under(temp.path().join("fixture"));
        let mut dispatched = false;
        let cancel = AtomicBool::new(false);
        let result = connect_attempt(
            &store,
            None,
            false,
            &cancel,
            |url| {
                dispatched = url.starts_with(complyph_ai::AUTHORIZATION);
                cancel.store(true, Ordering::Relaxed);
                false
            },
            None,
            |_| panic!("A failed launch must not advance sign-in"),
        );
        assert!(dispatched);
        assert_eq!(
            result.unwrap_err(),
            "ComplyPH couldn't open your browser. Check your default browser and try again. No document was sent."
        );
        assert!(store.lock().unwrap().state.accounts.is_empty());
    }

    #[test]
    fn browser_rejects_wrong_origin_callback_and_control_characters() {
        for url in [
            "https://example.org/?a=1",
            "http://127.0.0.1:4567/auth/callback?code=fake",
            "https://auth.openai.com/api/accounts/authorize/other?a=1",
            "https://auth.openai.com/api/accounts/authorize?a=\0",
        ] {
            assert!(!open_sign_in(url));
        }
    }

    #[test]
    fn retry_uses_issued_registration_once_with_fresh_proofs() {
        let fresh = || {
            Pending::new(
                "urn:uuid:00000000-0000-4000-8000-000000000000".into(),
                "http://127.0.0.1:4567/auth/callback".into(),
                None,
                None,
                false,
            )
            .unwrap()
        };
        let first = fresh();
        let old = format!(
            "/auth/callback?code=discarded&state={}&client_id=oaiapp_fixture",
            first.state
        );
        let issued = first.callback(&old).unwrap().client_id;
        let mut next = fresh();
        assert!(RegistrationRetry(issued).apply(&mut next).is_ok());
        assert_ne!(first.verifier, next.verifier);
        assert_ne!(first.nonce, next.nonce);
        assert_ne!(first.state, next.state);
        let url = next.authorization_url().unwrap();
        assert!(url.contains("client_id=oaiapp_fixture"));
        assert!(!url.contains("discarded") && !url.contains("agent_name_hint"));
        assert!(next.callback(&old).is_err());
        let ok = format!("/auth/callback?code=fresh&state={}", next.state);
        assert!(
            next.callback(&format!("{ok}&client_id=oaiapp_another"))
                .is_err()
        );
        assert_eq!(next.callback(&ok).unwrap().client_id, "oaiapp_fixture");
        assert!(
            RegistrationRetry("another".into())
                .apply(&mut next)
                .is_err()
        );
    }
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
