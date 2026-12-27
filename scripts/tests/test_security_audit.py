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
    def test_direct_notices_block_but_transitive_notices_remain_visible(self):
        advisory = {'id': 'RUSTSEC-TEST-0001', 'affected': [
            {'package': {'name': 'public-package', 'ecosystem': 'crates.io'},
             'database_specific': {'informational': 'unmaintained'}}]}
        def query(endpoint, payload=None):
            return {'results': [{'vulns': [{'id': advisory['id']}]}]} if endpoint == 'querybatch' else advisory
        transitive = audit.scan(LOCK, query)
        self.assertEqual(len(transitive['maintenance_warnings']), 1)
        self.assertEqual(transitive['direct_maintenance_warnings'], [])
        owned = LOCK.replace(b'name = "workspace-only"', b'name = "complyph-example"')
        owned += b'dependencies = ["public-package"]\n'
        direct = audit.scan(owned, query)
        self.assertEqual(len(direct['direct_maintenance_warnings']), 1)
        self.assertTrue(direct['maintenance_warnings'][0]['direct'])

    def test_direct_edges_distinguish_old_transitive_and_new_direct_versions(self):
        lock = {'package': [{'name': 'complyph-example', 'version': '1',
                             'dependencies': ['public-package 2.0.0']}]}
        packages = [('public-package', '1.0.0'), ('public-package', '2.0.0')]
        self.assertEqual(audit.direct_registry_packages(lock, packages), {('public-package', '2.0.0')})
        lock['package'][0]['dependencies'] = ['public-package']
        with self.assertRaises(ValueError):
            audit.direct_registry_packages(lock, packages)

    def test_unix_adapter_dependency_is_direct_only_for_our_local_patch(self):
        package = {'name': 'accesskit_unix', 'dependencies': ['nexaccess-unix']}
        registry = [('nexaccess-unix', '0.3.11')]
        lock = {'package': [package]}
        self.assertEqual(audit.direct_registry_packages(lock, registry), set(registry))
        package['source'] = 'registry+https://github.com/rust-lang/crates.io-index'
        self.assertEqual(audit.direct_registry_packages(lock, registry), set())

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
