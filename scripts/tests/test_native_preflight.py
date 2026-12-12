"""Early OSV drift checks must fail closed and cannot replace native CI evidence."""
import contextlib
import copy
import datetime as dt
import hashlib
import importlib.util
import io
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('native_preflight', ROOT / 'scripts/preflight-native-osv.py')
preflight = importlib.util.module_from_spec(spec)
spec.loader.exec_module(preflight)
verify_spec = importlib.util.spec_from_file_location('native_verify', ROOT / 'scripts/verify_native_report.py')
verifier = importlib.util.module_from_spec(verify_spec)
verify_spec.loader.exec_module(verifier)
NOW = dt.datetime(2026, 12, 12, tzinfo=dt.timezone.utc)
SOURCE = b'SYNTHETIC SOURCE BINDING'
ADVISORY = {'id': 'CVE-2026-12345', 'summary': 'SYNTHETIC CODEC NOTICE',
            'modified': '2026-12-01T00:00:00Z'}


class NativePreflight(unittest.TestCase):
    def setUp(self):
        self.inventory = (ROOT / 'packaging/native/inventory.json').read_bytes()
        self.components = json.loads(self.inventory)['components']
        self.queries = [c for c in self.components if c.get('upstream_commit')]
        self.reviews = {
            'profile': 'complyph-native-reviews-1',
            'grype_fingerprint_profile': preflight.audit.GRYPE_FINGERPRINT_PROFILE,
            'inventory_sha256': hashlib.sha256(self.inventory).hexdigest(),
            'reviewed_at': '2026-12-01', 'valid_until': '2027-01-01',
            'bindings': {'crates/ocr/src/native.rs': hashlib.sha256(SOURCE).hexdigest()},
            'matches': [dict(component=c['id'], advisory=ADVISORY['id'], source='osv-commit',
                             advisory_sha256=preflight.audit.canonical_digest(ADVISORY),
                             disposition='not_affected', basis='patched_code',
                             reason='SYNTHETIC FIX REVIEW', evidence=['https://example.org/synthetic'])
                        for c in self.queries],
        }
        self.calls = []

    def fetch(self, url, payload):
        self.assertEqual(url, 'https://api.osv.dev/v1/query')
        self.assertEqual(set(payload), {'commit'})
        self.assertIn(payload['commit'], {c['upstream_commit'] for c in self.queries})
        self.calls.append(copy.deepcopy(payload))
        return {'vulns': [copy.deepcopy(ADVISORY)]}

    def run_scan(self, **kwargs):
        return preflight.scan(self.inventory, json.dumps(self.reviews).encode(),
                              fetch=kwargs.pop('fetch', self.fetch), now=kwargs.pop('now', NOW),
                              read_file=kwargs.pop('read_file', lambda p: SOURCE), **kwargs)

    def test_exact_reviews_clear_only_the_diagnostic_scope(self):
        report = self.run_scan()
        self.assertEqual(report['status'], 'clear')
        self.assertEqual(report['unresolved_matches'], [])
        self.assertEqual(len(report['reviewed_matches']), len(self.queries))
        self.assertEqual(len(self.calls), len(self.queries))
        self.assertIs(report['diagnostic_only'], True)
        self.assertIs(report['release_eligible'], False)
        self.assertIs(report['private_data_read'], False)
        self.assertIs(report['native_binaries_executed'], False)

    def test_timestamp_and_unknown_metadata_changes_require_review(self):
        for change in ({'modified': '2026-12-02T00:00:00Z'}, {'future_field': 'new'}):
            with self.subTest(change=change):
                report = self.run_scan(fetch=lambda *a: {'vulns': [dict(ADVISORY, **change)]})
                self.assertEqual(report['status'], 'needs_review')
                self.assertEqual(len(report['unresolved_matches']), len(self.queries))
                self.assertEqual(report['reviewed_matches'], [])

    def test_new_advisory_does_not_inherit_an_existing_review(self):
        added = dict(ADVISORY, id='CVE-2026-54321')
        report = self.run_scan(fetch=lambda *a: {'vulns': [ADVISORY, added]})
        self.assertEqual(len(report['reviewed_matches']), len(self.queries))
        self.assertEqual({f['advisory'] for f in report['unresolved_matches']}, {added['id']})

    def test_invalid_bindings_and_expiry_block_before_network_calls(self):
        for label in ('inventory', 'source', 'expired'):
            with self.subTest(label=label):
                original = copy.deepcopy(self.reviews)
                if label == 'inventory':
                    self.reviews['inventory_sha256'] = '0' * 64
                if label == 'expired':
                    self.reviews['valid_until'] = '2026-12-11'
                with self.assertRaises(ValueError):
                    self.run_scan(read_file=lambda p: b'CHANGED' if label == 'source' else SOURCE)
                self.assertEqual(self.calls, [])
                self.reviews = original

    def test_incomplete_service_or_pagination_cannot_clear_the_preflight(self):
        for response in ([], {'error': 'unavailable'}, {'next_page_token': 'more'}):
            with self.subTest(response=response), self.assertRaises(ValueError):
                self.run_scan(fetch=lambda *a: response)

    def test_missing_source_query_coverage_cannot_report_clear(self):
        inventory = json.loads(self.inventory)
        for component in inventory['components']:
            component.pop('upstream_commit', None)
        self.inventory = json.dumps(inventory).encode()
        self.reviews['inventory_sha256'] = hashlib.sha256(self.inventory).hexdigest()
        with self.assertRaisesRegex(ValueError, 'no source commits'):
            self.run_scan()
        self.assertEqual(self.calls, [])

    def test_overlay_drift_blocks_before_network_calls(self):
        inventory = json.loads(self.inventory)
        path = next(iter(inventory['overlay_sha256']))
        inventory['overlay_sha256'][path] = '0' * 64
        self.inventory = json.dumps(inventory).encode()
        with self.assertRaisesRegex(ValueError, 'overlay'):
            self.run_scan()
        self.assertEqual(self.calls, [])

    def test_diagnostic_report_cannot_qualify_packaging(self):
        report = self.run_scan()
        with self.assertRaises(AssertionError):
            verifier.verify(json.dumps(report), '{}', self.inventory,
                            json.dumps(self.reviews), NOW)

    def test_python_optimization_cannot_disable_native_qualification(self):
        # A small synthetic diagnostic must not be returned as qualified evidence.
        code = '''
import datetime as dt, hashlib, importlib.util, json, pathlib, sys
root=pathlib.Path(sys.argv[1])
spec=importlib.util.spec_from_file_location('verify_native',root/'scripts/verify_native_report.py')
verify=importlib.util.module_from_spec(spec);spec.loader.exec_module(verify)
inventory=(root/'packaging/native/inventory.json').read_bytes()
reviews={'profile':'complyph-native-reviews-1','grype_fingerprint_profile':verify.audit.GRYPE_FINGERPRINT_PROFILE,
 'inventory_sha256':hashlib.sha256(inventory).hexdigest(),'reviewed_at':'2026-12-01','valid_until':'2027-01-01',
 'bindings':{'crates/ocr/src/native.rs':hashlib.sha256((root/'crates/ocr/src/native.rs').read_bytes()).hexdigest()},'matches':[]}
report={'profile':'SYNTHETIC DIAGNOSTIC','diagnostic_only':True,'components':26,
 'checked_at':'2026-12-12T00:00:00+00:00','scanner':{'database':{'status':{'built':'2026-12-12T00:00:00Z'}}},'reviewed_matches':[]}
try:
 verify.verify(json.dumps(report),'{}',inventory,json.dumps(reviews),dt.datetime(2026,12,12,tzinfo=dt.timezone.utc))
except ValueError as error:
 print(error)
 sys.exit(0 if 'without Python optimization' in str(error) else 2)
raise SystemExit('SYNTHETIC DIAGNOSTIC WAS ACCEPTED')
'''
        result = subprocess.run([sys.executable, '-O', '-c', code, str(ROOT)],
                                cwd=ROOT, capture_output=True, text=True, timeout=30)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn('without Python optimization', result.stdout)

    def test_cli_preserves_existing_output_before_scanning(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / 'report.json'
            output.write_bytes(b'SYNTHETIC EXISTING EVIDENCE')
            with mock.patch.object(preflight, 'scan') as scan, contextlib.redirect_stderr(io.StringIO()):
                self.assertEqual(preflight.main(['--output', str(output)]), 2)
            scan.assert_not_called()
            self.assertEqual(output.read_bytes(), b'SYNTHETIC EXISTING EVIDENCE')

    def test_cli_exit_status_and_network_failure_are_visible(self):
        report = self.run_scan()
        for mode, expected in [('clear', 0), ('needs_review', 1), ('network', 2)]:
            with self.subTest(mode=mode), tempfile.TemporaryDirectory() as directory:
                output = Path(directory) / 'report.json'
                value = copy.deepcopy(report)
                if mode == 'needs_review':
                    value['unresolved_matches'] = [{'component': 'synthetic', 'advisory': 'CVE-2026-54321'}]
                    value['status'] = 'needs_review'
                kwargs = {'side_effect': OSError('SYNTHETIC SERVICE FAILURE')} if mode == 'network' else {'return_value': value}
                with mock.patch.object(preflight, 'scan', **kwargs), contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                    self.assertEqual(preflight.main(['--output', str(output)]), expected)
                self.assertEqual(output.exists(), mode != 'network')
                if mode != 'network':
                    self.assertIs(json.loads(output.read_text(encoding='utf-8'))['diagnostic_only'], True)


if __name__ == '__main__':
    unittest.main()
