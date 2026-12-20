use super::*;
use std::{io::Write, sync::mpsc, thread};

#[test]
fn concurrent_edits_during_comparison_are_refused_on_both_sides_of_the_cursor() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("SYNTHETIC-edit.docx");
    let alias = temp.path().join("SYNTHETIC-other-name.docx");
    let mut expected = vec![b'A'; 96 * 1024 + 17];
    fs::write(&path, &expected).unwrap();
    fs::hard_link(&path, &alias).unwrap();
    let modified = path.metadata().unwrap().modified().unwrap();
    for target in [&path, &alias] {
        for (boundary, offset) in [
            (0, 65536),
            (0, 0),
            (1, 32767),
            (2, expected.len() - 1),
            (3, 32768),
        ] {
            let byte = expected[offset] ^ 1;
            let mut edited = false;
            let previous = change_time(&fs::File::open(&path).unwrap()).unwrap();
            let result = snapshot_with_observer(
                &path,
                || {},
                |index| {
                    if index != boundary {
                        return;
                    }
                    thread::scope(|scope| {
                        scope
                            .spawn(|| {
                                // Make the test exercise a distinct filesystem clock tick even
                                // on fast runners. A same-tick edit is outside this guarantee.
                                let started = Instant::now();
                                loop {
                                    let mut writer =
                                        fs::OpenOptions::new().write(true).open(target).unwrap();
                                    writer
                                        .seek(std::io::SeekFrom::Start(offset as u64))
                                        .unwrap();
                                    writer.write_all(&[byte]).unwrap();
                                    writer
                                        .set_times(fs::FileTimes::new().set_modified(modified))
                                        .unwrap();
                                    drop(writer);
                                    if change_time(&fs::File::open(target).unwrap()).unwrap()
                                        != previous
                                    {
                                        break;
                                    }
                                    assert!(
                                        started.elapsed() < Duration::from_secs(5),
                                        "Change time did not advance"
                                    );
                                    thread::sleep(Duration::from_millis(2));
                                }
                            })
                            .join()
                            .unwrap();
                    });
                    edited = true;
                },
            );
            assert!(edited);
            assert_eq!(path.metadata().unwrap().modified().unwrap(), modified);
            assert!(
                matches!(result, Err(WorkspaceError::InvalidDocument(_))),
                "Accepted edit at {offset} after comparing chunk {boundary}"
            );
            expected[offset] = byte;
            let stable = document_snapshot(&path).unwrap();
            assert_eq!(stable.bytes, expected);
            assert_eq!(stable.sha256, format!("{:x}", Sha256::digest(&expected)));
        }
    }
}

#[test]
fn same_metadata_replacement_cannot_be_accepted_as_the_opened_document() {
    let temp = tempfile::tempdir().unwrap();
    let original = temp.path().join("SYNTHETIC-original.docx");
    let replacement = temp.path().join("SYNTHETIC-replacement.docx");
    fs::write(&original, b"SYNTHETIC-A").unwrap();
    fs::write(&replacement, b"SYNTHETIC-B").unwrap();
    let modified = original.metadata().unwrap().modified().unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(&replacement)
        .unwrap()
        .set_times(std::fs::FileTimes::new().set_modified(modified))
        .unwrap();
    assert_eq!(
        original.metadata().unwrap().len(),
        replacement.metadata().unwrap().len()
    );
    assert_eq!(
        original.metadata().unwrap().modified().unwrap(),
        replacement.metadata().unwrap().modified().unwrap()
    );

    let result = snapshot_after_read(&original, || {
        fs::rename(&original, temp.path().join("SYNTHETIC-retained.docx")).unwrap();
        fs::rename(&replacement, &original).unwrap();
    });
    assert!(
        result.is_err(),
        "A replacement with matching metadata was accepted"
    );
}

