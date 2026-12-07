//! Offline parser broker. No private input is written until verified readiness.
#[cfg(target_os = "linux")]
mod linux;
mod process;
pub mod protocol;
#[cfg(windows)]
mod windows;
use complyph_extract::{Format, OcrSettings, Report};
pub use protocol::PROFILE;
use protocol::{Handshake, Probe, Ready, Reply, Startup};
use std::{
    fs,
    io::{Read, Write},
    net::{Ipv4Addr, TcpListener, UdpSocket},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};
#[derive(serde::Serialize, serde::Deserialize)]
pub struct IsolationReport {
    pub profile: String,
    pub version: String,
    pub proof: Ready,
    pub files_tested: usize,
    pub all_files_denied: bool,
}
struct Session {
    _runtime_guard: complyph_paths::DirectoryGuard,
    _directory: tempfile::TempDir,
    runtime: PathBuf,
    _tcp: TcpListener,
    _udp: UdpSocket,
    startup: Startup,
}
impl Session {
    fn new(format: Format, settings: Option<OcrSettings>, probe: bool) -> Result<Self, String> {
        let directory = tempfile::Builder::new()
            .prefix("ComplyPH-Reader-")
            .tempdir()
            .map_err(|_| "The reader's private runtime could not be created.")?;
        let runtime = directory.path().join("runtime");
        let runtime_guard = complyph_paths::protected_directory(&runtime)
            .map_err(|_| "The reader runtime could not be protected.")?;
        let denied = runtime.join("denial-canary");
        complyph_paths::secure_directory(&denied)
            .map_err(|_| "The reader canary could not be protected.")?;
        let canary = denied.join("synthetic-only.txt");
        fs::write(&canary, b"SYNTHETIC READER DENIAL CHECK; NO DOCUMENT DATA")
            .map_err(|_| "The reader canary could not be created.")?;
        let tcp = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .map_err(|_| "The local-only reader protection check could not start.")?;
        let udp = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))
            .map_err(|_| "The local-only reader protection check could not start.")?;
        let startup = Startup {
            format,
            settings,
            probe,
            canary,
            windows_desktop: None,
            tcp_port: tcp
                .local_addr()
                .map_err(|_| "The reader check address is unavailable.")?
                .port(),
            udp_port: udp
                .local_addr()
                .map_err(|_| "The reader check address is unavailable.")?
                .port(),
        };
        Ok(Self {
            _runtime_guard: runtime_guard,
            _directory: directory,
            runtime,
            _tcp: tcp,
            _udp: udp,
            startup,
        })
    }
}
pub fn read(
    executable: &Path,
    format: Format,
    settings: Option<OcrSettings>,
    bytes: Vec<u8>,
    cancel: &AtomicBool,
) -> Result<Report, String> {
    if bytes.len() > protocol::MAX_INPUT {
        return Err("Choose a document of 32 MiB or less.".into());
    }
    match run(executable, format, settings, false, bytes, cancel)? {
        Reply::Read { report } => Ok(*report),
        Reply::Failed { message } => Err(message),
        _ => Err("The reader returned an unexpected result.".into()),
    }
}
pub fn probe(
    executable: &Path,
    files: Vec<PathBuf>,
    ocr: bool,
    cancel: &AtomicBool,
) -> Result<IsolationReport, String> {
    if files.is_empty() || files.len() > 8 {
        return Err("Select one to eight synthetic probe files.".into());
    }
    let payload = serde_json::to_vec(&Probe { files })
        .map_err(|_| "The reader probe could not be encoded.")?;
    match run(
        executable,
        Format::Pdf,
        ocr.then(OcrSettings::default),
        true,
        payload,
        cancel,
    )? {
        Reply::Probe {
            proof,
            files_tested,
            all_files_denied,
        } if all_files_denied => Ok(IsolationReport {
            profile: PROFILE.into(),
            version: env!("CARGO_PKG_VERSION").into(),
            proof,
            files_tested,
            all_files_denied,
        }),
        Reply::Failed { message } => Err(message),
        _ => Err("Reader isolation did not deny every synthetic probe file.".into()),
    }
}
fn spawn(executable: &Path, startup: &Startup, runtime: &Path) -> Result<process::Process, String> {
    #[cfg(target_os = "linux")]
    return linux::spawn(executable, startup, runtime);
    #[cfg(windows)]
    return windows::spawn(executable, startup, runtime);
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = (executable, startup, runtime);
        Err("Document reading requires supported Linux confinement or Windows AppContainer. No document was sent to a parser.".into())
    }
}
fn run(
    executable: &Path,
    format: Format,
    settings: Option<OcrSettings>,
    probe: bool,
    bytes: Vec<u8>,
    cancel: &AtomicBool,
) -> Result<Reply, String> {
    let timeout = Duration::from_secs(if settings.is_some() { 120 } else { 20 });
    run_for(executable, format, settings, probe, bytes, cancel, timeout)
}

