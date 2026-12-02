//! Default-deny syscall allowlist; optional empty Landlock ruleset adds defense in depth.
use crate::{
    process::{Control, Process},
    protocol::Startup,
};
use std::{
    os::unix::process::CommandExt,
    path::Path,
    process::{Child, Command, Stdio},
};
static LANDLOCK_USED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn landlock_used() -> bool {
    LANDLOCK_USED.load(std::sync::atomic::Ordering::Acquire)
}

#[repr(C)]
struct Ruleset {
    handled_access_fs: u64,
}
fn last(stage: &str) -> String {
    format!(
        "Reader confinement could not {stage}: {}",
        std::io::Error::last_os_error()
    )
}
pub fn spawn(executable: &Path, startup: &Startup, _runtime: &Path) -> Result<Process, String> {
    let mut command = Command::new(executable);
    command
        .arg("--worker")
        .arg(
            serde_json::to_string(startup)
                .map_err(|_| "The reader startup could not be encoded.")?,
        )
        .env_clear()
        .env("OMP_THREAD_LIMIT", "1")
        .env("OMP_NUM_THREADS", "1")
        .current_dir("/")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(debug_assertions)]
    if let Some(directory) = std::env::var_os("COMPLYPH_OCR_DIR") {
        command.env("COMPLYPH_OCR_DIR", directory);
    }
    let parent = std::process::id() as i32;
    // SAFETY: async-signal-safe syscalls only, before exec. Close every unknown inherited fd.
    unsafe {
        command.pre_exec(move || {
            if libc::syscall(libc::SYS_close_range, 3u32, u32::MAX, 4u32) < 0
                || libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0
                || libc::getppid() != parent
            {
                return Err(std::io::Error::other(
                    "Reader inheritance/lifetime guard failed.",
                ));
            }
            Ok(())
        });
    }
    let mut child = command.spawn().map_err(
        |_| "The isolated reader could not start. Install the complete ComplyPH package.",
    )?;
    Ok(Process {
        input: child
            .stdin
            .take()
            .map(|p| Box::new(p) as Box<dyn std::io::Write + Send>),
        output: child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
        control: Box::new(ChildControl(child)),
    })
}
struct ChildControl(Child);
impl Control for ChildControl {
    fn status(&mut self) -> Result<Option<bool>, String> {
        self.0
            .try_wait()
            .map(|s| s.map(|s| s.success()))
            .map_err(|_| "The isolated reader could not be monitored.".into())
    }
    fn stop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill();
        }
        let _ = self.0.wait();
    }
}
pub fn limits(ocr: bool) -> Result<(), String> {
    for (resource, value) in [
        (libc::RLIMIT_AS, 1024 * 1024 * 1024),
        (libc::RLIMIT_CPU, if ocr { 90 } else { 12 }),
        (libc::RLIMIT_CORE, 0),
        (libc::RLIMIT_FSIZE, 0),
    ] {
        let limit = libc::rlimit {
            rlim_cur: value,
            rlim_max: value,
        };
        // SAFETY: exact live structure, affects this short-lived worker only.
        if unsafe { libc::setrlimit(resource, &limit) } != 0 {
            return Err(last("apply its resource limits"));
        }
    }
    Ok(())
}
pub fn enter() -> Result<(), String> {
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    return Err("This Linux architecture has no reviewed offline-reader confinement.".into());
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        // Trusted library preparation must not leave an unconfined thread or fd.
        if std::fs::read_dir("/proc/self/task")
            .map_err(|_| "Reader threads could not be verified.")?
            .count()
            != 1
        {
            return Err("Reader preparation left an unsupported background thread.".into());
        }
        // SAFETY: required null ABI query; no untrusted input has been read.
        let abi = unsafe {
            libc::syscall(
                libc::SYS_landlock_create_ruleset,
                std::ptr::null::<u8>(),
                0,
                1,
            )
        };
        if unsafe { libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) } != 0 {
            return Err(last("disable privilege escalation"));
        }
        if abi >= 3 {
            let attributes = Ruleset {
                handled_access_fs: (1 << 15) - 1,
            };
            let fd = unsafe {
                libc::syscall(
                    libc::SYS_landlock_create_ruleset,
                    &attributes,
                    std::mem::size_of::<Ruleset>(),
                    0,
                )
            } as i32;
            if fd < 0 {
                return Err(last("create its additional filesystem boundary"));
            }
            let applied = unsafe { libc::syscall(libc::SYS_landlock_restrict_self, fd, 0) };
            unsafe {
                libc::close(fd);
            }
            if applied < 0 {
                return Err(last("apply its additional filesystem boundary"));
            }
            LANDLOCK_USED.store(true, std::sync::atomic::Ordering::Release);
        }
        // Libraries/models are mapped in memory. Only the three standard pipes remain.
        if unsafe { libc::syscall(libc::SYS_close_range, 3u32, u32::MAX, 0u32) } < 0 {
            return Err(last("close nonstandard descriptors"));
        }
        seccomp()?;
        Ok(())
    }
}
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
fn seccomp() -> Result<(), String> {
    #[cfg(target_arch = "x86_64")]
    const ARCH: u32 = 0xc000003e;
    #[cfg(target_arch = "aarch64")]
    const ARCH: u32 = 0xc00000b7;
    fn i(code: u16, jt: u8, jf: u8, k: u32) -> libc::sock_filter {
        libc::sock_filter { code, jt, jf, k }
    }
    const ALLOW: u32 = 0x7fff0000;
    let deny = 0x00050000 | libc::EPERM as u32;
    let mut filter = vec![
        i(0x20, 0, 0, 4),
        i(0x15, 1, 0, ARCH),
        i(0x06, 0, 0, 0x80000000),
        i(0x20, 0, 0, 0),
        i(0x35, 0, 1, 0x40000000),
        i(0x06, 0, 0, deny),
    ];
    // glibc must be able to fall back to classic clone for confined OCR threads.
    filter.extend([
        i(0x15, 0, 1, libc::SYS_clone3 as u32),
        i(0x06, 0, 0, 0x00050000 | libc::ENOSYS as u32),
    ]);
    let required = (libc::CLONE_VM | libc::CLONE_THREAD) as u32;
    let allowed = (libc::CLONE_VM
        | libc::CLONE_FS
        | libc::CLONE_FILES
        | libc::CLONE_SIGHAND
        | libc::CLONE_THREAD
        | libc::CLONE_SYSVSEM
        | libc::CLONE_SETTLS
        | libc::CLONE_PARENT_SETTID
        | libc::CLONE_CHILD_CLEARTID
        | libc::CLONE_CHILD_SETTID
        | libc::CLONE_DETACHED) as u32;
    filter.extend([
        i(0x15, 0, 8, libc::SYS_clone as u32),
        i(0x20, 0, 0, 16),
        i(0x54, 0, 0, !allowed),
        i(0x15, 0, 4, 0),
        i(0x20, 0, 0, 16),
        i(0x54, 0, 0, required),
        i(0x15, 0, 1, required),
        i(0x06, 0, 0, ALLOW),
        i(0x06, 0, 0, deny),
    ]);
    filter.push(i(0x20, 0, 0, 0));
    // A compromised worker cannot signal its owning application or other processes.
    for call in [libc::SYS_kill, libc::SYS_tgkill] {
        filter.extend([
            i(0x15, 0, 4, call as u32),
            i(0x20, 0, 0, 16),
            i(0x15, 1, 0, std::process::id()),
            i(0x06, 0, 0, deny),
            i(0x06, 0, 0, ALLOW),
        ]);
    }
    filter.push(i(0x20, 0, 0, 0));
    // Queries may inspect this worker's resource limits; mutations and foreign pids are denied.
    filter.extend([
        i(0x15, 0, 10, libc::SYS_prlimit64 as u32),
        i(0x20, 0, 0, 16),
        i(0x15, 1, 0, 0),
        i(0x15, 0, 6, std::process::id()),
        i(0x20, 0, 0, 32),
        i(0x15, 0, 4, 0),
        i(0x20, 0, 0, 36),
        i(0x15, 0, 2, 0),
        i(0x06, 0, 0, ALLOW),
        i(0x06, 0, 0, deny),
        i(0x06, 0, 0, deny),
        i(0x20, 0, 0, 0),
    ]);
    // Only harmless descriptor flag queries/close-on-exec updates are needed.
    filter.extend([
        i(0x15, 0, 6, libc::SYS_fcntl as u32),
        i(0x20, 0, 0, 24),
        i(0x15, 3, 0, libc::F_GETFD as u32),
        i(0x15, 2, 0, libc::F_SETFD as u32),
        i(0x15, 1, 0, libc::F_GETFL as u32),
        i(0x06, 0, 0, deny),
        i(0x06, 0, 0, ALLOW),
        i(0x20, 0, 0, 0),
    ]);
    let mut allowed = vec![
        libc::SYS_read,
        libc::SYS_readv,
        libc::SYS_write,
        libc::SYS_writev,
        libc::SYS_close,
        libc::SYS_fstat,
        libc::SYS_lseek,
        libc::SYS_pread64,
        libc::SYS_mmap,
        libc::SYS_mprotect,
        libc::SYS_munmap,
        libc::SYS_mremap,
        libc::SYS_madvise,
        libc::SYS_brk,
        libc::SYS_membarrier,
        libc::SYS_rt_sigaction,
        libc::SYS_rt_sigprocmask,
        libc::SYS_rt_sigreturn,
        libc::SYS_rt_sigpending,
        libc::SYS_rt_sigsuspend,
        libc::SYS_rt_sigtimedwait,
        libc::SYS_sigaltstack,
        libc::SYS_futex,
        libc::SYS_futex_waitv,
        libc::SYS_set_tid_address,
        libc::SYS_set_robust_list,
        libc::SYS_rseq,
        libc::SYS_sched_yield,
        libc::SYS_sched_getaffinity,
        libc::SYS_sched_getparam,
        libc::SYS_sched_getscheduler,
        libc::SYS_clock_gettime,
        libc::SYS_clock_getres,
        libc::SYS_clock_nanosleep,
        libc::SYS_nanosleep,
        libc::SYS_gettimeofday,
        libc::SYS_getpid,
        libc::SYS_getppid,
        libc::SYS_gettid,
        libc::SYS_getuid,
        libc::SYS_geteuid,
        libc::SYS_getgid,
        libc::SYS_getegid,
        libc::SYS_getresuid,
        libc::SYS_getresgid,
        libc::SYS_getrandom,
        libc::SYS_uname,
        libc::SYS_sysinfo,
        libc::SYS_ppoll,
        libc::SYS_pselect6,
        libc::SYS_restart_syscall,
        libc::SYS_exit,
        libc::SYS_exit_group,
    ];
    #[cfg(target_arch = "x86_64")]
    allowed.extend([
        libc::SYS_arch_prctl,
        libc::SYS_getrlimit,
        libc::SYS_time,
        libc::SYS_select,
        libc::SYS_poll,
    ]);
    for call in allowed {
        filter.extend([i(0x15, 0, 1, call as u32), i(0x06, 0, 0, ALLOW)]);
    }
    // No open/openat/stat/access/exec/socket/io_uring/ptrace/process-memory/namespace APIs.
    filter.push(i(0x06, 0, 0, deny));
    let program = libc::sock_fprog {
        len: filter.len() as u16,
        filter: filter.as_mut_ptr(),
    };
    // SAFETY: exact BPF program; TSYNC applies the filter to every current thread.
    if unsafe { libc::syscall(libc::SYS_seccomp, 1u32, 1u32, &program) } != 0 {
        return Err(last("apply the offline syscall boundary"));
    }
    Ok(())
}