#[test]
fn synchronized_writer_changes_are_refused_and_a_stable_retry_recovers() {
    let temp = tempfile::tempdir().unwrap();
    let wait = Duration::from_secs(10);
    for round in 0..16 {
        for change in [
            "append",
            "truncate",
            "overwrite",
            "replace",
            "remove",
            "restored",
            "alias",
        ] {
            let path = temp.path().join(format!("SYNTHETIC-{round}-{change}.docx"));
            let original = b"SYNTHETIC-A";
            let updated = b"SYNTHETIC-B";
            fs::write(&path, original).unwrap();
            let modified = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
            let set_time = |path: &Path, modified| {
                fs::OpenOptions::new()
                    .write(true)
                    .open(path)
                    .unwrap()
                    .set_times(fs::FileTimes::new().set_modified(modified))
                    .unwrap();
            };
            set_time(&path, modified);
            let (release, start) = mpsc::channel();
            let (finished, done) = mpsc::channel();
            thread::scope(|scope| {
                let path = &path;
                let worker = scope.spawn(move || {
                    start
                        .recv_timeout(wait)
                        .expect("Snapshot did not reach validation boundary");
                    match change {
                        "append" => fs::OpenOptions::new()
                            .append(true)
                            .open(path)
                            .unwrap()
                            .write_all(b" EXTRA")
                            .unwrap(),
                        "truncate" => fs::OpenOptions::new()
                            .write(true)
                            .open(path)
                            .unwrap()
                            .set_len(3)
                            .unwrap(),
                        "overwrite" => {
                            fs::write(path, updated).unwrap();
                            set_time(path, modified + Duration::from_secs(2));
                        }
                        "restored" | "alias" => {
                            let target = if change == "alias" {
                                let alias = path.with_extension("alias");
                                fs::hard_link(path, &alias).unwrap();
                                alias
                            } else {
                                path.to_owned()
                            };
                            let mut writer =
                                fs::OpenOptions::new().write(true).open(&target).unwrap();
                            writer.write_all(updated).unwrap();
                            drop(writer);
                            set_time(&target, modified);
                            assert_eq!(path.metadata().unwrap().modified().unwrap(), modified);
                            assert_eq!(fs::read(path).unwrap(), updated);
                        }
                        "replace" => {
                            let replacement = path.with_extension("replacement");
                            fs::write(&replacement, updated).unwrap();
                            set_time(&replacement, modified);
                            fs::rename(path, path.with_extension("retained")).unwrap();
                            fs::rename(replacement, path).unwrap();
                        }
                        "remove" => fs::remove_file(path).unwrap(),
                        _ => unreachable!(),
                    }
                    finished.send(()).unwrap();
                });
                // Coordinate a real competing thread during the snapshot's
                // validation window, before byte and metadata/ID checks.
                let result = snapshot_after_read(path, || {
                    release.send(()).unwrap();
                    done.recv_timeout(wait)
                        .expect("Synthetic writer did not finish");
                });
                worker.join().unwrap();
                match result {
                    Err(WorkspaceError::InvalidDocument(_)) if change != "remove" => {}
                    Err(WorkspaceError::Io(error)) if change == "remove" => {
                        assert_eq!(error.kind(), std::io::ErrorKind::NotFound)
                    }
                    result => panic!(
                        "Round {round}/{change}: unexpected snapshot outcome {}",
                        if result.is_ok() {
                            "accepted changed input"
                        } else {
                            "unrelated error"
                        }
                    ),
                }
            });
            fs::write(&path, updated).unwrap();
            let recovered = document_snapshot(&path).unwrap();
            assert_eq!(recovered.bytes, updated);
            assert_eq!(recovered.sha256, format!("{:x}", Sha256::digest(updated)));
            assert_eq!(fs::read(&path).unwrap(), updated);
        }
    }
    eprintln!(
        "Concurrent snapshot validation passed: 16 rounds, seven changes, 112 refusals and stable retries"
    );
}

#[test]
fn restored_time_edits_at_chunk_boundaries_and_in_the_tail_are_refused() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("SYNTHETIC-long.pdf");
    let mut expected = vec![b'A'; 96 * 1024 + 13];
    fs::write(&path, &expected).unwrap();
    let modified = path.metadata().unwrap().modified().unwrap();
    for index in [0, 32767, 32768, 65536, expected.len() - 1] {
        let result = snapshot_after_read(&path, || {
            let mut file = fs::OpenOptions::new().write(true).open(&path).unwrap();
            file.seek(std::io::SeekFrom::Start(index as u64)).unwrap();
            file.write_all(b"B").unwrap();
            file.set_times(fs::FileTimes::new().set_modified(modified))
                .unwrap();
        });
        assert_eq!(path.metadata().unwrap().modified().unwrap(), modified);
        assert!(matches!(result, Err(WorkspaceError::InvalidDocument(_))));
        expected[index] = b'B';
        let stable = document_snapshot(&path).unwrap();
        assert_eq!(stable.bytes, expected);
        assert_eq!(stable.sha256, format!("{:x}", Sha256::digest(&expected)));
    }
}

#[test]
fn byte_comparison_refuses_edits_even_with_a_frozen_change_clock() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("SYNTHETIC-tick.pdf");
    let mut contents = vec![b'A'; 65537];
    fs::write(&path, &contents).unwrap();
    let modified = path.metadata().unwrap().modified().unwrap();
    for offset in [0, 32767, 32768, 65536] {
        contents[offset] = b'B';
        let snapshot = snapshot_with_clock(
            &path,
            || {
                let mut writer = fs::OpenOptions::new().write(true).open(&path).unwrap();
                writer
                    .seek(std::io::SeekFrom::Start(offset as u64))
                    .unwrap();
                writer.write_all(b"B").unwrap();
                writer.set_modified(modified).unwrap();
            },
            |_| {},
            |_| Ok(0),
        );
        assert_eq!(path.metadata().unwrap().modified().unwrap(), modified);
        assert!(matches!(snapshot, Err(WorkspaceError::InvalidDocument(_))));
        let stable = snapshot_with_clock(&path, || {}, |_| {}, |_| Ok(0)).unwrap();
        assert_eq!(stable.bytes, contents);
    }
}
