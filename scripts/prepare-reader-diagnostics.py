"""Prepare the exact released OCR runtime for branch-only Windows diagnostics."""
import hashlib
import json
import os
from pathlib import Path
import urllib.request
import zipfile

from verify_ocr_runtime import verify, verify_manifest

ROOT = Path(__file__).resolve().parents[1]
URL = ('https://github.com/tatselkrik/complyph/releases/download/v0.17.2/'
       'ComplyPH-Windows-x64-0.17.2.zip')
DIGEST = 'c0a2028c4ba1014988f5e6222efeea518d9f5344a0b94f18c608440f46f23797'


def main():
    assert os.name == 'nt' and os.environ.get('GITHUB_ACTIONS') == 'true'
    target = ROOT / 'target/reader-diagnostic-runtime'
    target.mkdir(parents=True, exist_ok=False)
    archive = ROOT / 'target/reader-runtime-v0.17.2.zip'
    digest = hashlib.sha256()
    size = 0
    with urllib.request.urlopen(URL, timeout=60) as response, archive.open('xb') as output:
        while chunk := response.read(128 * 1024):
            size += len(chunk)
            assert size <= 128 * 1024 * 1024, 'Unexpected diagnostic archive size'
            digest.update(chunk)
            output.write(chunk)
    assert digest.hexdigest() == DIGEST, 'The released runtime archive hash changed'
    inventory_bytes = (ROOT / 'packaging/native/inventory.json').read_bytes()
    inventory = json.loads(inventory_bytes)
    expected = set(inventory['runtime_dlls']) | {'eng.traineddata'}
    with zipfile.ZipFile(archive) as package:
        prefix = 'ComplyPH/OCR/'
        manifest_bytes = package.read(prefix + 'runtime-manifest.json')
        manifest = json.loads(manifest_bytes.decode('utf-8-sig'))
        files = {}
        for name in expected:
            assert Path(name).name == name and '/' not in name and '\\' not in name
            entry = package.getinfo(prefix + name)
            assert entry.file_size < 128 * 1024 * 1024
            files[name] = package.read(entry)
        verify_manifest(manifest, files, inventory_bytes)
        verify(files)
        for name, data in files.items():
            with (target / name).open('xb') as output:
                output.write(data)
        (target / 'runtime-manifest.json').write_bytes(manifest_bytes)
    with Path(os.environ['GITHUB_ENV']).open('a', encoding='utf-8') as output:
        output.write('COMPLYPH_OCR_DIR=' + str(target) + '\n')
    reports = ROOT / 'dist/reader-startup-diagnostics'
    reports.mkdir(parents=True, exist_ok=True)
    (reports / 'runtime.json').write_text(json.dumps({
        'profile': 'reader-startup-diagnostics-v1', 'release_eligible': False,
        'runtime_release': 'v0.17.2', 'archive_sha256': DIGEST,
        'inventory_sha256': hashlib.sha256(inventory_bytes).hexdigest(),
        'files_verified': len(files), 'source_commit': os.environ['GITHUB_SHA'],
    }, indent=2) + '\n', encoding='utf-8')
    print('Prepared hash-verified v0.17.2 OCR runtime for diagnostics only.')


if __name__ == '__main__':
    main()
