"""A signed merge or a truthy field must not stand in for a verified candidate."""
import copy
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


SCRIPT = Path(__file__).resolve().parents[1] / 'verify_commit_signature.py'
spec = importlib.util.spec_from_file_location('verify_commit_signature', SCRIPT)
signatures = importlib.util.module_from_spec(spec)
spec.loader.exec_module(signatures)
COMMIT = '1' * 40
OTHER_COMMIT = '2' * 40


def verified_metadata():
    return {'sha': COMMIT, 'commit': {'verification': {'verified': True, 'reason': 'valid'}}}


class CommitSignatures(unittest.TestCase):
    def test_exact_verified_candidate_is_accepted(self):
        self.assertEqual(signatures.verify(verified_metadata(), COMMIT), COMMIT)

    def test_unsigned_candidate_is_rejected(self):
        metadata = verified_metadata()
        metadata['commit']['verification'] = {'verified': False, 'reason': 'unsigned'}
        with self.assertRaisesRegex(signatures.SignatureError, 'not verified'):
            signatures.verify(metadata, COMMIT)

    def test_truthy_values_do_not_substitute_for_boolean_verification(self):
        for value in (1, 'true', 'false', {'verified': True}, [True], False, None):
            with self.subTest(value=value):
                metadata = verified_metadata()
                metadata['commit']['verification']['verified'] = value
                with self.assertRaises(signatures.SignatureError):
                    signatures.verify(metadata, COMMIT)

    def test_invalid_or_unavailable_verification_reason_is_rejected(self):
        for reason in ('unsigned', 'invalid', 'unknown_key', 'gpgverify_unavailable', None, True):
            with self.subTest(reason=reason):
                metadata = verified_metadata()
                metadata['commit']['verification']['reason'] = reason
                with self.assertRaisesRegex(signatures.SignatureError, 'valid signature'):
                    signatures.verify(metadata, COMMIT)

    def test_a_signed_merge_or_previous_commit_does_not_verify_the_head(self):
        metadata = verified_metadata()
        metadata['sha'] = OTHER_COMMIT
        with self.assertRaisesRegex(signatures.SignatureError, 'exact candidate'):
            signatures.verify(metadata, COMMIT)

    def test_missing_verification_and_incorrect_response_shapes_are_rejected(self):
        for metadata in (None, [], {}, {'sha': COMMIT}, {'sha': COMMIT, 'commit': []},
                         {'sha': COMMIT, 'commit': {'verification': None}},
                         {'sha': COMMIT, 'commit': {'verification': []}},
                         {'sha': COMMIT, 'verification': {'verified': True, 'reason': 'valid'}}):
            with self.subTest(metadata=metadata):
                with self.assertRaises(signatures.SignatureError):
                    signatures.verify(metadata, COMMIT)

    def test_expected_commit_cannot_be_an_abbreviation_or_moving_ref(self):
        for expected in ('main', COMMIT[:7], 'a' * 39, 'a' * 41, 'A' * 40, '', None):
            with self.subTest(expected=expected):
                with self.assertRaisesRegex(signatures.SignatureError, 'full lowercase'):
                    signatures.verify(verified_metadata(), expected)

    def run_cli(self, metadata, *, raw=False, optimized=False, missing=False):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'metadata.json'
            if not missing:
                path.write_text(metadata if raw else json.dumps(metadata), encoding='utf-8')
            command = [sys.executable]
            if optimized:
                command.append('-O')
            return subprocess.run(command + [str(SCRIPT), '--commit', COMMIT, '--metadata', str(path)],
                                  capture_output=True, text=True, check=False)

    def test_cli_accepts_the_verified_candidate(self):
        result = self.run_cli(verified_metadata())
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn(COMMIT, result.stdout)

    def test_cli_refuses_unsigned_metadata_without_logging_other_fields(self):
        metadata = copy.deepcopy(verified_metadata())
        metadata['commit']['verification'] = {'verified': False, 'reason': 'unsigned'}
        metadata['unrelated_private_field'] = 'SYNTHETIC_NOT_FOR_LOGS'
        result = self.run_cli(metadata)
        self.assertEqual(result.returncode, 1)
        self.assertIn('not verified', result.stderr)
        self.assertNotIn('SYNTHETIC_NOT_FOR_LOGS', result.stdout + result.stderr)
        self.assertNotIn('Traceback', result.stderr)

    def test_cli_refuses_invalid_json_without_echoing_it(self):
        result = self.run_cli('SYNTHETIC_NOT_FOR_LOGS: invalid JSON', raw=True)
        self.assertEqual(result.returncode, 1)
        self.assertIn('cannot read valid JSON', result.stderr)
        self.assertNotIn('SYNTHETIC_NOT_FOR_LOGS', result.stdout + result.stderr)

    def test_cli_refuses_missing_metadata(self):
        result = self.run_cli(None, missing=True)
        self.assertEqual(result.returncode, 1)
        self.assertNotIn('Traceback', result.stderr)

    def test_optimized_python_cannot_disable_the_signature_requirement(self):
        metadata = verified_metadata()
        metadata['commit']['verification'] = {'verified': False, 'reason': 'unsigned'}
        result = self.run_cli(metadata, optimized=True)
        self.assertEqual(result.returncode, 1)
        self.assertIn('not verified', result.stderr)


if __name__ == '__main__':
    unittest.main()
