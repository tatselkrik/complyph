//! Test-only, unconfined protocol actor. Not a shipped executable or isolation proof.
use std::{
    fs,
    io::{Read, Write},
    path::PathBuf,
    time::Duration,
};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> *mut std::ffi::c_void;
    fn TerminateProcess(process: *mut std::ffi::c_void, code: u32) -> i32;
}

fn stall() -> ! {
    loop {
        std::thread::sleep(Duration::from_secs(60));
    }
}

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    assert_eq!(args.len(), 5);
    let mode = args[0].to_str().unwrap();
    let marker = PathBuf::from(&args[4]);
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    let mut byte = [0];
    input.read_exact(&mut byte).unwrap();
    assert_eq!(byte, [0xc7]);
    fs::write(
        marker.with_extension("started"),
        b"SYNTHETIC bootstrap received",
    )
    .unwrap();
    if mode == "pre_ready_exit" {
        std::process::exit(70);
    }
    output.write_all(&fs::read(&args[1]).unwrap()).unwrap();
    output.flush().unwrap();
    if mode.starts_with("pre_ready_") || mode.starts_with("blocked_input_") {
        stall();
    }
    let mut length = [0; 4];
    input.read_exact(&mut length).unwrap();
    let length = u32::from_le_bytes(length) as usize;
    assert!(length <= 32 * 1024 * 1024);
    let mut bytes = vec![0; length];
    input.read_exact(&mut bytes).unwrap();
    fs::write(marker.with_extension("input"), &bytes).unwrap();
    // This second marker is created only after closing the complete input file.
    fs::write(&marker, b"SYNTHETIC document received").unwrap();
    let reply = fs::read(&args[2]).unwrap();
    match mode {
        "exit" => std::process::exit(70),
        "terminated" => {
            // A deterministic forced exit, not an actual access-violation exploit.
            unsafe { TerminateProcess(GetCurrentProcess(), 0xdead0001) };
            panic!("Synthetic forced termination failed");
        }
        "panic" => panic!("SYNTHETIC worker panic"),
        "empty" => return,
        "truncated" => output.write_all(&reply[..7]).unwrap(),
        "oversized" => output.write_all(&fs::read(&args[3]).unwrap()).unwrap(),
        "trailing" => {
            output.write_all(&reply).unwrap();
            output.write_all(b"!").unwrap();
        }
        "stall_timeout" | "stall_cancel" => stall(),
        "healthy" | "reply_nonzero" | "reply_hang" | "invalid_reply" | "reader_failed" => {
            output.write_all(&reply).unwrap();
        }
        _ => panic!("Unknown synthetic fixture mode"),
    }
    output.flush().unwrap();
    if mode == "reply_nonzero" {
        std::process::exit(73);
    }
    if matches!(mode, "oversized" | "trailing" | "reply_hang") {
        stall();
    }
}
