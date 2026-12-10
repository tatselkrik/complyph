"""Require GitHub signature verification for the exact CI candidate commit."""
import argparse
import json
from pathlib import Path
import re
import sys


class SignatureError(ValueError):
    """The candidate has no acceptable GitHub signature record."""


def verify(metadata, expected_commit):
    if not isinstance(expected_commit, str) or not re.fullmatch(r'[0-9a-f]{40}', expected_commit):
        raise SignatureError('Expected a full lowercase commit SHA, not a branch or abbreviated SHA.')
    if not isinstance(metadata, dict) or metadata.get('sha') != expected_commit:
        raise SignatureError('GitHub metadata does not describe the exact candidate commit.')
    commit = metadata.get('commit')
    verification = commit.get('verification') if isinstance(commit, dict) else None
    if not isinstance(verification, dict):
        raise SignatureError('GitHub signature verification metadata is missing.')
    if verification.get('verified') is not True:
        raise SignatureError('The candidate commit is not verified by GitHub; publish a signed commit.')
    if verification.get('reason') != 'valid':
        raise SignatureError('GitHub did not report a valid signature for the candidate commit.')
    return expected_commit


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--commit', required=True, help='Exact PR head or pushed commit SHA.')
    parser.add_argument('--metadata', required=True, type=Path, help='Fresh GitHub commit API JSON.')
    args = parser.parse_args(argv)
    try:
        metadata = json.loads(args.metadata.read_text(encoding='utf-8'))
    except (OSError, UnicodeError, json.JSONDecodeError):
        print('Commit signature check failed: cannot read valid JSON metadata.', file=sys.stderr)
        return 1
    try:
        commit = verify(metadata, args.commit)
    except SignatureError as error:
        print(f'Commit signature check failed: {error}', file=sys.stderr)
        return 1
    print(f'GitHub verified the signature of candidate {commit}.')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
