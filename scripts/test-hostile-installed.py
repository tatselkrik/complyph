"""Installed Windows duplicate-DOCX rejection/recovery; synthetic CI workspace only."""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import re
import sqlite3
import subprocess
import warnings
import zipfile


def package(duplicate=False):
    output = io.BytesIO()
    parts = [('[Content_Types].xml', '<Types/>'),
             ('word/document.xml', word('Normal daily working hours are 9 hours.'))]
    if duplicate:
        parts.append(('word/document.xml', word('Normal daily working hours are 8 hours.')))
    with warnings.catch_warnings(record=True) as notices:
        warnings.simplefilter('always', UserWarning)
        with zipfile.ZipFile(output, 'w', compression=zipfile.ZIP_DEFLATED) as archive:
            for name, text in parts:
                entry = zipfile.ZipInfo(name, date_time=(2020, 1, 1, 0, 0, 0))
                entry.compress_type = zipfile.ZIP_DEFLATED
                archive.writestr(entry, text)
    assert len(notices) == int(duplicate)
    assert all('Duplicate name' in str(n.message) and 'word/document.xml' in str(n.message)
               for n in notices)
    result = output.getvalue()
    with zipfile.ZipFile(io.BytesIO(result)) as archive:
        assert archive.namelist().count('word/document.xml') == (2 if duplicate else 1)
        if duplicate:
            documents = [archive.read(i) for i in archive.infolist() if i.filename == 'word/document.xml']
            assert documents[0] != documents[1]
    return result


def word(text):
    return ("<w:document xmlns:w='http://schemas.openxmlformats.org/wordprocessingml/2006/main'>"
            '<w:body><w:p><w:r><w:t>' + text + '</w:t></w:r></w:p></w:body></w:document>')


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
    root = args.fixture_directory.resolve()
    root.mkdir(exist_ok=False)
    data = root / 'SYNTHETIC-workspace'
    original = root / 'SYNTHETIC-only.docx'
    good, hostile = package(), package(duplicate=True)
    original.write_bytes(good)
    scope = root / 'scope.json'
    context = json.loads((application.parent / 'Samples/expected-checks.json').read_text(encoding='utf-8-sig'))['context']
    scope.write_text(json.dumps(context), encoding='utf-8')

    def invoke(name, *arguments):
        output = root / (name + '.json')
        result = subprocess.run([str(application), *map(str, arguments), '--output', str(output),
                                 '--data-dir', str(data)], capture_output=True, text=True, timeout=90)
        assert result.returncode == 0, f'{name} failed: {result.stderr[:1000]}'
        return json.loads(output.read_text(encoding='utf-8-sig'))

    def state(name, review_id):
        value = invoke(name, '--review-state', review_id)
        # View capture time is transient; original review/action timestamps stay bound.
        value.pop('captured_at')
        return value

    review = invoke('initial-review', '--check-file', original, '--context', scope)
    review_id = review['id']
    before = state('initial-state', review_id)
    action = root / 'action.json'
    action.write_text(json.dumps({'review_fingerprint': before['review_fingerprint'],
                                 'rule_id': review['review']['findings'][0]['rule_id'],
                                 'expected_revision': 0, 'reviewer': 'SYNTHETIC installed tester',
                                 'note': 'SYNTHETIC note preserved across rejected duplicate parts.',
                                 'status': 'acknowledged'}), encoding='utf-8')
    invoke('noted-review', '--review-action', review_id, '--metadata', action)
    before = state('noted-state', review_id)
    assert len(before['events']) == 1 and before['events'][0]['new_status'] == 'acknowledged'
    assert before['reading_context']['reading']['profile'] == 'word-xml-3'
    reading_id = before['document_version']['reading_id']
    assert isinstance(reading_id, int)

    def preserved_rows():
        with sqlite3.connect(data / 'private/workspace.sqlite3') as connection:
            assert connection.execute('PRAGMA user_version').fetchone()[0] == 7
            assert connection.execute('SELECT COUNT(*) FROM review_runs').fetchone()[0] == 1
            return {
                'review': connection.execute('SELECT * FROM review_runs WHERE id=?', (review_id,)).fetchall(),
                'actions': connection.execute('SELECT * FROM review_actions WHERE review_id=? ORDER BY id', (review_id,)).fetchall(),
                'reading': connection.execute('SELECT * FROM document_readings WHERE id=?', (reading_id,)).fetchall(),
                'link': connection.execute('SELECT * FROM review_version_links WHERE review_id=?', (review_id,)).fetchall(),
            }

    rows = preserved_rows()
    assert rows['reading'] and rows['link']
    catalog = data / 'library/catalog.sqlite3'
    public_hash = hashlib.sha256(catalog.read_bytes()).hexdigest()
    with sqlite3.connect(catalog) as connection:
        assert connection.execute('PRAGMA user_version').fetchone()[0] == 5
    original.write_bytes(hostile)
    # Explicit synthetic legacy-cache fixture: old readers accepted the last
    # duplicate part. This mutable cache must not bypass the new confined read.
    with sqlite3.connect(data / 'private/workspace.sqlite3') as connection:
        cached = json.loads(connection.execute('SELECT value FROM document_extractions WHERE document_id=?',
                                               (review['document_id'],)).fetchone()[0])
        cached['sha256'] = hashlib.sha256(hostile).hexdigest()
        cached['report']['reading']['profile'] = 'word-xml-2'
        cached['report']['units'][0]['text'] = 'Normal daily working hours are 8 hours.'
        connection.execute('UPDATE document_extractions SET value=? WHERE document_id=?',
                           (json.dumps(cached), review['document_id']))
    rejected = invoke('rejected', '--read-file', original)
    assert rejected['report']['status'] == 'unreadable' and rejected['report']['units'] == []
    assert original.read_bytes() == hostile
    assert preserved_rows() == rows and state('after-rejection', review_id) == before
    original.write_bytes(good)
    recovered = invoke('recovered', '--read-file', original)
    assert recovered['report']['status'] == 'ready'
    assert recovered['report']['reading']['profile'] == 'word-xml-3'
    assert any('Normal daily working hours are 9 hours.' in u['text'] for u in recovered['report']['units'])
    assert original.read_bytes() == good
    assert preserved_rows() == rows and state('after-recovery', review_id) == before
    assert hashlib.sha256(catalog.read_bytes()).hexdigest() == public_hash
    result = dict(profile='hostile-document-installed-v1', version=args.version,
                  source_commit=os.environ['GITHUB_SHA'], synthetic_only=True, passed=True,
                  duplicate_entries=2, duplicate_status='unreadable', no_partial_text=True,
                  original_unchanged=True, saved_review_and_note_preserved=True,
                  retained_reading_preserved=True, no_automatic_review=True,
                  word_cache_profile='word-xml-3', legacy_cache_fixture_injected=True,
                  legacy_word_cache_revalidated=True,
                  public_catalog_preserved=True, recovery_status='ready', recovery_original_unchanged=True,
                  private_schema=7, public_schema=5)
    args.output.write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
