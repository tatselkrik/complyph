//! Dedicated helper: no GUI, workspace, account, updater or HTTP client.
use complyph_reader::{
    protocol::{self, Handshake, Probe, Reply, Startup},
    *,
};
use std::{
    io::{Read, Write},
    path::PathBuf,
    sync::atomic::AtomicBool,
};
fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    #[cfg(all(windows, debug_assertions))]
    if args.len() == 2 && args[0] == "--loader-worker" {
        // Diagnosis stops after trusted public-code preparation; it never sends
        // readiness, receives a document frame or prints document information.
        let _ = worker(&args[1], true);
        std::process::exit(2);
    }
    #[cfg(windows)]
    if args.len() == 2 && args[0] == "--broker" {
        match windows_broker(&args[1]) {
            Ok(code) => std::process::exit(code as i32),
            Err(message) => {
                let _ = protocol::write_json(
                    &Handshake::Failed { message },
                    protocol::MAX_READY,
                    std::io::stdout().lock(),
                );
                std::process::exit(2);
            }
        }
    }
    if args.len() == 2 && args[0] == "--worker" {
        let result = worker(&args[1], false);
        if let Err(message) = result {
            let _ = protocol::write_json(
                &Handshake::Failed { message },
                protocol::MAX_READY,
                std::io::stdout().lock(),
            );
            std::process::exit(2);
        }
        return;
    }
    let result = diagnostic(args);
    if let Err(message) = result {
        eprintln!("{message}");
        std::process::exit(2);
    }
}
fn worker(startup: &std::ffi::OsStr, prepare_only: bool) -> Result<(), String> {
    let startup = startup
        .to_str()
        .filter(|s| s.len() <= 16384)
        .ok_or("Invalid reader startup.")?;
    let startup: Startup =
        serde_json::from_str(startup).map_err(|_| "Invalid typed reader startup.")?;
    if startup.tcp_port == 0 || startup.udp_port == 0 {
        return Err("The reader protection probe is missing.".into());
    }
    protocol::stage(protocol::Stage::Token)?;
    enter_worker(startup.settings.is_some())?;
    let mut broker = [0u8];
    std::io::stdin()
        .read_exact(&mut broker)
        .map_err(|_| "The reader broker did not send its public startup byte.")?;
    if broker != [protocol::BROKER_BYTE] {
        return Err("The reader broker startup byte is invalid.".into());
    }

    // This trusted preparation accepts no document. Native parsing begins only below.
    protocol::stage(protocol::Stage::Preparation)?;
    let mut ocr = if startup.settings.is_some() {
        Some(complyph_ocr::Runtime::prepare(
            &complyph_ocr::runtime_directory()?,
        )?)
    } else {
        None
    };
    if prepare_only {
        return Err(
            "Public-code preparation ended; no document is accepted in diagnostic mode.".into(),
        );
    }
    protocol::stage(protocol::Stage::Confinement)?;
    confine_worker()?;
    let proof = check_worker(&startup)?;
    protocol::write_json(
        &Handshake::Ready {
            proof: proof.clone(),
        },
        protocol::MAX_READY,
        std::io::stdout().lock(),
    )?;
    let result = (|| {
        let input = protocol::read_bytes(protocol::MAX_INPUT, std::io::stdin().lock())?;
        if startup.probe {
            if input.len() > 32 * 1024 {
                return Err("The reader probe exceeded its limit.".into());
            }
            let request: Probe =
                serde_json::from_slice(&input).map_err(|_| "Invalid reader probe.")?;
            if request.files.is_empty() || request.files.len() > 8 {
                return Err("Invalid reader probe file count.".into());
            }
            let all_files_denied = request.files.iter().all(|p| {
                std::fs::File::open(p)
                    .is_err_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied)
            });
            Ok(Reply::Probe {
                proof,
                files_tested: request.files.len(),
                all_files_denied,
            })
        } else {
            let report=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||match &mut ocr{
                Some(runtime)=>runtime.recognize(&input,startup.settings.as_ref().unwrap()),
                None=>complyph_extract::extract(startup.format,&input),
            })).map_err(|_|"This document uses content the isolated reader could not process. The original is unchanged.")?;
            Ok(Reply::Read {
                report: Box::new(report),
            })
        }
    })();
    let reply = result.unwrap_or_else(|message| Reply::Failed { message });
    protocol::write_json(&reply, protocol::MAX_REPLY, std::io::stdout().lock())?;
    // Drop trusted native buffers/handles while restrictions remain in force.
    drop(ocr);
    Ok(())
}
fn diagnostic(args: Vec<std::ffi::OsString>) -> Result<(), String> {
    if args.len() == 1 && args[0] == "--help" {
        println!(
            "ComplyPH isolated document reader. Internal worker mode requires OS confinement. --self-test-isolation [--with-ocr] --probe-file SYNTHETIC-PATH tests denial without private document input."
        );
        return Ok(());
    }
    if args.first().is_none_or(|s| s != "--self-test-isolation") {
        return Err("The reader requires an explicit isolated request.".into());
    }
    let mut files = Vec::new();
    let mut ocr = false;
    let mut index = 1;
    while index < args.len() {
        if args[index] == "--with-ocr" && !ocr {
            ocr = true;
            index += 1;
            continue;
        }
        if args[index] != "--probe-file" || index + 1 >= args.len() {
            return Err("Invalid reader isolation arguments.".into());
        }
        let path = PathBuf::from(&args[index + 1]);
        if !path.is_file() {
            return Err("Reader isolation probes require existing synthetic files.".into());
        }
        files.push(path);
        index += 2;
    }
    let proof = probe(
        &std::env::current_exe().map_err(|_| "The reader executable was unavailable.")?,
        files,
        ocr,
        &AtomicBool::new(false),
    )?;
    serde_json::to_writer_pretty(std::io::stdout().lock(), &proof)
        .map_err(|_| "The reader proof could not be encoded.".to_string())?;
    std::io::stdout()
        .flush()
        .map_err(|_| "The reader proof could not be written.".into())
}
