"""Check native OSV source-commit reviews before publication; not a full audit."""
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
PROFILE = 'complyph-native-osv-preflight-1'


def scan(inventory_raw, reviews_raw, *, fetch=audit.json_request,
         read_file=lambda path: (ROOT / path).read_bytes(), now=None):
    now = now or dt.datetime.now(dt.timezone.utc)
    inventory = audit.load_inventory(inventory_raw)
    audit.validate_overlays(inventory)
    digest = hashlib.sha256(inventory_raw).hexdigest()
    reviews = json.loads(reviews_raw)
    # Refuse stale or changed source/build bindings before spending network calls.
    audit.apply_reviews([], reviews, digest, read_file, now.date())
    findings, queries = audit.commit_findings(inventory['components'], fetch)
    if not queries:
        raise ValueError('The native inventory has no source commits to check.')
    unresolved, reviewed = audit.apply_reviews(findings, reviews, digest, read_file, now.date())
    return {
        'profile': PROFILE,
        'checked_at': now.isoformat(),
        'status': 'needs_review' if unresolved else 'clear',
        'diagnostic_only': True,
        'release_eligible': False,
        'scope': 'OSV source-commit metadata only; full native audit and exact-source CI required.',
        'inventory_sha256': digest,
        'reviews_sha256': hashlib.sha256(reviews_raw).hexdigest(),
        'source_commit_queries': queries,
        'matched_advisories': len(findings),
        'reviewed_matches': reviewed,
        'unresolved_matches': unresolved,
        'source_bindings_verified': True,
        'overlays_verified': True,
        'private_data_read': False,
        'native_binaries_executed': False,
    }


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, required=True, help='A new diagnostic JSON report.')
    args = parser.parse_args(argv)
    try:
        if Path.cwd().resolve() != ROOT:
            raise ValueError('Run the native OSV preflight from the repository root.')
        if args.output.exists():
            raise ValueError('Choose a new report path; existing evidence is never overwritten.')
        report = scan((ROOT / audit.INVENTORY).read_bytes(), (ROOT / audit.REVIEWS).read_bytes())
        args.output.parent.mkdir(parents=True, exist_ok=True)
        audit.write_new(args.output, report)
        print(f"Native OSV preflight: {len(report['source_commit_queries'])} source-commit queries, "
              f"{len(report['unresolved_matches'])} unresolved matches. "
              'Diagnostic only; the full native audit and CI remain required.')
        for finding in report['unresolved_matches']:
            print(f"{finding['component']}: {finding['advisory']}")
        return 1 if report['unresolved_matches'] else 0
    except (OSError, ValueError, KeyError, TypeError) as error:
        print(f'Native OSV preflight failed: {error}', file=sys.stderr)
        return 2


if __name__ == '__main__':
    sys.exit(main())