fn run_for(
    executable: &Path,
    format: Format,
    settings: Option<OcrSettings>,
    probe: bool,
    bytes: Vec<u8>,
    cancel: &AtomicBool,
    timeout: Duration,
) -> Result<Reply, String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("Reading cancelled. The original is unchanged.".into());
    }
    // Windows profile creation/deletion shares per-user OS state. Keep the
    // complete lifecycle exclusive, including child and runtime cleanup.
    #[cfg(windows)]
    let _profile_lease = windows::ProfileLease::acquire(cancel, timeout)?;
    let session = Session::new(format, settings, probe)?;
    let ocr = session.startup.settings.is_some();
    let child = spawn(executable, &session.startup, &session.runtime)?;
    exchange(child, bytes, cancel, timeout, ocr)
}

// Shared broker transport after the platform-specific secure spawn. Production
// callers retain the session and profile lease until this exchange has finished.
fn exchange(
    mut child: process::Process,
    bytes: Vec<u8>,
    cancel: &AtomicBool,
    timeout: Duration,
    ocr: bool,
) -> Result<Reply, String> {
    let mut input = child
        .input
        .take()
        .ok_or("The isolated reader input pipe is missing.")?;
    let mut output = child
        .output
        .take()
        .ok_or("The isolated reader output pipe is missing.")?;
    // Public bootstrap only: binds Windows pipe SQOS before readiness checks.
    // No document length, metadata or content is included in this byte.
    input
        .write_all(&[protocol::BROKER_BYTE])
        .map_err(|_| "The reader broker handshake could not be sent.")?;
    let (ready_tx, ready_rx) = mpsc::sync_channel(1);
    let failed = std::sync::Arc::new(AtomicBool::new(false));
    let reader_failed = failed.clone();
    let last_stage = std::sync::Arc::new(std::sync::atomic::AtomicU8::new(0));
    let worker_stage = last_stage.clone();
    let reader = std::thread::spawn(move || {
        let result = (|| {
            let mut frames = 0;
            let proof = loop {
                if frames >= 16 {
                    return Err("The reader exceeded its bounded startup stages.".into());
                }
                frames += 1;
                let header: Handshake = protocol::read_json(protocol::MAX_READY, &mut output)?;
                match header {
                    Handshake::Ready { proof } => break proof,
                    Handshake::Failed { message } => return Err(message),
                    Handshake::Stage { stage } => {
                        let value = stage as u8;
                        if value <= worker_stage.load(Ordering::Acquire) {
                            return Err(
                                "The reader returned invalid startup stage ordering.".into()
                            );
                        }
                        worker_stage.store(value, Ordering::Release);
                    }
                }
            };
            if !proof.valid(ocr) {
                return Err(
                    "The reader did not verify its offline confinement. No document was sent."
                        .into(),
                );
            }
            ready_tx
                .send(Ok(()))
                .map_err(|_| "Reader startup was cancelled.")?;
            let reply: Reply = protocol::read_json(protocol::MAX_REPLY, &mut output)?;
            let mut trailing = [0];
            if output
                .read(&mut trailing)
                .map_err(|_| "The reader output could not be closed.")?
                != 0
            {
                return Err("The reader returned trailing protocol data.".into());
            }
            Ok(reply)
        })();
        if let Err(error) = &result {
            reader_failed.store(true, Ordering::Release);
            let _ = ready_tx.send(Err(error.clone()));
        }
        result
    });
    let start = Instant::now();
    let startup = (|| loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("Reading cancelled. The original is unchanged.".into());
        }
        if start.elapsed() >= timeout {
            return Err(
                "The isolated reader exceeded its startup deadline. No document was sent.".into(),
            );
        }
        match ready_rx.recv_timeout(Duration::from_millis(20)) {
            Ok(result) => return result,
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err(
                    "The reader stopped before verifying confinement. No document was sent.".into(),
                );
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    })();
    if let Err(error) = startup {
        // A closed pipe can precede the process becoming signaled. Preserve its
        // original loader/panic status before force-stopping a still-live worker.
        let finish = Instant::now();
        let exit = loop {
            match child.control.status() {
                Err(status) => break Some(status),
                Ok(Some(_)) => break None,
                Ok(None) if finish.elapsed() < Duration::from_millis(250) => {
                    std::thread::sleep(Duration::from_millis(5))
                }
                Ok(None) => break None,
            }
        };
        child.control.stop();
        let _ = reader.join();
        let stage = protocol::stage_label(last_stage.load(Ordering::Acquire));
        return Err(format!(
            "{error} Startup stage: {stage}.{}",
            exit.map(|s| format!(" {s}")).unwrap_or_default()
        ));
    }
    // The only path that writes private document bytes comes after validated readiness.
    let writer =
        std::thread::spawn(move || protocol::write_bytes(&bytes, protocol::MAX_INPUT, &mut input));
    let status: Result<(), String> = (|| loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("Reading cancelled. The original is unchanged.".into());
        }
        if start.elapsed() >= timeout {
            return Err("Reading stopped after reaching its isolated time limit. The original is unchanged.".into());
        }
        if failed.load(Ordering::Acquire) {
            return Err("The isolated reader returned an invalid or oversized result.".into());
        }
        if let Some(success) = child.control.status()? {
            return if success {
                Ok(())
            } else {
                Err("The isolated reader stopped safely. Check its memory/CPU limits and document format.".into())
            };
        }
        std::thread::sleep(Duration::from_millis(10));
    })();
    child.control.stop();
    let write = writer
        .join()
        .map_err(|_| "The reader input writer stopped.")?;
    let reply = reader
        .join()
        .map_err(|_| "The reader output could not be collected.")?;
    status?;
    let reply = reply?;
    if let Reply::Failed { message } = &reply {
        return Err(message.clone());
    }
    write?;
    Ok(reply)
}

