"""Failure cases for public native-advisory assessment. No network or documents."""
import copy
import datetime as dt
import hashlib
import importlib.util
import json
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('native', ROOT / 'scripts/audit-native.py')
native = importlib.util.module_from_spec(spec)
spec.loader.exec_module(native)


class NativeAuditTests(unittest.TestCase):
    def test_tesseract_security_boundary(self):
        # Nine upstream advisories published for <=5.5.4; fixed in5.5.5.
        ids = ['9jw8-h38w-2m69', '75cw-g97f-pg6w', 'xwwv-9h8h-xx8h',
               '5vh6-g6xj-pchc', 'f478-8362-67wj', '7wf8-58wx-cg2r',
               '2h39-p3c8-3vp6', 'fhxm-qh9p-wc39', 'fxpc-5x59-r9px']
        feed = [{'ghsa_id': 'GHSA-' + id, 'html_url': 'https://github.com/advisory/' + id,
                 'vulnerabilities': [{'package': {'ecosystem': 'other', 'name': 'tesseract'},
                                      'vulnerable_version_range': '<= 5.5.4'}]} for id in ids]
        c = {'id': 'ocr-tesseract', 'version': '5.5.4', 'github_repository': 'tesseract-ocr/tesseract'}
        fetch = lambda *args, **kwargs: copy.deepcopy(feed)
        self.assertEqual(len(native.upstream_findings([c], fetch)[0]), 9)
        c['version'] = '5.5.5'
        self.assertEqual(native.upstream_findings([c], fetch)[0], [])

    def test_ranges_and_unknown_syntax(self):
        self.assertTrue(native.in_range('1.2.3', '>= 1.0, < 1.3'))
        self.assertFalse(native.in_range('1.3', '>= 1.0, < 1.3'))
        self.assertTrue(native.in_range('2.4', '< 1 || = 2.4.0'))
        for expression in ('', '*', '<= 1.0 trailing', '~1.0', '< 2; run something'):
            with self.assertRaises(ValueError):
                native.in_range('1.0', expression)

    def test_incomplete_upstream_feed_blocks(self):
        c = {'id': 'ocr-tesseract', 'version': '5.5.5', 'github_repository': 'tesseract-ocr/tesseract'}
        for response in ({'message': 'rate limited'}, [None], [{'ghsa_id': 'GHSA-aaaa-bbbb-cccc'}]):
            with self.assertRaises(ValueError):
                native.upstream_findings([c], lambda *a, **k: response)
        with self.assertRaises(ValueError):
            native.upstream_findings([c], lambda *a, **k: [{}] * 100)

    def test_withdrawal_does_not_hide_other_advisories(self):
        c = {'id': 'ocr-tesseract', 'version': '5.5.5', 'github_repository': 'tesseract-ocr/tesseract'}
        feed = [{'ghsa_id': 'GHSA-aaaa-bbbb-cccc', 'withdrawn_at': '2026-01-01'},
                {'ghsa_id': 'GHSA-dddd-eeee-ffff', 'html_url': 'https://example.org',
                 'vulnerabilities': [{'package': {'ecosystem': 'other'}, 'vulnerable_version_range': '< 6'}]}]
        self.assertEqual([f['advisory'] for f in native.upstream_findings([c], lambda *a, **k: feed)[0]],
                         ['GHSA-dddd-eeee-ffff'])

    def test_inventory_requires_static_codec_and_unique_ids(self):
        original = json.loads((ROOT / 'packaging/native/inventory.json').read_bytes())
        self.assertIn('libjpeg-turbo', native.load_inventory(json.dumps(original))['vcpkg_runtime_versions'])
        for mutate in ('duplicate', 'wrong_version', 'missing_static_codec'):
            inventory = copy.deepcopy(original)
            if mutate == 'duplicate':
                inventory['components'].append(inventory['components'][0])
            elif mutate == 'wrong_version':
                inventory['components'][0]['cpes'][0] = 'cpe:2.3:a:vendor:product:1.0:*:*:*:*:*:*:*'
            else:
                inventory['components'] = [c for c in inventory['components'] if c['id'] != 'ocr-libjpeg-turbo']
            with self.assertRaises(ValueError):
                native.load_inventory(json.dumps(inventory))

    def test_scanner_suppression_and_unknown_components_block(self):
        c = {'id': 'codec', 'name': 'codec', 'version': '1.0'}
        report = {'matches': [], 'descriptor': {'version': native.SCANNER_VERSION}}
        self.assertEqual(native.grype_findings(report, [c]), [])
        report['ignoredMatches'] = [{'reason': 'ignore all'}]
        with self.assertRaises(ValueError):
            native.grype_findings(report, [c])
        report.pop('ignoredMatches')
        report['matches'] = [{'artifact': {'name': 'surprise', 'version': '1.0'},
                              'vulnerability': {'id': 'CVE-2022-37434'}}]
        with self.assertRaises(ValueError):
            native.grype_findings(report, [c])
        with self.assertRaises(ValueError):
            native.grype_findings({}, [c])

    def test_shared_versions_and_different_versions_are_not_confused(self):
        components = [{'id': 'a', 'name': 'codec', 'version': '1.0'},
                      {'id': 'b', 'name': 'codec', 'version': '1.0'},
                      {'id': 'c', 'name': 'codec', 'version': '2.0'}]
        report = {'descriptor': {'version': native.SCANNER_VERSION}, 'matches': [
            {'artifact': {'name': 'codec', 'version': '1.0'},
             'vulnerability': {'id': 'CVE-2022-37434', 'severity': 'High'}}]}
        self.assertEqual([f['component'] for f in native.grype_findings(report, components)], ['a', 'b'])

    def test_commit_feed_errors_block(self):
        c = {'id': 'codec', 'upstream_commit': 'a' * 40}
        for result in ([], {'error': 'unavailable'}, {'next_page_token': 'more'}):
            with self.assertRaises(ValueError):
                native.commit_findings([c], lambda *a: result)

    def test_reviews_are_bound_to_source_inventory_advisory_and_date(self):
        data = b'fixed source'
        source_hash = hashlib.sha256(data).hexdigest()
        finding = {'component': 'ocr-codec', 'advisory': 'CVE-2026-12345',
                   'source': 'grype-cpe', 'advisory_sha256': 'a' * 64}
        review = {'profile': 'complyph-native-reviews-1', 'inventory_sha256': 'b' * 64,
                  'reviewed_at': '2026-12-02', 'valid_until': '2027-01-01',
                  'bindings': {'crates/ocr/src/native.rs': source_hash},
                  'matches': [{**finding, 'disposition': 'not_affected', 'basis': 'patched_code',
                               'reason': 'Pinned upstream bounds-check backport.',
                               'evidence': ['https://example.org/pinned-commit']}]}
        read = lambda path: data
        today = dt.date(2026, 12, 2)
        unresolved, assessed = native.apply_reviews([finding], review, 'b' * 64, read, today)
        self.assertEqual((len(unresolved), len(assessed)), (0, 1))
        for digest, content, date in [('c' * 64, data, today),
                                       ('b' * 64, b'different source', today),
                                       ('b' * 64, data, dt.date(2027, 1, 2))]:
            with self.assertRaises(ValueError):
                native.apply_reviews([finding], review, digest, lambda p: content, date)
        changed = {**finding, 'advisory_sha256': 'c' * 64}
        self.assertEqual(native.apply_reviews([changed], review, 'b' * 64, read, today)[0], [changed])
        added = {**finding, 'advisory': 'CVE-2026-54321'}
        self.assertEqual(native.apply_reviews([finding, added], review, 'b' * 64, read, today)[0], [added])

    def test_database_freshness_and_actual_cpe_configuration(self):
        now = dt.datetime(2026, 12, 2, tzinfo=dt.timezone.utc)
        report = {'descriptor': {'db': {'status': {'valid': True, 'built': '2026-12-01T00:00:00Z'}},
                                 'configuration': {'match': {'stock': {'using-cpes': True}}}}}
        native.validate_database(report, now)
        for mutate in ('stale', 'future', 'invalid', 'cpe_disabled', 'ignore'):
            changed = copy.deepcopy(report)
            status = changed['descriptor']['db']['status']
            config = changed['descriptor']['configuration']
            if mutate == 'stale':
                status['built'] = '2026-11-01T00:00:00Z'
            elif mutate == 'future':
                status['built'] = '2026-12-03T00:00:00Z'
            elif mutate == 'invalid':
                status['valid'] = False
            elif mutate == 'cpe_disabled':
                config['match']['stock']['using-cpes'] = False
            else:
                config['ignore'] = [{'vulnerability': '*'}]
            with self.assertRaises(ValueError):
                native.validate_database(changed, now)


if __name__ == '__main__':
    unittest.main()
