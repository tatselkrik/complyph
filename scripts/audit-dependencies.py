"""Check public registry dependencies against OSV. Never opens app workspaces."""
import argparse
import datetime
import hashlib
import json
from pathlib import Path
import re
import sys
import tomllib
import urllib.request

PROFILE = 'dependency-advisories-v2'
API = 'https://api.osv.dev/v1/'
MAX_RESPONSE = 8 * 1024 * 1024


def request_json(endpoint, payload=None):
    data = None if payload is None else json.dumps(payload).encode('utf-8')
    request = urllib.request.Request(API + endpoint, data=data,
                                     headers={'Content-Type': 'application/json'})
    with urllib.request.urlopen(request, timeout=30) as response:
        body = response.read(MAX_RESPONSE + 1)
    if len(body) > MAX_RESPONSE:
        raise ValueError('The advisory response exceeded its limit.')
    return json.loads(body)


def registry_packages(lock):
    packages = []
    for package in lock['package']:
        source = package.get('source', '')
        if source.startswith('registry+'):
            if source != 'registry+https://github.com/rust-lang/crates.io-index':
                raise ValueError('An unsupported registry requires separate assessment.')
            packages.append((package['name'], package['version']))
        elif source:
            raise ValueError('A non-registry dependency requires separate assessment.')
    if not packages or len(packages) > 5000:
        raise ValueError('Unexpected public dependency count.')
    return sorted(set(packages))


def classification(advisory, package):
    if advisory.get('withdrawn'):
        return 'withdrawn'
    affected = [entry for entry in advisory.get('affected', [])
                if entry.get('package', {}).get('ecosystem') == 'crates.io'
                and entry['package'].get('name') == package]
    if not affected:
        raise ValueError('An advisory did not match its queried package.')
    # Maintenance notices stay visible. Unknown/unsound classifications fail closed.
    if all(entry.get('database_specific', {}).get('informational')
           in ('unmaintained', 'notice') for entry in affected):
        return 'maintenance'
    return 'vulnerability'


def direct_registry_packages(lock, registry):
    """Use resolved direct edges, including versions, without running Cargo."""
    by_name = {}
    for name, version in registry:
        by_name.setdefault(name, set()).add(version)
    result = set()
    for package in lock['package']:
        # Our local Unix adapter selects a registry dependency directly.
        if package.get('source') or not (package['name'].startswith('complyph-')
                                         or package['name'] == 'accesskit_unix'):
            continue
        for dependency in package.get('dependencies', []):
            parts = dependency.split()
            if not parts or parts[0] not in by_name:
                continue  # Another workspace/path package.
            name = parts[0]
            if len(parts) == 1:
                if len(by_name[name]) != 1:
                    raise ValueError('An ambiguous direct dependency needs assessment.')
                version = next(iter(by_name[name]))
            else:
                version = parts[1]
                if version not in by_name[name]:
                    raise ValueError('A direct dependency version did not match the registry graph.')
            result.add((name, version))
    return result


def scan(lock_bytes, query=request_json):
    lock = tomllib.loads(lock_bytes.decode('utf-8'))
    packages = registry_packages(lock)
    direct = direct_registry_packages(lock, packages)
    findings = []
    advisories = {}
    for start in range(0, len(packages), 500):
        batch = packages[start:start + 500]
        result = query('querybatch', {'queries': [
            {'package': {'name': name, 'ecosystem': 'crates.io'}, 'version': version}
            for name, version in batch]})
        results = result.get('results')
        if not isinstance(results, list) or len(results) != len(batch):
            raise ValueError('The advisory service returned an incomplete result.')
        for (name, version), entry in zip(batch, results):
            if not isinstance(entry, dict):
                raise ValueError('The advisory result was malformed.')
            for item in entry.get('vulns', []):
                id = item.get('id', '')
                if not re.fullmatch(r'[A-Za-z0-9][A-Za-z0-9_-]{1,127}', id):
                    raise ValueError('An advisory identifier was invalid.')
                if id not in advisories:
                    if len(advisories) >= 200:
                        raise ValueError('Too many advisories require separate assessment.')
                    advisories[id] = query('vulns/' + id)
                    if advisories[id].get('id') != id:
                        raise ValueError('An advisory identifier did not match.')
                advisory = advisories[id]
                kind = classification(advisory, name)
                if kind != 'withdrawn':
                    findings.append({'package': name, 'version': version, 'advisory': id,
                                     'kind': kind, 'summary': advisory.get('summary', ''),
                                     'direct': (name, version) in direct,
                                     'url': 'https://osv.dev/vulnerability/' + id})
    return {'profile': PROFILE, 'checked_at': datetime.datetime.now(datetime.timezone.utc).isoformat(),
            'lock_sha256': hashlib.sha256(lock_bytes).hexdigest(), 'registry_packages': len(packages),
            'direct_registry_packages': len(direct),
            'vulnerabilities': [f for f in findings if f['kind'] == 'vulnerability'],
            'maintenance_warnings': [f for f in findings if f['kind'] == 'maintenance'],
            'direct_maintenance_warnings': [f for f in findings if f['kind'] == 'maintenance' and f['direct']],
            'native_libraries_audited': False, 'private_data_read': False}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lock', type=Path, default=Path('Cargo.lock'))
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    if args.output.exists():
        raise ValueError('Choose a new report path; existing files are never overwritten.')
    report = scan(args.lock.read_bytes())
    with args.output.open('x', encoding='utf-8', newline='\n') as output:
        json.dump(report, output, ensure_ascii=False, indent=2)
        output.write('\n')
    print(f"Checked {report['registry_packages']} public registry dependencies: "
          f"{len(report['vulnerabilities'])} vulnerabilities, "
          f"{len(report['maintenance_warnings'])} maintenance warnings.")
    for item in report['vulnerabilities'] + report['maintenance_warnings']:
        print(f"{item['kind']}: {item['package']} {item['version']} "
              f"{item['advisory']} — {item['summary']}")
    return 1 if report['vulnerabilities'] or report['direct_maintenance_warnings'] else 0


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (OSError, ValueError, KeyError, TypeError) as error:
        print(f'Dependency audit failed: {error}', file=sys.stderr)
        sys.exit(2)
