"""Bounded Linux/ASan protocol smoke campaign using only synthetic seed inputs."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess
import sys

from reader_fuzz_seeds import MAX_CASE, ROOT, TARGETS, verify

PROFILE = 'reader-protocol-fuzz-v1'
RSS_MB = 512
INPUT_SECONDS = 5
BUILD_SECONDS = 600


def bounded_command(command, log, *, seconds, cwd=ROOT, env=None):
    """A parent deadline also bounds stalled builds and libFuzzer startup."""
    with log.open('xb') as output:
        process = subprocess.Popen(command, cwd=cwd, env=env, stdout=output,
                                   stderr=subprocess.STDOUT, start_new_session=os.name == 'posix')
        try:
            code = process.wait(timeout=seconds)
        except subprocess.TimeoutExpired:
            if os.name == 'posix':
                os.killpg(process.pid, signal.SIGKILL)
            else:
                process.kill()
            process.wait()
            raise ValueError(f'Process exceeded its {seconds}-second deadline: {log.name}') from None
    if code:
        raise ValueError(f'Process exited {code}: {log.name}')


def engine_args(binary, corpus, artifacts, seconds):
    if not 1 <= seconds <= 300:
        raise ValueError('Choose 1 to 300 seconds per target.')
    return [str(binary), str(corpus), f'-max_total_time={seconds}',
            f'-timeout={INPUT_SECONDS}', f'-rss_limit_mb={RSS_MB}',
            '-malloc_limit_mb=64', f'-max_len={MAX_CASE}',
            '-seed=20261212', '-print_final_stats=1',
            f'-artifact_prefix={artifacts}{os.sep}']


def copy_cases(target, destination):
    count = 0
    for label in ('seeds', 'regressions'):
        directory = ROOT / 'fuzz' / label / target
        if not directory.exists():
            continue
        for path in sorted(directory.iterdir()):
            if path.is_symlink() or not path.is_file() or path.stat().st_size > MAX_CASE:
                raise ValueError('Only bounded regular synthetic inputs can enter the corpus.')
            shutil.copyfile(path, destination / f'{label}-{path.name}')
            count += 1
    if not count:
        raise ValueError(f'No seed cases for {target}.')
    return count


def lock_hashes():
    return {name: hashlib.sha256((ROOT / name).read_bytes()).hexdigest()
            for name in ('Cargo.lock', 'fuzz/Cargo.lock')}


def run(output, seconds, report):
    if sys.platform != 'linux':
        raise ValueError('Run the ASan campaign on Linux; stable seed replay supports Windows.')
    verify()
    config = json.loads((ROOT / 'fuzz' / 'toolchain.json').read_text(encoding='utf-8'))
    report.update(toolchain=config, lock_sha256=lock_hashes(), seeds_verified=True)
    env = dict(os.environ, CARGO_NET_OFFLINE='true', CARGO_INCREMENTAL='0')
    # cargo-fuzz supplies coverage/sanitizer flags; ambient flags must not replace them.
    env.pop('RUSTFLAGS', None)
    env.pop('CARGO_ENCODED_RUSTFLAGS', None)
    bounded_command(['cargo', 'fuzz', '--version'], output / 'cargo-fuzz-version.log',
                    seconds=30, env=env)
    version = (output / 'cargo-fuzz-version.log').read_text(encoding='utf-8').strip()
    if version != 'cargo-fuzz ' + config['cargo_fuzz']:
        raise ValueError('Install the exact cargo-fuzz version in fuzz/toolchain.json.')
    bounded_command(['cargo', 'metadata', '--manifest-path', 'fuzz/Cargo.toml',
                     '--locked', '--offline', '--format-version', '1'],
                    output / 'locked-metadata.log', seconds=60, env=env)
    build_dir = ROOT / 'target' / 'reader-fuzz'
    # cargo-fuzz has no --locked option. Validate the lock first, build offline,
    # then require both lock hashes to remain identical, including on failure.
    try:
        bounded_command(['cargo', '+' + config['nightly'], 'fuzz', 'build',
                         '--fuzz-dir', 'fuzz', '--features', 'fuzzing',
                         '--sanitizer', 'address', '--target', config['target'],
                         '--target-dir', str(build_dir), '--codegen-units', '16'],
                        output / 'build.log', seconds=BUILD_SECONDS, env=env)
    finally:
        if lock_hashes() != report['lock_sha256']:
            raise ValueError('Fuzz build changed a reviewed lockfile.')
    for target in TARGETS:
        target_dir = output / target
        target_dir.mkdir()
        corpus = target_dir / 'corpus'
        corpus.mkdir()
        artifacts = target_dir / 'failures'
        artifacts.mkdir()
        entry = {'target': target, 'initial_cases': copy_cases(target, corpus), 'status': 'running'}
        report['targets'].append(entry)
        binary = build_dir / config['target'] / 'release' / target
        log = target_dir / 'engine.log'
        bounded_command(engine_args(binary, corpus, artifacts, seconds), log,
                        seconds=seconds + 30, env=env)
        text = log.read_text(encoding='utf-8', errors='replace')
        executions = re.search(r'stat::number_of_executed_units:\s*(\d+)', text)
        if not executions or int(executions[1]) == 0 or 'DONE' not in text:
            raise ValueError(f'No completed fuzz campaign evidence for {target}.')
        if any(artifacts.iterdir()):
            raise ValueError(f'Saved failure inputs need investigation for {target}.')
        entry.update(status='passed', executions=int(executions[1]),
                     final_cases=sum(1 for p in corpus.iterdir() if p.is_file()))
        print(f"{target}: {entry['executions']} executions, no saved failure.", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--seconds', type=int, default=20, help='1–300 seconds per target (default 20).')
    parser.add_argument('--output-directory', type=Path, required=True, help='A new evidence directory.')
    args = parser.parse_args()
    if not 1 <= args.seconds <= 300:
        parser.error('--seconds must be between 1 and 300')
    output = args.output_directory.resolve()
    output.mkdir(parents=True, exist_ok=False)
    report = dict(profile=PROFILE, status='running', seconds_per_target=args.seconds,
                  max_input_bytes=MAX_CASE, rss_limit_mb=RSS_MB, input_timeout_seconds=INPUT_SECONDS,
                  sanitizer='address', targets=[], native_parsers_exercised=False)
    try:
        run(output, args.seconds, report)
        report['status'] = 'passed'
    except (OSError, ValueError, KeyError, TypeError) as error:
        report.update(status='failed', error=str(error))
        print(f'Fuzz campaign failed: {error}; inspect {output}', file=sys.stderr)
    finally:
        (output / 'summary.json').write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    return 0 if report['status'] == 'passed' else 1


if __name__ == '__main__':
    sys.exit(main())
