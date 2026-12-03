"""Bounded synthetic startup investigation; every failed attempt fails the run."""
import datetime as dt
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

from verify_ocr_runtime import imports

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / 'dist/reader-startup-diagnostics'
REPEATS = 8


def command(args, log, timeout):
    with (OUTPUT / log).open('w', encoding='utf-8') as output:
        try:
            result = subprocess.run(args, cwd=ROOT, stdout=output,
                                    stderr=subprocess.STDOUT, timeout=timeout)
            return result.returncode
        except subprocess.TimeoutExpired:
            output.write('\nDiagnostic deadline exceeded.\n')
            return -100


def build(phase, workspace):
    args = ['cargo', 'test'] + (['--workspace'] if workspace else
                              ['-p', 'complyph-reader', '--test', 'isolation'])
    args += ['--locked', '--no-run', '--message-format=json']
    stdout = OUTPUT / (phase + '-build.jsonl')
    with stdout.open('w', encoding='utf-8') as output, \
            (OUTPUT / (phase + '-build.log')).open('w', encoding='utf-8') as errors:
        result = subprocess.run(args, cwd=ROOT, stdout=output, stderr=errors, timeout=600)
    if result.returncode:
        raise RuntimeError(phase + ' build failed; inspect the preserved log')
    artifacts = []
    for line in stdout.read_text(encoding='utf-8').splitlines():
        message = json.loads(line)
        if (message.get('reason') == 'compiler-artifact'
                and 'complyph-reader' in message['package_id']
                and message.get('executable')):
            artifacts.append(message)
    tests = [a for a in artifacts if a['target']['name'] == 'isolation']
    readers = [a for a in artifacts if a['target']['name'] == 'complyph-reader'
               and not a['profile']['test']]
    assert len(tests) == len(readers) == 1, 'Unexpected Cargo reader artifacts'
    image = Path(readers[0]['executable']).read_bytes()
    direct = imports(image)
    assert 'USERENV.DLL' not in direct, 'Broker-only DLL became a static worker import'
    return Path(tests[0]['executable']), {
        'phase': phase, 'reader_bytes': len(image),
        'reader_sha256': hashlib.sha256(image).hexdigest(), 'direct_imports': direct,
    }


def main():
    assert os.name == 'nt' and os.environ.get('GITHUB_ACTIONS') == 'true'
    assert os.environ.get('COMPLYPH_REQUIRE_READER_OCR') == '1'
    assert Path(os.environ['COMPLYPH_OCR_DIR']).is_dir()
    OUTPUT.mkdir(parents=True, exist_ok=True)
    started = dt.datetime.now(dt.timezone.utc)
    results, images, errors = [], [], []
    for phase, workspace in [('reader_graph', False), ('workspace_graph', True)]:
        try:
            test, image = build(phase, workspace)
            images.append(image)
            # Execute the exact built test binary directly. Running Cargo again
            # would resolve the narrow feature graph and lose the comparison.
            attempts = [('suite', [str(test), '--nocapture', '--test-threads=2'])]
            attempts += [('concurrent-' + str(index), [str(test), '--exact',
                         'concurrent_readers_keep_public_runtimes_and_denials_isolated',
                         '--nocapture']) for index in range(REPEATS)]
            for name, args in attempts:
                log = phase + '-' + name + '.log'
                code = command(args, log, 180)
                results.append({'phase': phase, 'case': name,
                                'exit_code': code, 'passed': code == 0, 'log': log})
                print(phase, name, 'passed' if code == 0 else 'FAILED', flush=True)
        except (AssertionError, OSError, RuntimeError, subprocess.TimeoutExpired) as error:
            errors.append({'phase': phase, 'error': str(error)})
    report = {
        'profile': 'reader-startup-diagnostics-v1', 'release_eligible': False,
        'source_commit': os.environ['GITHUB_SHA'], 'synthetic_only': True,
        'started_at': started.isoformat(), 'finished_at': dt.datetime.now(dt.timezone.utc).isoformat(),
        'stress_repetitions_per_graph': REPEATS, 'concurrent_launches_per_stress_case': 12,
        'cross_process_probes_per_suite': 4, 'expected_concurrent_probes': 224,
        'profile_coordination': 'per-user-global-mutex-v1',
        'builds': images, 'cases': results, 'errors': errors,
        'all_passed': not errors and len(results) == 2 * (REPEATS + 1)
                      and all(item['passed'] for item in results),
        'startup_root_cause_confirmed': False,
    }
    if not report['all_passed']:
        # AppModel operational events from this disposable runner can explain
        # lowbox creation failures. Never query Security/authentication logs.
        report['appmodel_event_exit_code'] = command([
            'wevtutil.exe', 'qe', 'Microsoft-Windows-AppModel-Runtime/Admin',
            '/q:*[System[TimeCreated[timediff(@SystemTime) <= 600000]]]',
            '/c:32', '/rd:true', '/f:xml', '/uni:true',
        ], 'appmodel-events.xml', 15)
    (OUTPUT / 'summary.json').write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(json.dumps(report, indent=2))
    return 0 if report['all_passed'] else 1


if __name__ == '__main__':
    sys.exit(main())
