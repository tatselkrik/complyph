"""Assess public native dependency metadata. Never opens document workspaces."""
import argparse
import datetime as dt
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import urllib.request

PROFILE = 'complyph-native-audit-1'
GRYPE_FINGERPRINT_PROFILE = 'vulnerability-content-v1'
INVENTORY = Path('packaging/native/inventory.json')
CONFIG = Path('packaging/native/grype.yaml')
SCANNER_VERSION = '0.122.1'
MAX_RESPONSE = 16 * 1024 * 1024
REVIEWS = Path('packaging/native/reviews.json')


def canonical_digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True, separators=(',', ':')).encode()).hexdigest()


def grype_advisory_digest(vulnerability):
    # EPSS and derived risk are daily prioritization telemetry, not affected
    # code/ranges or review evidence. Keep them in findings/raw scanner output.
    # Include every other key, even unknown future keys, so changes fail closed.
    return canonical_digest({k: v for k, v in vulnerability.items()
                             if k not in ('epss', 'risk')})


def validate_overlays(inventory):
    expected = inventory['overlay_sha256']
    actual = {p.as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
              for p in Path('packaging/native/ports').glob('*/*') if p.is_file()}
    if not expected or actual != expected:
        raise ValueError('Native overlay files do not match the reviewed inventory.')


def json_request(url, payload=None, token=None):
    headers = {'Accept': 'application/json', 'User-Agent': 'ComplyPH-native-audit'}
    if token:
        headers['Authorization'] = 'Bearer ' + token
        headers['X-GitHub-Api-Version'] = '2022-11-28'
    data = None if payload is None else json.dumps(payload).encode()
    if data:
        headers['Content-Type'] = 'application/json'
    request = urllib.request.Request(url, data=data, headers=headers)
    with urllib.request.urlopen(request, timeout=60) as response:
        body = response.read(MAX_RESPONSE + 1)
    if len(body) > MAX_RESPONSE:
        raise ValueError('Advisory response exceeded its bound.')
    return json.loads(body)


def load_inventory(raw):
    inventory = json.loads(raw)
    if inventory['profile'] != 'complyph-native-inventory-1':
        raise ValueError('Unknown native inventory profile.')
    components = inventory['components']
    if not 15 <= len(components) <= 100 or len({c['id'] for c in components}) != len(components):
        raise ValueError('Incomplete or duplicate native inventory.')
    for c in components:
        if not re.fullmatch(r'[a-z0-9-]+', c['id']) or not c['version']:
            raise ValueError('Invalid native component identity.')
        if not c['metadata_url'].startswith('https://'):
            raise ValueError('Unpinned metadata location.')
        for cpe in c['cpes']:
            if not cpe.startswith('cpe:2.3:a:') or cpe.split(':')[5] != c['version']:
                raise ValueError('CPE identity does not match the native version.')
        if c.get('upstream_commit') and not re.fullmatch('[0-9a-f]{40}', c['upstream_commit']):
            raise ValueError('A source commit is not pinned.')
    if inventory['vcpkg_runtime_versions'] != {c['name']: c['version'] for c in components if c['group'] == 'ocr'}:
        raise ValueError('Runtime inventory disagrees with the reviewed component list.')
    return inventory


