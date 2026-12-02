"""Fail-closed checks for the advisory gate, without contacting a service."""
import importlib.util
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location('audit', Path(__file__).parents[1] / 'audit-dependencies.py')
audit = importlib.util.module_from_spec(spec)
spec.loader.exec_module(audit)
LOCK = b'''version = 4
[[package]]
name = "public-package"
version = "1.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
[[package]]
name = "workspace-only"
version = "1.0.0"
'''


class Gate(unittest.TestCase):
    def test_query_sends_public_names_and_versions_only(self):
        def query(endpoint, payload):
            self.assertEqual(endpoint, 'querybatch')
            self.assertEqual(payload, {'queries': [{'package': {'name': 'public-package', 'ecosystem': 'crates.io'}, 'version': '1.0.0'}]})
            return {'results': [{}]}
        self.assertEqual(audit.scan(LOCK, query)['vulnerabilities'], [])

    def test_incomplete_service_response_is_not_a_clean_scan(self):
        with self.assertRaises(ValueError):
            audit.scan(LOCK, lambda *_: {'results': []})

    def test_unknown_classifications_are_vulnerabilities_and_notices_stay_visible(self):
        for label, expected in [(None, 'vulnerability'), ('unsound', 'vulnerability'), ('unexpected', 'vulnerability'), ('unmaintained', 'maintenance'), ('notice', 'maintenance')]:
            advisory = {'affected': [{'package': {'name': 'public-package', 'ecosystem': 'crates.io'}, 'database_specific': {'informational': label}}]}
            self.assertEqual(audit.classification(advisory, 'public-package'), expected)

    def test_wrong_package_does_not_silently_become_a_warning(self):
        with self.assertRaises(ValueError):
            audit.classification({'affected': []}, 'public-package')

    def test_invalid_identifier_cannot_change_the_request_destination(self):
        with self.assertRaises(ValueError):
            audit.scan(LOCK, lambda *_: {'results': [{'vulns': [{'id': '../../elsewhere'}]}]})

    def test_private_or_unassessed_git_source_is_not_sent_as_registry_data(self):
        with self.assertRaises(ValueError):
            audit.registry_packages({'package': [{'name': 'private', 'version': '1', 'source': 'git+https://example.invalid/private'}]})


if __name__ == '__main__':
    unittest.main()
