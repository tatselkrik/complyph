"""Exercise fuzz deadlines/seed integrity without installing or launching a fuzzer."""
import importlib.util
from pathlib import Path
import sys
import tempfile
import unittest

SCRIPTS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SCRIPTS))
import reader_fuzz_seeds as seeds

spec = importlib.util.spec_from_file_location('run_reader_fuzz', SCRIPTS / 'run-reader-fuzz.py')
runner = importlib.util.module_from_spec(spec)
spec.loader.exec_module(runner)


class ReaderFuzz(unittest.TestCase):
    def test_reviewed_seeds_are_deterministic_and_version_bound(self):
        self.assertEqual(seeds.verify(), 73)
        self.assertNotEqual(seeds.seeds('synthetic-old'), seeds.seeds('synthetic-new'))

    def test_modified_missing_or_unexpected_seed_is_rejected(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / 'Cargo.toml').write_text('[workspace.package]\nversion="synthetic"\n', encoding='utf-8')
            seeds.verify(root, write=True)
            path = root / 'fuzz/seeds/reader_frames/one-byte'
            original = path.read_bytes()
            path.write_bytes(b'changed')
            with self.assertRaisesRegex(ValueError, 'seed changed'):
                seeds.verify(root)
            path.write_bytes(original)
            path.unlink()
            with self.assertRaisesRegex(ValueError, 'inventory'):
                seeds.verify(root)
            path.write_bytes(original)
            (path.parent / 'unreviewed').write_bytes(b'SYNTHETIC ONLY')
            with self.assertRaisesRegex(ValueError, 'inventory'):
                seeds.verify(root)

    def test_limits_cannot_be_disabled_by_duration(self):
        for seconds in (0, -1, 301):
            with self.assertRaises(ValueError):
                runner.engine_args('fuzzer', 'corpus', 'failures', seconds)
        args = runner.engine_args('fuzzer', 'corpus', 'failures', 20)
        for bound in ('-timeout=5', '-rss_limit_mb=512', '-max_len=16384', '-max_total_time=20'):
            self.assertIn(bound, args)

    def test_parent_deadline_terminates_a_stalled_process_and_keeps_log(self):
        with tempfile.TemporaryDirectory() as directory:
            log = Path(directory) / 'stalled.log'
            with self.assertRaisesRegex(ValueError, 'deadline'):
                runner.bounded_command([sys.executable, '-c',
                                        'import time; print("synthetic", flush=True); time.sleep(30)'],
                                       log, seconds=1)
            self.assertIn(b'synthetic', log.read_bytes())

    def test_nonzero_process_is_not_reported_as_passing(self):
        with tempfile.TemporaryDirectory() as directory:
            with self.assertRaisesRegex(ValueError, 'exited 7'):
                runner.bounded_command([sys.executable, '-c', 'raise SystemExit(7)'],
                                       Path(directory) / 'failed.log', seconds=10)


if __name__ == '__main__':
    unittest.main()
