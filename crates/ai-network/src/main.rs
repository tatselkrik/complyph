//! Only the confined worker constructs HTTP. No private workspace is opened.
mod http;
use complyph_ai::protocol;
mod sandbox;
use protocol::{Reply, Request};
fn main() {
    if complyph_paths::harden_dll_search().is_err() {
        eprintln!("The AI helper DLL search policy could not be established.");
        std::process::exit(2);
    }
    let arg = std::env::args().nth(1);
    #[cfg(target_os = "linux")]
    if arg.as_deref() == Some("--linux-network-worker") {
        if let Err(message) = sandbox::enter_isolation() {
            let _ = protocol::encode(&Reply::Failed { message }, &[], std::io::stdout().lock());
            return;
        }
        worker();
        return;
    }
    if arg.as_deref() == Some("--network-worker") {
        worker();
        return;
    }
    if let Err(message) = coordinator() {
        let _ = protocol::encode(&Reply::Failed { message }, &[], std::io::stdout().lock());
        std::process::exit(2);
    }
}
fn worker() {
    let result = (|| -> Result<(Reply, Vec<u8>), String> {
        sandbox::require_isolation()?;
        match protocol::read_request()? {
            Request::Probe { files } => {
                if files.is_empty() || files.len() > 8 {
                    return Err("Invalid AI isolation probe.".into());
                }
                Ok((
                    Reply::Probe {
                        app_container: cfg!(windows),
                        isolation: if cfg!(windows) {
                            "windows_appcontainer"
                        } else {
                            "linux_landlock_seccomp"
                        }
                        .into(),
                        all_files_denied: files.iter().all(|p| std::fs::File::open(p).is_err())
                            && {
                                #[cfg(windows)]
                                {
                                    complyph_paths::pipe_parent_identity_denied(files.as_slice())
                                }
                                #[cfg(not(windows))]
                                {
                                    true
                                }
                            },
                        files_tested: files.len(),
                    },
                    vec![],
                ))
            }
            request => match http::run(&request) {
                Ok(body) => Ok((Reply::Data, body)),
                Err(http::Error::Local(message)) => Err(message),
                Err(http::Error::Remote(error)) => Ok((Reply::ApiError { error }, vec![])),
            },
        }
    })();
    let (reply, body) = result.unwrap_or_else(|message| (Reply::Failed { message }, vec![]));
    if protocol::encode(&reply, &body, std::io::stdout().lock()).is_err() {
        std::process::exit(2);
    }
}
fn coordinator() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.first().is_some_and(|a| a == "--help") {
        println!(
            "ComplyPH isolated AI transport. Internal --request mode reads one bounded JSON request from stdin. No document or token is accepted in arguments. --self-test-isolation --probe-file PATH tests synthetic file denial."
        );
        return Ok(());
    }
    let request = if args.len() == 1 && args[0] == "--desktop-request" {
        use std::io::Read;
        let mut gate = [0_u8];
        std::io::stdin()
            .read_exact(&mut gate)
            .map_err(|_| "The desktop session was not established.")?;
        if gate != [1] {
            return Err("The desktop session was not established.".into());
        }
        protocol::read_request()?
    } else if args.len() == 1 && args[0] == "--request" {
        protocol::read_request()?
    } else if args.first().is_some_and(|a| a == "--self-test-isolation") {
        let mut files = vec![];
        for pair in args[1..].chunks(2) {
            if pair.len() != 2 || pair[0] != "--probe-file" {
                return Err("Invalid isolation probe arguments.".into());
            }
            let p = std::path::PathBuf::from(&pair[1]);
            if !p.is_file() {
                return Err("Isolation probes require existing synthetic files.".into());
            }
            files.push(p);
        }
        if files.is_empty() || files.len() > 8 {
            return Err("Select one to eight synthetic canary files.".into());
        }
        Request::Probe { files }
    } else {
        return Err("The AI transport requires an explicit bounded request.".into());
    };
    let (reply, body) = sandbox::Launcher::new()?.run(&request)?;
    protocol::encode(&reply, &body, std::io::stdout().lock())
}