def sbom(inventory, digest):
    packages = []
    for c in inventory['components']:
        refs = [{'referenceCategory': 'SECURITY', 'referenceType': 'cpe23Type',
                 'referenceLocator': cpe} for cpe in c['cpes']]
        packages.append({'SPDXID': 'SPDXRef-' + c['id'], 'name': c['name'],
                         'versionInfo': c['version'], 'downloadLocation': c['metadata_url'],
                         'filesAnalyzed': False, 'licenseConcluded': 'NOASSERTION',
                         'licenseDeclared': 'NOASSERTION', 'externalRefs': refs,
                         'comment': c['linkage'] + '; ' + c.get('coverage_note', '')})
    return {'spdxVersion': 'SPDX-2.3', 'dataLicense': 'CC0-1.0', 'SPDXID': 'SPDXRef-DOCUMENT',
            'name': 'ComplyPH Windows native dependencies',
            'documentNamespace': 'https://github.com/tatselkrik/complyph/native/' + digest,
            'creationInfo': {'created': dt.datetime.now(dt.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ'),
                             'creators': ['Tool: ComplyPH native inventory 1']},
            'packages': packages,
            'relationships': [{'spdxElementId': 'SPDXRef-DOCUMENT', 'relationshipType': 'DESCRIBES',
                               'relatedSpdxElement': p['SPDXID']} for p in packages]}


def numeric_version(version):
    if not re.fullmatch(r'v?\d+(?:\.\d+){0,3}', version):
        raise ValueError('Version syntax requires manual advisory assessment: ' + version)
    parts = tuple(map(int, version.removeprefix('v').split('.')))
    return parts + (0,) * (4 - len(parts))


def in_range(version, expression):
    """Deliberately narrow native version grammar; unknown syntax blocks the gate."""
    actual = numeric_version(version)
    alternatives = expression.split('||')
    if not expression.strip() or len(alternatives) > 20:
        raise ValueError('Unrecognized upstream advisory range.')
    results = []
    for alternative in alternatives:
        checks = []
        for term in alternative.split(','):
            match = re.fullmatch(r'\s*(<=|>=|<|>|=)?\s*(v?\d+(?:\.\d+){0,3})\s*', term)
            if not match:
                raise ValueError('Unrecognized upstream advisory range: ' + expression)
            op, value = match.groups()
            target = numeric_version(value)
            checks.append({'<': actual < target, '<=': actual <= target, '>': actual > target,
                           '>=': actual >= target, '=': actual == target, None: actual == target}[op])
        results.append(all(checks))
    return any(results)


def upstream_findings(components, fetch=json_request):
    findings, assessed = [], []
    groups = {}
    for component in components:
        if component.get('github_repository') and not component['version'].startswith('git:'):
            groups.setdefault(component['github_repository'], []).append(component)
    for repo, packages in sorted(groups.items()):
        if not re.fullmatch(r'[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+', repo):
            raise ValueError('Invalid public advisory repository.')
        advisories = []
        for page in range(1, 11):
            batch = fetch(f'https://api.github.com/repos/{repo}/security-advisories?per_page=100&page={page}',
                          token=os.environ.get('GH_TOKEN') or os.environ.get('GITHUB_TOKEN'))
            if not isinstance(batch, list) or any(not isinstance(a, dict) for a in batch):
                raise ValueError('Incomplete upstream advisory feed: ' + repo)
            advisories.extend(batch)
            if len(batch) < 100:
                break
        else:
            raise ValueError('Upstream advisory pagination limit reached.')
        for advisory in advisories:
            if advisory.get('withdrawn_at'):
                continue
            if not re.fullmatch(r'GHSA-[a-z0-9]{4}-[a-z0-9]{4}-[a-z0-9]{4}', advisory.get('ghsa_id', '')):
                raise ValueError('Invalid upstream advisory identity.')
            affected = advisory.get('vulnerabilities')
            if not isinstance(affected, list) or not affected:
                raise ValueError('Upstream advisory has no affected-version information.')
            # Conservatively assess every native/unknown package in its upstream repo.
            # A language-specific binding is not the native C/C++ library.
            for entry in affected:
                ecosystem = entry.get('package', {}).get('ecosystem')
                if ecosystem not in ('other', None):
                    continue
                for c in packages:
                    if in_range(c['version'], entry.get('vulnerable_version_range', '')):
                        findings.append({'component': c['id'], 'advisory': advisory['ghsa_id'],
                                         'source': 'upstream-github', 'summary': advisory.get('summary', ''),
                                         'url': advisory['html_url'], 'severity': advisory.get('severity'),
                                         'advisory_sha256': canonical_digest(advisory)})
        assessed.append({'repository': repo, 'published_advisories': len(advisories),
                         'components': [c['id'] for c in packages]})
    return findings, assessed


def commit_findings(components, fetch=json_request):
    findings, assessed = [], []
    for c in components:
        commit = c.get('upstream_commit')
        if not commit:
            continue
        result = fetch('https://api.osv.dev/v1/query', {'commit': commit})
        if not isinstance(result, dict) or 'error' in result:
            raise ValueError('Incomplete source-commit advisory response.')
        if result.get('next_page_token'):
            raise ValueError('Source-commit query requires additional assessment.')
        for advisory in result.get('vulns', []):
            if advisory.get('withdrawn'):
                continue
            id = advisory.get('id', '')
            if not re.fullmatch(r'[A-Za-z0-9][A-Za-z0-9_-]{1,127}', id):
                raise ValueError('Invalid source advisory identity.')
            findings.append({'component': c['id'], 'advisory': id, 'source': 'osv-commit',
                             'summary': advisory.get('summary', ''),
                             'url': 'https://osv.dev/vulnerability/' + id,
                             'advisory_sha256': canonical_digest(advisory)})
        assessed.append({'component': c['id'], 'commit': commit})
    return findings, assessed


def grype_findings(result, components):
    if not isinstance(result.get('matches'), list) or not isinstance(result.get('descriptor'), dict):
        raise ValueError('Incomplete native scanner report.')
    if result.get('ignoredMatches'):
        raise ValueError('The native scanner suppressed findings; separate assessment required.')
    if result['descriptor'].get('version') != SCANNER_VERSION:
        raise ValueError('Unexpected native scanner version.')
    findings = []
    for match in result['matches']:
        vulnerability = match['vulnerability']
        artifact = match['artifact']
        candidates = [c for c in components if c['name'] == artifact.get('name')
                      and c['version'] == artifact.get('version')]
        if not candidates:
            raise ValueError('Unknown native scanner package.')
        # A codec can occur at the same version in Leptonica and PDFium. Both
        # copies require review; a name-only map would silently lose one copy.
        for c in candidates:
            finding = {'component': c['id'], 'advisory': vulnerability['id'],
                       'source': 'grype-cpe', 'severity': vulnerability['severity'],
                       'url': vulnerability.get('dataSource'), 'fix': vulnerability.get('fix', {}),
                       'advisory_sha256': grype_advisory_digest(vulnerability),
                       'epss': vulnerability.get('epss', []), 'risk': vulnerability.get('risk')}
            if finding not in findings:
                findings.append(finding)
    return findings


def validate_database(result, now=None):
    now = now or dt.datetime.now(dt.timezone.utc)
    status = result['descriptor']['db']['status']
    built = dt.datetime.fromisoformat(status['built'].replace('Z', '+00:00'))
    if status['valid'] is not True or not dt.timedelta() <= now - built <= dt.timedelta(hours=120):
        raise ValueError('Native advisory database is invalid, stale or from the future.')
    configuration = result['descriptor']['configuration']
    # Grype adds four kernel-header defaults after loading even an empty ignore
    # list. They only target deb/rpm indirect matches, never generic native SBOMs.
    kernel_defaults = {('kernel-headers', 'rpm', 'kernel'),
                       ('linux(-.*)?-headers-.*', 'deb', 'linux.*'),
                       ('linux-libc-dev', 'deb', 'linux'), ('linux-kbuild-.*', 'deb', 'linux.*')}
    for rule in configuration.get('ignore', []):
        package = rule.get('package', {})
        identity = tuple(package.get(k) for k in ('name', 'type', 'upstream-name'))
        if identity not in kernel_defaults or rule.get('match-type') != 'exact-indirect-match':
            raise ValueError('Native scanner configuration contains an unreviewed ignore rule.')
        if any(rule.get(k) for k in ('vulnerability', 'include-aliases', 'namespace', 'fix-state',
                                     'vex-status', 'vex-justification')):
            raise ValueError('Native scanner default ignore was broadened.')
    if configuration.get('only-fixed') or configuration.get('only-notfixed') or configuration.get('vex-documents'):
        raise ValueError('Native scanner configuration suppresses vulnerability matches.')
    if configuration.get('match', {}).get('stock', {}).get('using-cpes') is not True:
        raise ValueError('Native CPE matching was not enabled.')


def apply_reviews(findings, reviews, digest, read_file=lambda p: Path(p).read_bytes(), now=None):
    now = now or dt.datetime.now(dt.timezone.utc).date()
    if reviews['profile'] != 'complyph-native-reviews-1' or reviews['inventory_sha256'] != digest:
        raise ValueError('Native match reviews do not match the current inventory.')
    if reviews.get('grype_fingerprint_profile') != GRYPE_FINGERPRINT_PROFILE:
        raise ValueError('Native reviews need the explicit current Grype fingerprint policy.')
    expiry = dt.date.fromisoformat(reviews['valid_until'])
    reviewed = dt.date.fromisoformat(reviews['reviewed_at'])
    if not reviewed <= now <= expiry or (expiry - reviewed).days > 90:
        raise ValueError('Native match reviews have expired or have an invalid review period.')
    if not reviews['bindings']:
        raise ValueError('Native match reviews need source bindings.')
    for path, expected in reviews['bindings'].items():
        if path not in ('crates/ocr/src/native.rs', 'scripts/prepare-ocr-windows.ps1'):
            raise ValueError('Unexpected native review source binding.')
        if hashlib.sha256(read_file(path)).hexdigest() != expected:
            raise ValueError('Native call surface or build policy changed; revalidate its reviews.')
    allowed = {}
    for r in reviews['matches']:
        key = (r['component'], r['advisory'], r['source'], r['advisory_sha256'])
        if key in allowed or r['disposition'] != 'not_affected' or not r['reason'] or not r['evidence']:
            raise ValueError('Invalid or duplicate native match review.')
        if r['basis'] not in ('patched_code', 'vulnerable_code_not_in_execute_path',
                              'vulnerable_code_cannot_be_controlled_by_adversary', 'component_not_present'):
            raise ValueError('Unknown native match review basis.')
        allowed[key] = r
    unresolved, assessed = [], []
    for finding in findings:
        key = tuple(finding[k] for k in ('component', 'advisory', 'source', 'advisory_sha256'))
        review = allowed.get(key)
        if review is None:
            unresolved.append(finding)
        else:
            assessed.append({**finding, 'disposition': review['disposition'], 'basis': review['basis'],
                             'reason': review['reason'], 'evidence': review['evidence']})
    return unresolved, assessed


def write_new(path, data):
    with path.open('x', encoding='utf-8', newline='\n') as output:
        json.dump(data, output, ensure_ascii=False, indent=2)
        output.write('\n')


def run_scanner(grype, path, output):
    with output.open('x', encoding='utf-8') as stream:
        subprocess.run([str(grype), '--config', str(CONFIG), 'sbom:' + str(path), '-o', 'json'],
                       stdout=stream, check=True, timeout=600)
    return json.loads(output.read_bytes())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--grype', type=Path, required=True)
    parser.add_argument('--output-directory', type=Path, required=True)
    parser.add_argument('--report-only', action='store_true', help='Diagnostic report; cannot qualify a release.')
    args = parser.parse_args()
    raw = INVENTORY.read_bytes()
    inventory = load_inventory(raw)
    validate_overlays(inventory)
    digest = hashlib.sha256(raw).hexdigest()
    output = args.output_directory
    output.mkdir(parents=True, exist_ok=True)
    bom = output / 'native-components.spdx.json'
    write_new(bom, sbom(inventory, digest))
    # Positive control catches an empty DB or disabled CPE matching.
    control = {'components': [{'id': 'control-zlib', 'name': 'zlib', 'version': '1.2.11',
                'metadata_url': 'https://zlib.net', 'linkage': 'synthetic control, never shipped',
                'cpes': ['cpe:2.3:a:zlib:zlib:1.2.11:*:*:*:*:*:*:*']} ]}
    control_path = output / 'native-control.spdx.json'
    write_new(control_path, sbom(control, 'control-' + digest))
    control_result = run_scanner(args.grype, control_path, output / 'native-control-grype.json')
    if not any(f['advisory'] == 'CVE-2022-37434' for f in grype_findings(control_result, control['components'])):
        raise ValueError('Known-vulnerable native positive control was not detected.')
    result = run_scanner(args.grype, bom, output / 'native-grype.json')
    validate_database(result)
    findings = grype_findings(result, inventory['components'])
    upstream, repos = upstream_findings(inventory['components'])
    commits, queries = commit_findings(inventory['components'])
    findings += upstream + commits
    reviews_raw = REVIEWS.read_bytes()
    unresolved, reviewed = apply_reviews(findings, json.loads(reviews_raw), digest)
    report = {'profile': PROFILE, 'checked_at': dt.datetime.now(dt.timezone.utc).isoformat(),
              'grype_fingerprint_profile': GRYPE_FINGERPRINT_PROFILE,
              'inventory_sha256': digest, 'sbom_sha256': hashlib.sha256(bom.read_bytes()).hexdigest(),
              'scope': inventory['scope'], 'components': len(inventory['components']),
              'cpe_components': sum(bool(c['cpes']) for c in inventory['components']),
              'scanner': {'name': 'grype', 'version': SCANNER_VERSION,
                          'database': result['descriptor'].get('db'),
                          'config_sha256': hashlib.sha256(CONFIG.read_bytes()).hexdigest()},
              'positive_control': 'CVE-2022-37434 detected in synthetic zlib 1.2.11',
              'upstream_repositories': repos, 'source_commit_queries': queries,
              'raw_advisory_matches': len(findings), 'reviewed_matches': reviewed,
              'reviews_sha256': hashlib.sha256(reviews_raw).hexdigest(),
              'vulnerabilities': unresolved, 'diagnostic_only': args.report_only,
              'coverage_limits': inventory['coverage_limits'], 'private_data_read': False}
    write_new(output / 'native-audit.json', report)
    print(f"Assessed {report['components']} native components: {len(unresolved)} unresolved matches, "
          f"{len(reviewed)} source-bound reviews (visible in report).")
    for f in unresolved:
        print(f"{f['source']}: {f['component']} {f['advisory']}")
    return 1 if unresolved and not args.report_only else 0


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as error:
        print(f'Native dependency audit failed: {error}', file=sys.stderr)
        sys.exit(2)
