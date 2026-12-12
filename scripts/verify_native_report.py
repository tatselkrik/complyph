"""Validate native assessment provenance before packaging or publication."""
import argparse
import datetime as dt
import hashlib
import importlib.util
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('native_audit', ROOT / 'scripts/audit-native.py')
audit = importlib.util.module_from_spec(spec)
spec.loader.exec_module(audit)


def verify(report_bytes, bom_bytes, inventory_bytes, reviews_bytes, now=None):
    if sys.flags.optimize:
        raise ValueError('Native report verification must run without Python optimization.')
    now = now or dt.datetime.now(dt.timezone.utc)
    report, bom, reviews = map(json.loads, (report_bytes, bom_bytes, reviews_bytes))
    inventory = audit.load_inventory(inventory_bytes)
    digest = hashlib.sha256(inventory_bytes).hexdigest()
    assert report['profile'] == audit.PROFILE
    assert report['grype_fingerprint_profile'] == audit.GRYPE_FINGERPRINT_PROFILE
    assert report['inventory_sha256'] == digest
    assert report['sbom_sha256'] == hashlib.sha256(bom_bytes).hexdigest()
    assert report['reviews_sha256'] == hashlib.sha256(reviews_bytes).hexdigest()
    assert report['scanner']['version'] == audit.SCANNER_VERSION
    assert report['scanner']['config_sha256'] == hashlib.sha256((ROOT / audit.CONFIG).read_bytes()).hexdigest()
    assert report['diagnostic_only'] is report['private_data_read'] is False
    assert report['vulnerabilities'] == []
    assert report['components'] == len(inventory['components'])
    assert report['cpe_components'] == sum(bool(c['cpes']) for c in inventory['components'])
    assert report['raw_advisory_matches'] == len(report['reviewed_matches'])
    assert report['positive_control'] == 'CVE-2022-37434 detected in synthetic zlib 1.2.11'
    checked = dt.datetime.fromisoformat(report['checked_at'])
    assert dt.timedelta() <= now - checked <= dt.timedelta(hours=24), 'Native assessment is stale'
    status = report['scanner']['database']['status']
    built = dt.datetime.fromisoformat(status['built'].replace('Z', '+00:00'))
    assert status['valid'] is True and dt.timedelta() <= now - built <= dt.timedelta(hours=120)
    expected_repos = {c['github_repository'] for c in inventory['components']
                      if c.get('github_repository') and not c['version'].startswith('git:')}
    assert {r['repository'] for r in report['upstream_repositories']} == expected_repos
    assert {q['component']: q['commit'] for q in report['source_commit_queries']} == {
        c['id']: c['upstream_commit'] for c in inventory['components'] if c.get('upstream_commit')}
    expected_bom = audit.sbom(inventory, digest)
    for key in ('spdxVersion', 'dataLicense', 'SPDXID', 'name', 'documentNamespace', 'packages', 'relationships'):
        assert bom[key] == expected_bom[key], 'Native SPDX inventory does not match source'
    unresolved, reviewed = audit.apply_reviews(report['reviewed_matches'], reviews, digest,
                                              lambda p: (ROOT / p).read_bytes(), now.date())
    assert unresolved == [] and reviewed == report['reviewed_matches']
    return report


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--directory', type=Path, required=True)
    args = parser.parse_args()
    audit.validate_overlays(audit.load_inventory((ROOT / audit.INVENTORY).read_bytes()))
    report = verify((args.directory / 'native-audit.json').read_bytes(),
                    (args.directory / 'native-components.spdx.json').read_bytes(),
                    (ROOT / audit.INVENTORY).read_bytes(), (ROOT / audit.REVIEWS).read_bytes())
    print(f"Verified native assessment: {report['components']} components, "
          f"{len(report['reviewed_matches'])} visible match reviews, no unresolved matches.")
