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


imports_spec = importlib.util.spec_from_file_location(
    'windows_imports', Path(__file__).resolve().parents[1] / 'windows_imports.py')
imports = importlib.util.module_from_spec(imports_spec)
imports_spec.loader.exec_module(imports)


class WindowsImports(unittest.TestCase):
    def test_only_reviewed_names_for_the_specific_executable_are_accepted(self):
        header = "  Image has the following dependencies:\n\n    KERNEL32.dll\n"
        valid = header + "    kernel32.dll\n    user32.dll\n  Summary\n"
        reader = 'complyph-reader.exe'
        self.assertEqual(imports.check_report(reader, valid), ['kernel32.dll', 'user32.dll'])
        with self.assertRaises(ValueError):
            imports.check_report('complyph-ai-network.exe', valid)
        for report in ['', header, header + 'extra.dll\nSummary', header + 'extra.exe\nSummary',
                       header + 'sub/kernel32.dll\nSummary', header + header + 'Summary']:
            with self.subTest(report=report), self.assertRaises(ValueError):
                imports.check_report(reader, report)

    def test_windows_workspace_updater_imports_are_scoped(self):
        report = ("Image has the following dependencies:\n"
                  "KERNEL32.dll\nCRYPT32.dll\nUSER32.dll\nSummary\n")
        updater = 'complyph-updater.exe'
        self.assertEqual(imports.check_report(updater, report),
                         ['crypt32.dll', 'kernel32.dll', 'user32.dll'])
        for name in ['complyph-reader.exe', 'complyph-ai-network.exe']:
            with self.subTest(name=name), self.assertRaises(ValueError):
                imports.check_report(name, report)
        with self.assertRaises(ValueError):
            imports.check_report(updater, report.replace('Summary', 'libcrypto.dll\nSummary'))

    def test_stage_requires_four_executables_and_keeps_runtime_separate(self):
        with tempfile.TemporaryDirectory() as directory:
            stage = Path(directory)
            with self.assertRaises(ValueError):
                imports.check_stage(stage)
            for name in imports.REVIEWED:
                (stage / name).touch()
            (stage / 'OCR').mkdir()
            (stage / 'OCR' / 'pdfium.dll').touch()
            imports.check_stage(stage)
            for name in ['New.EXE', 'test.DLL', 'ComplyPH.exe.local', 'ComplyPH.exe.manifest']:
                (stage / name).touch()
                with self.subTest(name=name), self.assertRaises(ValueError):
                    imports.check_stage(stage)
                (stage / name).unlink()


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
