//! Synthetic, memory-only protocol oracles shared by fuzzing and stable replay.
pub mod metadata;

use complyph_reader::protocol::{self, Handshake, Probe, Ready, Reply, Startup};
use serde::{Serialize, de::DeserializeOwned};
use std::io::{self, Cursor, Read, Write};

pub const MAX_CASE: usize = 16 * 1024;

/// Check the wire format against an independent length/consumption oracle.
pub fn frames(data: &[u8]) {
    if data.len() > MAX_CASE {
        return;
    }
    for max in [0, 1, 64, protocol::MAX_READY] {
        let mut reader = Cursor::new(data);
        let result = protocol::read_bytes(max, &mut reader);
        if data.len() < 4 {
            assert!(result.is_err(), "incomplete header accepted");
        } else {
            let length = u32::from_le_bytes(data[..4].try_into().unwrap()) as usize;
            if length > max {
                assert!(result.is_err(), "oversize frame accepted");
                assert_eq!(reader.position(), 4, "oversize payload was consumed");
            } else if length > data.len() - 4 {
                assert!(result.is_err(), "truncated frame accepted");
            } else {
                assert_eq!(result.unwrap(), &data[4..4 + length]);
                assert_eq!(reader.position() as usize, 4 + length);
            }
        }

        let mut encoded = Vec::new();
        let result = protocol::write_bytes(data, max, &mut encoded);
        if data.len() > max {
            assert!(result.is_err());
            assert!(encoded.is_empty(), "oversize output wrote a header");
        } else {
            result.unwrap();
            assert_eq!(&encoded[..4], &(data.len() as u32).to_le_bytes());
            assert_eq!(&encoded[4..], data);
            assert_eq!(protocol::read_bytes(max, &encoded[..]).unwrap(), data);
            // A short or zero-capacity pipe must return an error, never loop.
            for capacity in [0, 2, encoded.len() - 1] {
                let mut writer = ShortWriter {
                    remaining: capacity,
                };
                assert!(protocol::write_bytes(data, max, &mut writer).is_err());
            }
        }
    }
    // Treat part of the input as a valid payload even when its original
    // header was malformed. The last two bytes select the fault position.
    let payload = &data[..data.len().min(protocol::MAX_READY)];
    let selector = data
        .iter()
        .rev()
        .take(2)
        .fold(0usize, |n, b| (n << 8) | usize::from(*b));
    let fault = selector % (payload.len() + 4);
    fragmented_frames(payload, fault);
    fragmented_writes(payload, fault);
    typed::<Handshake>(data);
    typed::<Reply>(data);
    typed::<Probe>(data);
    typed::<Startup>(data);
}

// A single injected error is followed by readable bytes. Only Interrupted
// may be retried. Short reads must never consume the next frame.
struct Fragmented<'a> {
    bytes: &'a [u8],
    position: usize,
    fault: usize,
    error: Option<io::ErrorKind>,
}

impl Read for Fragmented<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.position == self.fault
            && let Some(kind) = self.error.take()
        {
            return Err(kind.into());
        }
        let end = if self.error.is_some() {
            self.fault
        } else {
            self.bytes.len()
        };
        let n = buf.len().min(3).min(end - self.position);
        buf[..n].copy_from_slice(&self.bytes[self.position..self.position + n]);
        self.position += n;
        Ok(n)
    }
}

fn fragmented_frames(payload: &[u8], fault: usize) {
    let mut wire = (payload.len() as u32).to_le_bytes().to_vec();
    wire.extend_from_slice(payload);
    wire.extend_from_slice(b"\x02\0\0\0OK");
    for kind in [io::ErrorKind::Interrupted, io::ErrorKind::BrokenPipe] {
        let mut stream = Fragmented {
            bytes: &wire,
            position: 0,
            fault,
            error: Some(kind),
        };
        let result = protocol::read_bytes(protocol::MAX_READY, &mut stream);
        assert!(stream.error.is_none(), "fault was never reached");
        if kind == io::ErrorKind::Interrupted {
            assert_eq!(result.unwrap(), payload);
            assert_eq!(stream.position, payload.len() + 4);
            assert_eq!(protocol::read_bytes(2, &mut stream).unwrap(), b"OK");
            assert_eq!(stream.position, wire.len());
        } else {
            assert!(result.is_err());
            assert_eq!(stream.position, fault);
        }
    }
}

