"""Installed Windows storage refusals and recovery with fictional data only."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import sqlite3
import subprocess


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def powershell(command, **environment):
    executable = shutil.which('pwsh.exe')
    if executable is None:
        raise RuntimeError('The Windows CI fixture requires PowerShell 7, matching its parent installer check.')
    result = subprocess.run(
        [executable, '-NoProfile', '-NonInteractive', '-Command', command],
        env={**os.environ, **{key: str(value) for key, value in environment.items()}},
        capture_output=True, text=True, timeout=30)
    if result.returncode != 0:
        raise RuntimeError('Synthetic PowerShell fixture failed: ' + result.stderr[:2000])
    return result.stdout.strip()


def junction(target, link):
    powershell('$ErrorActionPreference="Stop"; New-Item -ItemType Junction '
               '-Path $env:COMPLYPH_SYNTHETIC_LINK -Target $env:COMPLYPH_SYNTHETIC_TARGET | Out-Null',
               COMPLYPH_SYNTHETIC_LINK=link, COMPLYPH_SYNTHETIC_TARGET=target)


def acl(path):
    return powershell('(Get-Acl -LiteralPath $env:COMPLYPH_SYNTHETIC_TARGET).Sddl',
                      COMPLYPH_SYNTHETIC_TARGET=path)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--application', type=Path, required=True)
    parser.add_argument('--fixture-directory', type=Path, required=True)
    parser.add_argument('--version', required=True)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    assert os.name == 'nt' and os.environ.get('GITHUB_ACTIONS') == 'true'
    assert re.fullmatch(r'[0-9a-f]{40}', os.environ['GITHUB_SHA'])
    assert re.fullmatch(r'\d+\.\d+\.\d+', args.version)
    application = args.application.resolve(strict=True)
    assert application.name == 'ComplyPH.exe'
    updater = application.with_name('complyph-updater.exe')
    assert updater.is_file()
    root = args.fixture_directory.resolve()
    root.mkdir(exist_ok=False)
    original = root / 'SYNTHETIC-document.docx'
    original.write_bytes((application.parent / 'Samples/Synthetic labour issues.docx').read_bytes())
    original_hash = digest(original)
    context = root / 'scope.json'
    scope = json.loads((application.parent / 'Samples/expected-checks.json').read_text(encoding='utf-8-sig'))['context']
    context.write_text(json.dumps(scope), encoding='utf-8')
    workspace = root / 'SYNTHETIC-workspace'

    def invoke(name, data, *arguments, success=True):
        output = root / (name + '.json')
        result = subprocess.run([str(application), *map(str, arguments), '--output', str(output),
                                 '--data-dir', str(data)], capture_output=True, text=True, timeout=90)
        assert (result.returncode == 0) is success, f'{name}: {result.stderr[:1000]}'
        return json.loads(output.read_text(encoding='utf-8-sig')) if success else None

    review = invoke('initial-review', workspace, '--check-file', original, '--context', context)
    review_id = review['id']
    before = invoke('initial-state', workspace, '--review-state', review_id)
    before.pop('captured_at')
    cases = []

    unrelated = root / 'SYNTHETIC-unrelated-directory'
    unrelated.mkdir()
    sentinel = unrelated / 'keep.txt'
    sentinel.write_text('SYNTHETIC SENTINEL', encoding='utf-8')
    directory_acl, sentinel_hash = acl(unrelated), digest(sentinel)
    alias = root / 'SYNTHETIC-directory-alias'
    junction(unrelated, alias)
    invoke('ancestor-refused', alias / 'new-workspace', '--read-file', original, success=False)
    assert sorted(path.name for path in unrelated.iterdir()) == ['keep.txt']
    assert acl(unrelated) == directory_acl and digest(sentinel) == sentinel_hash
    cases.append('linked_ancestor_refused_without_target_changes')

    def victim(name):
        path = root / (name + '-SYNTHETIC.sqlite3')
        with sqlite3.connect(path) as connection:
            connection.execute('CREATE TABLE unrelated(value TEXT)')
            connection.execute("INSERT INTO unrelated VALUES ('SYNTHETIC ONLY')")
        return path, digest(path), acl(path)

    database, initial_hash, initial_acl = victim('private')
    redirected = root / 'SYNTHETIC-linked-workspace'
    invoke('initialize-linked-workspace', redirected, '--read-file', original)
    database_path = redirected / 'private/workspace.sqlite3'
    database_path.rename(database_path.with_suffix('.retained'))
    os.link(database, database_path)
    invoke('database-refused', redirected, '--read-file', original, success=False)
    assert digest(database) == initial_hash, 'Refused hard-linked database bytes changed'
    assert acl(database) == initial_acl, 'Refused hard-linked database ACL changed'
    cases.append('hardlinked_workspace_refused_without_target_changes')

    catalog, initial_hash, initial_acl = victim('catalog')
    library = root / 'SYNTHETIC-linked-library'
    library.mkdir()
    os.link(catalog, library / 'catalog.sqlite3')
    result = subprocess.run([str(updater), '--status', '--library-dir', str(library)],
                            capture_output=True, text=True, timeout=90)
    assert result.returncode != 0, 'A hard-linked public catalog was accepted'
    assert digest(catalog) == initial_hash, 'Refused hard-linked catalog bytes changed'
    assert acl(catalog) == initial_acl, 'Refused hard-linked catalog ACL changed'
    cases.append('hardlinked_catalog_refused_without_target_changes')

    for suffix in ('-wal', '-shm', '-journal'):
        sidecar, initial_hash, initial_acl = victim('sidecar' + suffix)
        data = root / ('SYNTHETIC-sidecar' + suffix)
        invoke('initialize-sidecar' + suffix, data, '--read-file', original)
        sidecar_path = data / ('private/workspace.sqlite3' + suffix)
        assert not sidecar_path.exists(), 'SQLite did not finish closing its synthetic workspace'
        os.link(sidecar, sidecar_path)
        invoke('sidecar-refused' + suffix, data, '--read-file', original, success=False)
        assert digest(sidecar) == initial_hash, 'Refused hard-linked sidecar bytes changed: ' + suffix
        assert acl(sidecar) == initial_acl, 'Refused hard-linked sidecar ACL changed: ' + suffix
        cases.append('hardlinked_sidecar_refused' + suffix)

    documents = root / 'SYNTHETIC-selected-documents'
    documents.mkdir()
    selected = documents / original.name
    selected.write_bytes(original.read_bytes())
    selected_alias = root / 'SYNTHETIC-selected-alias'
    junction(documents, selected_alias)
    reading = invoke('selected-alias-readable', workspace, '--read-file', selected_alias / original.name)
    assert reading['report']['status'] == 'ready'
    after = invoke('retained-state', workspace, '--review-state', review_id)
    after.pop('captured_at')
    assert before == after and digest(original) == original_hash and digest(selected) == original_hash
    assert len(cases) == 6
    report = {'profile': 'file-access-installed-v1', 'version': args.version,
              'source_commit': os.environ['GITHUB_SHA'], 'synthetic_only': True, 'passed': True,
              'negative_cases': cases, 'selected_document_alias_readable': True,
              'saved_review_preserved': True, 'originals_unchanged': True}
    with args.output.open('x', encoding='utf-8') as output:
        json.dump(report, output, indent=2)
        output.write('\n')
    print('Six installed storage refusals, normal selected alias and saved review preservation passed.')


if __name__ == '__main__':
    main()