/// Called only by the helper, before receiving any document payload.
pub fn enter_worker(_ocr: bool) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    return linux::limits(_ocr);
    #[cfg(windows)]
    return windows::require_isolation();
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = _ocr;
        Err("No offline reader confinement is available on this platform.".into())
    }
}
pub fn confine_worker() -> Result<(), String> {
    #[cfg(target_os = "linux")]
    return linux::enter();
    #[cfg(windows)]
    return windows::require_isolation();
    #[cfg(not(any(windows, target_os = "linux")))]
    Err("No offline reader confinement is available on this platform.".into())
}
pub fn check_worker(startup: &Startup) -> Result<Ready, String> {
    fn denied(error: &std::io::Error) -> bool {
        error.kind() == std::io::ErrorKind::PermissionDenied
    }
    protocol::stage(protocol::Stage::Filesystem)?;
    let private_read_denied = fs::File::open(&startup.canary).is_err_and(|e| denied(&e));
    let private_write_denied = fs::OpenOptions::new()
        .write(true)
        .open(&startup.canary)
        .is_err_and(|e| denied(&e));
    let file_creation_denied = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(startup.canary.with_file_name("forbidden-write.txt"))
        .is_err_and(|e| denied(&e));
    protocol::stage(protocol::Stage::Tcp)?;
    #[cfg(windows)]
    let (tcp_denied, udp_denied, network_probe) =
        windows::network_denials(startup.tcp_port, startup.udp_port)?;
    #[cfg(not(windows))]
    let (tcp_denied, udp_denied, network_probe) = {
        let tcp = std::net::SocketAddr::from((Ipv4Addr::LOCALHOST, startup.tcp_port));
        let tcp_denied = std::net::TcpStream::connect_timeout(&tcp, Duration::from_millis(500))
            .is_err_and(|e| denied(&e));
        protocol::stage(protocol::Stage::Udp)?;
        let udp_denied = match UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)) {
            Err(e) => denied(&e),
            Ok(socket) => socket
                .send_to(
                    b"COMPLYPH SYNTHETIC OFFLINE CHECK",
                    (Ipv4Addr::LOCALHOST, startup.udp_port),
                )
                .is_err_and(|e| denied(&e)),
        };
        (tcp_denied, udp_denied, "seccomp_socket_denied")
    };
    protocol::stage(protocol::Stage::ChildProcess)?;
    #[cfg(windows)]
    let mut command = {
        use std::os::windows::process::CommandExt;
        let root =
            std::env::var_os("SystemRoot").ok_or("The protected system root is unavailable.")?;
        let mut command = std::process::Command::new(PathBuf::from(root).join("System32/cmd.exe"));
        command.args(["/C", "exit", "0"]).creation_flags(0x08000000);
        command
    };
    #[cfg(not(windows))]
    let mut command = std::process::Command::new("/bin/true");
    let child_process_denied = command.status().is_err_and(|e| {
        denied(&e) || (cfg!(windows) && matches!(e.raw_os_error(), Some(367 | 1816)))
    });
    protocol::stage(protocol::Stage::PackageAccess)?;
    #[cfg(windows)]
    let lpac_all_packages_denied = windows::all_packages_grant_denied(&startup.canary);
    #[cfg(not(windows))]
    let lpac_all_packages_denied = true;
    protocol::stage(protocol::Stage::Desktop)?;
    #[cfg(windows)]
    let private_desktop_verified =
        windows::private_desktop_verified(startup.windows_desktop.as_ref());
    #[cfg(not(windows))]
    let private_desktop_verified = true;
    protocol::stage(protocol::Stage::PipeIdentity)?;
    #[cfg(windows)]
    let parent_impersonation_denied =
        complyph_paths::pipe_parent_identity_denied(std::slice::from_ref(&startup.canary));
    #[cfg(not(windows))]
    let parent_impersonation_denied = true;
    let proof = Ready {
        profile: PROFILE.into(),
        version: env!("CARGO_PKG_VERSION").into(),
        mechanism: if cfg!(windows) {
            "windows_lpac_no_capabilities"
        } else {
            "linux_seccomp_offline"
        }
        .into(),
        private_read_denied,
        private_write_denied,
        file_creation_denied,
        tcp_denied,
        udp_denied,
        network_probe: network_probe.into(),
        child_process_denied,
        ocr_prepared: startup.settings.is_some(),
        lpac_all_packages_denied,
        private_desktop_verified,
        parent_impersonation_denied,
        additional_landlock: {
            #[cfg(target_os = "linux")]
            {
                linux::landlock_used()
            }
            #[cfg(not(target_os = "linux"))]
            {
                false
            }
        },
    };
    if proof.valid(startup.settings.is_some()) {
        Ok(proof)
    } else {
        Err(format!(
            "The reader could not verify its protection checks (read={}, write={}, create={}, TCP={}, UDP={}, child={}, pipe={}, LPAC={}, desktop={}). No document was sent to a parser.",
            proof.private_read_denied,
            proof.private_write_denied,
            proof.file_creation_denied,
            proof.tcp_denied,
            proof.udp_denied,
            proof.child_process_denied,
            proof.parent_impersonation_denied,
            proof.lpac_all_packages_denied,
            proof.private_desktop_verified
        ))
    }
}

