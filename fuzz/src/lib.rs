//! Synthetic, memory-only protocol oracles shared by fuzzing and stable replay.
pub mod metadata;

use complyph_reader::protocol::{self, Handshake, Probe, Ready, Reply, Startup};
use serde::{Serialize, de::DeserializeOwned};
use std::io::{self, Cursor, Write};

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
    typed::<Handshake>(data);
    typed::<Reply>(data);
    typed::<Probe>(data);
    typed::<Startup>(data);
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
