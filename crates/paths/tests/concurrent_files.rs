//! Finite local-filesystem contention tests. All inputs and targets are synthetic.
use std::{fs, sync::mpsc, thread, time::Duration};

const WORKERS: usize = 4;
const ROUNDS: usize = 16;
const WAIT: Duration = Duration::from_secs(10);

fn contend<T: Send>(action: impl Fn(usize) -> T + Sync) -> Vec<T> {
    thread::scope(|scope| {
        let (ready, readiness) = mpsc::channel();
        let mut releases = Vec::new();
        let mut workers = Vec::new();
        for id in 0..WORKERS {
            let action = &action;
            let ready = ready.clone();
            let (release, start) = mpsc::channel();
            releases.push(release);
            workers.push(scope.spawn(move || {
                ready.send(()).unwrap();
                start
                    .recv_timeout(WAIT)
                    .expect("Contender was not released");
                action(id)
            }));
        }
        drop(ready);
        for _ in 0..WORKERS {
            readiness
                .recv_timeout(WAIT)
                .expect("Contender did not become ready");
        }
        for release in releases {
            release.send(()).unwrap();
        }
        workers
            .into_iter()
            .map(|worker| worker.join().unwrap())
            .collect()
    })
}

#[test]
fn competing_verified_copies_have_one_winner_and_never_overwrite_it() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("SYNTHETIC-source.bin");
    let bytes: Vec<_> = (0..128 * 1024).map(|offset| (offset % 251) as u8).collect();
    fs::write(&source, &bytes).unwrap();
    for round in 0..ROUNDS {
        let target = temp.path().join(format!("SYNTHETIC-copy-{round}.bin"));
        let results =
            contend(|_| complyph_paths::verified_copy(&source, &target, bytes.len() as u64));
        let successes: Vec<_> = results.into_iter().filter_map(Result::ok).collect();
        assert_eq!(
            successes.len(),
            1,
            "Round {round}: expected one exclusive destination creator"
        );
        assert_eq!(fs::read(&target).unwrap(), bytes);
        assert_eq!(fs::read(&source).unwrap(), bytes);
        assert_eq!(
            complyph_paths::FileIdentity::of(successes[0].file()).unwrap(),
            complyph_paths::FileIdentity::at(&target).unwrap()
        );
        assert!(complyph_paths::verified_copy(&source, &target, bytes.len() as u64).is_err());
        assert_eq!(
            fs::read(&target).unwrap(),
            bytes,
            "A refused copy overwrote the winner"
        );
        drop(successes);
        // Positive control: the copy's retained handles must be released.
        fs::remove_file(&target).unwrap();
        drop(complyph_paths::verified_copy(&source, &target, bytes.len() as u64).unwrap());
        assert_eq!(fs::read(&target).unwrap(), bytes);
    }
    eprintln!(
        "Concurrent copy profile passed: {ROUNDS} rounds, {WORKERS} contenders, one winner per round"
    );
}

#[cfg(windows)]
#[test]
fn concurrent_content_writes_and_opened_path_replacement_require_release() {
    for round in 0..ROUNDS {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("SYNTHETIC-pinned.bin");
        let bytes = format!("SYNTHETIC retained file generation {round}").into_bytes();
        fs::write(&source, &bytes).unwrap();
        let aliases: Vec<_> = (0..WORKERS)
            .map(|id| temp.path().join(format!("SYNTHETIC-alias-{id}.bin")))
            .collect();
        for alias in &aliases {
            fs::hard_link(&source, alias).unwrap();
        }
        let guard = complyph_paths::read_file(&source).unwrap();
        let outcomes = contend(|id| {
            let moved = temp.path().join(format!("SYNTHETIC-moved-{id}.bin"));
            [
                fs::write(&source, b"SYNTHETIC unexpected canonical write"),
                fs::write(&aliases[id], b"SYNTHETIC unexpected alias write"),
                fs::rename(&source, &moved),
                fs::remove_file(&source),
            ]
        });
        for (id, outcome) in outcomes.into_iter().enumerate() {
            for (operation_id, operation) in outcome.into_iter().enumerate() {
                let label = [
                    "canonical write",
                    "alias write",
                    "opened path rename",
                    "opened path delete",
                ][operation_id];
                let error = match operation {
                    Err(error) => error,
                    Ok(()) => panic!(
                        "Round {round}, contender {id}: {label} succeeded while file was pinned"
                    ),
                };
                assert_eq!(
                    error.raw_os_error(),
                    Some(32),
                    "Expected sharing violation, not unrelated permissions: {error}"
                );
            }
        }
        assert_eq!(fs::read(&source).unwrap(), bytes);
        for alias in &aliases {
            assert_eq!(fs::read(alias).unwrap(), bytes);
        }
        // A spare hard-link name may be renamed independently on Windows. That
        // must not release the content lease on the file's opened identity.
        let spare = temp.path().join("SYNTHETIC-spare-renamed.bin");
        match fs::rename(&aliases[WORKERS - 1], &spare) {
            Ok(()) => {
                assert_eq!(fs::read(&spare).unwrap(), bytes);
                assert_eq!(
                    fs::write(&spare, b"SYNTHETIC unexpected renamed-alias write")
                        .unwrap_err()
                        .raw_os_error(),
                    Some(32)
                );
            }
            Err(error) => assert_eq!(error.raw_os_error(), Some(32)),
        }
        assert_eq!(
            complyph_paths::FileIdentity::of(guard.file()).unwrap(),
            complyph_paths::FileIdentity::at(&source).unwrap()
        );
        assert_eq!(fs::read(&source).unwrap(), bytes);
        drop(guard);
        fs::write(&aliases[0], b"SYNTHETIC permitted after release").unwrap();
        assert_eq!(
            fs::read(&source).unwrap(),
            b"SYNTHETIC permitted after release"
        );
        fs::remove_file(&aliases[1]).unwrap();
        fs::rename(
            &aliases[2],
            temp.path().join("SYNTHETIC-released-alias.bin"),
        )
        .unwrap();
        fs::rename(&source, temp.path().join("SYNTHETIC-released-source.bin")).unwrap();
    }
    eprintln!(
        "Windows pinned-file profile passed: {ROUNDS} rounds, {WORKERS} contenders, four refused operations per contender and successful release controls"
    );
}