#[cfg(all(test, unix))]
mod lifecycle_tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    fn executable(path: &Path, bytes: impl AsRef<[u8]>) {
        fs::write(path, bytes).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    }
    #[test]
    fn invalid_readiness_never_receives_a_document_payload() {
        let temp = tempfile::tempdir().unwrap();
        for (index,header) in [
            serde_json::json!({"type":"stage","stage":"token"}),
            serde_json::json!({"type":"failed","message":"Synthetic refusal; no document expected."}),
            serde_json::json!({"type":"ready","proof":{"profile":PROFILE,"version":env!("CARGO_PKG_VERSION"),"mechanism":"linux_seccomp_offline","private_read_denied":false,"private_write_denied":true,"file_creation_denied":true,"tcp_denied":true,"udp_denied":true,"network_probe":"seccomp_socket_denied","child_process_denied":true,"ocr_prepared":false,"additional_landlock":false,"parent_impersonation_denied":true,"lpac_all_packages_denied":true,"private_desktop_verified":true}}),
            serde_json::json!({"type":"ready","proof":{"profile":PROFILE,"version":"0.0.0","mechanism":"linux_seccomp_offline","private_read_denied":true,"private_write_denied":true,"file_creation_denied":true,"tcp_denied":true,"udp_denied":true,"network_probe":"seccomp_socket_denied","child_process_denied":true,"ocr_prepared":false,"additional_landlock":false,"parent_impersonation_denied":true,"lpac_all_packages_denied":true,"private_desktop_verified":true}}),
        ].into_iter().enumerate(){
            let file=temp.path().join(format!("fake-helper-{index}"));let marker=temp.path().join(format!("received-{index}"));
            let script=format!("#!/usr/bin/python3\nimport sys,os,select,struct,json\nbootstrap=os.read(0,1)\nreceived=bootstrap+(os.read(0,65536) if select.select([0],[],[],0.2)[0] else b'')\nopen({},'wb').write(received)\nbody=json.dumps(json.loads({})).encode()\nsys.stdout.buffer.write(struct.pack('<I',len(body))+body)\nsys.stdout.buffer.flush()\n",serde_json::to_string(marker.to_str().unwrap()).unwrap(),serde_json::to_string(&header.to_string()).unwrap());
            executable(&file,script);
            let result=run_for(&file,Format::Docx,None,false,b"SYNTHETIC DOCUMENT MUST NOT BE SENT".to_vec(),&AtomicBool::new(false),Duration::from_secs(3));
            assert!(result.is_err());assert_eq!(fs::read(marker).unwrap(),[protocol::BROKER_BYTE],"Unapproved input reached a worker before readiness.");
        }
    }
    #[test]
    fn stalled_startup_is_terminated_without_reading_private_input() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("stalled-helper");
        executable(&file, b"#!/bin/sh\nexec /bin/sleep 120\n");
        let started = Instant::now();
        let result = run_for(
            &file,
            Format::Docx,
            None,
            false,
            b"SYNTHETIC UNSENT".to_vec(),
            &AtomicBool::new(false),
            Duration::from_millis(100),
        );
        assert!(result.unwrap_err().contains("deadline"));
        assert!(started.elapsed() < Duration::from_secs(3));
    }
    #[test]
    fn cancellation_terminates_a_worker_waiting_before_readiness() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("cancelled-helper");
        executable(&file, b"#!/bin/sh\nexec /bin/sleep 120\n");
        let cancel = std::sync::Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let setter = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            flag.store(true, Ordering::Release);
        });
        let started = Instant::now();
        let result = run_for(
            &file,
            Format::Docx,
            None,
            false,
            vec![],
            &cancel,
            Duration::from_secs(5),
        );
        setter.join().unwrap();
        assert!(result.unwrap_err().contains("cancelled"));
        assert!(started.elapsed() < Duration::from_secs(3));
    }

    // These are unconfined protocol fault fixtures, not isolation evidence.
    // Real parser/confinement recovery is covered by hostile_documents.
    #[cfg(target_os = "linux")]
    fn fault_fixture(file: &Path, marker: &Path, mode: &str) {
        let header = serde_json::json!({"type":"ready","proof":{
            "profile":PROFILE,"version":env!("CARGO_PKG_VERSION"),"mechanism":"linux_seccomp_offline",
            "private_read_denied":true,"private_write_denied":true,"file_creation_denied":true,
            "tcp_denied":true,"udp_denied":true,"network_probe":"seccomp_socket_denied",
            "child_process_denied":true,"ocr_prepared":false,"additional_landlock":false,
            "parent_impersonation_denied":true,"lpac_all_packages_denied":true,"private_desktop_verified":true
        }});
        let reply = serde_json::to_string(&Reply::Read {
            report: Box::new(complyph_extract::Report::failure(
                Format::Docx,
                complyph_extract::Status::Unreadable,
                "SYNTHETIC protocol fixture only",
            )),
        })
        .unwrap();
        let script = format!(
            r#"#!/usr/bin/python3
import hashlib,json,os,signal,struct,sys,time
def exact(count):
    value=b''
    while len(value)<count:
        part=os.read(0,count-len(value))
        if not part: raise RuntimeError('Synthetic fixture input closed')
        value+=part
    return value
assert exact(1)==bytes([{}])
header=json.loads({})
body=json.dumps(header).encode()
sys.stdout.buffer.write(struct.pack('<I',len(body))+body)
sys.stdout.buffer.flush()
document=exact(struct.unpack('<I',exact(4))[0])
with open({},'w') as marker:
    json.dump({{'pid':os.getpid(),'sha256':hashlib.sha256(document).hexdigest()}},marker)
mode={}
body={}.encode()
if mode=='exit': os._exit(70)
if mode=='killed': os.kill(os.getpid(),signal.SIGKILL)
if mode=='truncated': sys.stdout.buffer.write(struct.pack('<I',len(body))+body[:3])
elif mode=='oversized': sys.stdout.buffer.write(struct.pack('<I',{}))
elif mode=='trailing': sys.stdout.buffer.write(struct.pack('<I',len(body))+body+b'!')
elif mode=='healthy': sys.stdout.buffer.write(struct.pack('<I',len(body))+body)
sys.stdout.buffer.flush()
if mode in ('stall','oversized'): time.sleep(120)
"#,
            protocol::BROKER_BYTE,
            serde_json::to_string(&header.to_string()).unwrap(),
            serde_json::to_string(marker.to_str().unwrap()).unwrap(),
            serde_json::to_string(mode).unwrap(),
            serde_json::to_string(&reply).unwrap(),
            protocol::MAX_REPLY + 1,
        );
        executable(file, script);
    }

    #[cfg(target_os = "linux")]
    fn assert_fault_child_reaped(marker: &Path, payload: &[u8]) {
        use sha2::{Digest, Sha256};
        let marker: serde_json::Value = serde_json::from_slice(&fs::read(marker).unwrap()).unwrap();
        assert_eq!(marker["sha256"], format!("{:x}", Sha256::digest(payload)));
        let pid = marker["pid"].as_i64().unwrap() as i32;
        let mut status = 0;
        // SAFETY: query/reap only our explicitly recorded fictional fixture child.
        assert_eq!(
            unsafe { libc::waitpid(pid, &mut status, libc::WNOHANG) },
            -1,
            "Worker was not already reaped by the broker."
        );
        assert_eq!(
            std::io::Error::last_os_error().raw_os_error(),
            Some(libc::ECHILD)
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn post_readiness_faults_reject_partial_results_and_reap_children() {
        let temp = tempfile::tempdir().unwrap();
        let payload = b"SYNTHETIC DOCUMENT FOR PROTOCOL FAULTS ONLY";
        for mode in ["exit", "killed", "truncated", "oversized", "trailing"] {
            let file = temp.path().join(format!("fault-{mode}"));
            let marker = temp.path().join(format!("received-{mode}.json"));
            fault_fixture(&file, &marker, mode);
            let error = run_for(
                &file,
                Format::Docx,
                None,
                false,
                payload.to_vec(),
                &AtomicBool::new(false),
                Duration::from_secs(2),
            )
            .unwrap_err();
            assert!(!error.contains(std::str::from_utf8(payload).unwrap()));
            assert_fault_child_reaped(&marker, payload);
            let healthy = temp.path().join(format!("healthy-{mode}"));
            let recovered = temp.path().join(format!("recovered-{mode}.json"));
            fault_fixture(&healthy, &recovered, "healthy");
            assert!(matches!(
                run_for(
                    &healthy,
                    Format::Docx,
                    None,
                    false,
                    payload.to_vec(),
                    &AtomicBool::new(false),
                    Duration::from_secs(2)
                )
                .unwrap(),
                Reply::Read { .. }
            ));
            assert_fault_child_reaped(&recovered, payload);
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn post_readiness_timeout_terminates_a_worker_that_consumed_its_input() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("stall-after-input");
        let marker = temp.path().join("received.json");
        let payload = b"SYNTHETIC POST-READINESS TIMEOUT";
        fault_fixture(&file, &marker, "stall");
        let error = run_for(
            &file,
            Format::Docx,
            None,
            false,
            payload.to_vec(),
            &AtomicBool::new(false),
            Duration::from_secs(2),
        )
        .unwrap_err();
        assert!(error.contains("time limit"), "{error}");
        assert_fault_child_reaped(&marker, payload);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn post_readiness_cancellation_terminates_a_worker_that_consumed_its_input() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("cancel-after-input");
        let marker = temp.path().join("received.json");
        let payload = b"SYNTHETIC POST-READINESS CANCELLATION";
        fault_fixture(&file, &marker, "stall");
        let cancel = std::sync::Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let signal = marker.clone();
        let setter = std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(3);
            while !signal.exists() {
                assert!(
                    Instant::now() < deadline,
                    "Fixture never consumed its input."
                );
                std::thread::sleep(Duration::from_millis(5));
            }
            flag.store(true, Ordering::Release);
        });
        let error = run_for(
            &file,
            Format::Docx,
            None,
            false,
            payload.to_vec(),
            &cancel,
            Duration::from_secs(5),
        )
        .unwrap_err();
        setter.join().unwrap();
        assert!(error.contains("cancelled"), "{error}");
        assert_fault_child_reaped(&marker, payload);
    }
}

/// Internal Windows launcher entry. Public metadata only; closes pipes before child resume.
#[cfg(windows)]
pub fn windows_broker(encoded: &std::ffi::OsStr) -> Result<u32, String> {
    windows::broker(encoded)
}