// The sink accepts bytes again after one fault. A retry of a permanent
// error would therefore appear to succeed unless we check the exact prefix.
struct FragmentedWriter {
    bytes: Vec<u8>,
    fault: usize,
    response: Option<io::Result<usize>>,
}

impl Write for FragmentedWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.bytes.len() == self.fault
            && let Some(response) = self.response.take()
        {
            return response;
        }
        let mut count = buf.len().min(3);
        if self.response.is_some() {
            count = count.min(self.fault - self.bytes.len());
        }
        self.bytes.extend_from_slice(&buf[..count]);
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn fragmented_writes(payload: &[u8], fault: usize) {
    let mut expected = (payload.len() as u32).to_le_bytes().to_vec();
    expected.extend_from_slice(payload);
    for (response, retry) in [
        (Err(io::ErrorKind::Interrupted.into()), true),
        (Err(io::ErrorKind::BrokenPipe.into()), false),
        (Ok(0), false),
    ] {
        let mut writer = FragmentedWriter {
            bytes: Vec::with_capacity(expected.len() + 6),
            fault,
            response: Some(response),
        };
        let result = protocol::write_bytes(payload, protocol::MAX_READY, &mut writer);
        assert!(writer.response.is_none(), "write fault was never reached");
        if retry {
            result.unwrap();
            assert_eq!(writer.bytes, expected);
            protocol::write_bytes(b"OK", 2, &mut writer).unwrap();
            assert_eq!(&writer.bytes[..expected.len()], expected);
            assert_eq!(&writer.bytes[expected.len()..], b"\x02\0\0\0OK");
        } else {
            assert!(result.is_err());
            assert_eq!(writer.bytes, expected[..fault]);
        }
    }
}

fn typed<T: DeserializeOwned + Serialize>(data: &[u8]) {
    // Exercise typed decoding of both an arbitrary frame and raw JSON seeds.
    let mut reader = Cursor::new(data);
    if let Ok(value) = protocol::read_json::<T>(protocol::MAX_READY, &mut reader) {
        canonical(&value);
        assert!(reader.position() as usize <= data.len());
    }
    if let Ok(value) = serde_json::from_slice::<T>(data) {
        canonical(&value);
    }
}

fn canonical<T: DeserializeOwned + Serialize>(value: &T) {
    let json = serde_json::to_vec(value).unwrap();
    // Escaping/defaults can expand a small input; only roundtrip bounded output.
    if json.len() <= protocol::MAX_READY {
        let mut encoded = Vec::new();
        protocol::write_json(value, protocol::MAX_READY, &mut encoded).unwrap();
        assert_eq!(&encoded[4..], json);
        let decoded: T = protocol::read_json(protocol::MAX_READY, &encoded[..]).unwrap();
        assert_eq!(serde_json::to_vec(&decoded).unwrap(), json);
        assert!(protocol::write_json(value, protocol::MAX_READY, FlushError).is_err());
    }
}

struct ShortWriter {
    remaining: usize,
}

impl Write for ShortWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let written = bytes.len().min(self.remaining);
        self.remaining -= written;
        Ok(written)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct FlushError;
impl Write for FlushError {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Err(io::Error::new(io::ErrorKind::BrokenPipe, "synthetic pipe"))
    }
}

