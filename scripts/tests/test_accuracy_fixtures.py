"""Verify that the accuracy-fixture CI gate detects drift without rewriting it."""
import contextlib
import copy
import importlib.util
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location(
    'accuracy_fixtures', Path(__file__).resolve().parents[1] / 'generate-accuracy-fixtures.py')
fixtures = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fixtures)
CORPUS = json.loads((fixtures.FIXTURES / 'corpus.json').read_text(encoding='utf-8'))


class AccuracyFixtureGate(unittest.TestCase):
    def test_committed_documents_match_the_hand_authored_corpus(self):
        with patch('sys.argv', ['generate-accuracy-fixtures.py', '--check']), contextlib.redirect_stdout(io.StringIO()):
            fixtures.main()

    def test_check_detects_changed_bytes_without_repairing_the_fixture(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / 'corpus.json').write_text(json.dumps(CORPUS), encoding='utf-8')
            documents = fixtures.build(CORPUS)
            for name, content in documents.items():
                (root / name).write_bytes(content)
            name = next(iter(documents))
            corrupted = documents[name] + b'SYNTHETIC STALE FIXTURE'
            (root / name).write_bytes(corrupted)
            with patch.object(fixtures, 'FIXTURES', root), patch('sys.argv', ['generate-accuracy-fixtures.py', '--check']):
                with self.assertRaisesRegex(SystemExit, 'Missing or stale synthetic fixture'):
                    fixtures.main()
            self.assertEqual((root / name).read_bytes(), corrupted)
            for other, content in documents.items():
                if other != name:
                    self.assertEqual((root / other).read_bytes(), content)

    def test_workplace_names_cannot_escape_or_replace_a_control(self):
        for title in ['../outside', 'mixed terms']:
            changed = copy.deepcopy(CORPUS)
            changed['workplace'][title] = ['Fictional policy.']
            with self.assertRaisesRegex(ValueError, 'fixture name'):
                fixtures.build(changed)

    def test_fixture_names_cannot_write_outside_the_fixture_directory(self):
        changed = copy.deepcopy(CORPUS)
        changed['documents'][0]['name'] = '../outside.docx'
        with self.assertRaisesRegex(ValueError, 'Unsafe synthetic fixture name'):
            fixtures.build(changed)


if __name__ == '__main__':
    unittest.main()
