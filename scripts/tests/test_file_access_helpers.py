"""Exercise the installed test's Windows ACL/junction host before building."""
import importlib.util
import os
from pathlib import Path
import tempfile
import unittest

spec = importlib.util.spec_from_file_location(
    'file_access_installed', Path(__file__).resolve().parents[1] / 'test-file-access-installed.py')
helper = importlib.util.module_from_spec(spec)
spec.loader.exec_module(helper)


@unittest.skipUnless(os.name == 'nt', 'Windows fixture host only')
class WindowsFixtureHost(unittest.TestCase):
    def test_acl_and_junction_helpers_preserve_the_synthetic_target(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            target, link = root / 'SYNTHETIC-target', root / 'SYNTHETIC-link'
            target.mkdir()
            sentinel = target / 'SYNTHETIC-only.txt'
            sentinel.write_bytes(b'SYNTHETIC SENTINEL')
            before = helper.acl(target)
            self.assertIn('D:', before)
            helper.junction(target, link)
            try:
                self.assertEqual((link / sentinel.name).read_bytes(), b'SYNTHETIC SENTINEL')
                self.assertEqual(helper.acl(target), before)
            finally:
                link.rmdir()
            self.assertEqual(sentinel.read_bytes(), b'SYNTHETIC SENTINEL')

    def test_helper_failure_reports_the_child_error(self):
        with self.assertRaisesRegex(RuntimeError, 'SYNTHETIC FIXTURE FAILURE'):
            helper.powershell('throw "SYNTHETIC FIXTURE FAILURE"')


if __name__ == '__main__':
    unittest.main()