/// Exercise arbitrary proofs, then invalidate one control on an accepted proof.
pub fn readiness(data: &[u8]) {
    if data.len() > MAX_CASE {
        return;
    }
    let Ok(proof) = serde_json::from_slice::<Ready>(data) else {
        return;
    };
    canonical(&proof);
    for ocr in [false, true] {
        if !proof.valid(ocr) {
            continue;
        }
        assert!(!proof.valid(!ocr), "OCR mode mismatch accepted");
        // Landlock is an optional extra layer, not a required proof control.
        let mut optional = proof.clone();
        optional.additional_landlock = !optional.additional_landlock;
        assert!(optional.valid(ocr));
        for control in 0..10 {
            let mut changed = proof.clone();
            let required = match control {
                0 => &mut changed.private_read_denied,
                1 => &mut changed.private_write_denied,
                2 => &mut changed.file_creation_denied,
                3 => &mut changed.tcp_denied,
                4 => &mut changed.udp_denied,
                5 => &mut changed.child_process_denied,
                6 => &mut changed.parent_impersonation_denied,
                7 => &mut changed.lpac_all_packages_denied,
                8 => &mut changed.private_desktop_verified,
                _ => &mut changed.ocr_prepared,
            };
            *required = !*required;
            assert!(!changed.valid(ocr), "control {control} was not required");
        }
        for control in 0..4 {
            let mut changed = proof.clone();
            let required = match control {
                0 => &mut changed.profile,
                1 => &mut changed.version,
                2 => &mut changed.mechanism,
                _ => &mut changed.network_probe,
            };
            required.push_str("-synthetic-invalid");
            assert!(!changed.valid(ocr), "identity control {control} ignored");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::Path};

    fn replay(directory: &str, run: fn(&[u8])) -> usize {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join(directory);
        if !directory.exists() {
            return 0;
        }
        let mut count = 0;
        for entry in fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            assert!(path.is_file());
            let bytes = fs::read(path).unwrap();
            assert!(bytes.len() <= MAX_CASE);
            run(&bytes);
            count += 1;
        }
        count
    }

    #[test]
    fn replay_committed_seeds_and_regressions() {
        assert!(replay("seeds/reader_frames", frames) >= 12);
        assert!(replay("seeds/reader_readiness", readiness) >= 8);
        replay("regressions/reader_frames", frames);
        replay("regressions/reader_readiness", readiness);
    }

    #[test]
    fn healthy_seed_reaches_acceptance_and_all_required_controls() {
        let platform = if cfg!(windows) { "windows" } else { "linux" };
        let probes: &[&str] = if cfg!(windows) {
            &["socket", "winsock"]
        } else {
            &["socket"]
        };
        for probe in probes {
            for ocr in [false, true] {
                let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
                    "seeds/reader_readiness/{platform}-{probe}-ocr-{ocr}.json"
                ));
                let bytes = fs::read(path).unwrap();
                let proof: Ready = serde_json::from_slice(&bytes).unwrap();
                assert!(
                    proof.valid(ocr),
                    "seed must match the reader version/platform"
                );
                readiness(&bytes);
            }
        }
    }

    #[test]
    fn injected_io_faults_cover_header_body_and_last_byte() {
        for length in 0..=64 {
            let payload: Vec<_> = (0..length).map(|i| i as u8).collect();
            for fault in 0..length + 4 {
                fragmented_frames(&payload, fault);
                fragmented_writes(&payload, fault);
            }
        }
        let largest: Vec<_> = (0..protocol::MAX_READY).map(|i| i as u8).collect();
        for fault in [0, 3, 4, largest.len() + 3] {
            fragmented_frames(&largest, fault);
            fragmented_writes(&largest, fault);
        }
    }

    #[test]
    fn frame_boundaries_trailing_data_and_small_writes() {
        for length in [
            0,
            1,
            63,
            64,
            65,
            protocol::MAX_READY,
            protocol::MAX_READY + 1,
        ] {
            let mut frame = (length as u32).to_le_bytes().to_vec();
            frame.resize(4 + length, 0x53);
            frame.extend_from_slice(b"SYNTHETIC TRAILING DATA");
            frames(&frame);
            frame.truncate(4 + length.saturating_sub(1));
            frames(&frame);
        }
    }

    #[test]
    fn unknown_and_duplicate_proof_fields_are_rejected() {
        let source = include_bytes!("../seeds/reader_readiness/linux-socket-ocr-false.json");
        let mut value: serde_json::Value = serde_json::from_slice(source).unwrap();
        value["unexpected"] = true.into();
        assert!(serde_json::from_value::<Ready>(value).is_err());
        let mut duplicate = source[..source.len() - 2].to_vec();
        duplicate.extend_from_slice(b",\"profile\":\"duplicate\"}");
        assert!(serde_json::from_slice::<Ready>(&duplicate).is_err());
    }
}
