"""Generate/check synthetic protocol seeds; never read document or user storage."""
import argparse
import copy
import hashlib
import json
from pathlib import Path
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[1]
MAX_CASE = 16 * 1024
TARGETS = ('reader_frames', 'reader_readiness', 'reading_metadata')


def encoded(value):
    return (json.dumps(value, ensure_ascii=True, sort_keys=True,
                       separators=(',', ':')) + '\n').encode('ascii')


def frame(body):
    return len(body).to_bytes(4, 'little') + body


def proof(version, platform, ocr=False, winsock=False):
    return dict(profile='document-reader-isolation-v1', version=version,
                mechanism=('windows_lpac_no_capabilities' if platform == 'windows'
                           else 'linux_seccomp_offline'),
                network_probe=('windows_winsock_unavailable' if winsock else
                               'windows_socket_permission_denied' if platform == 'windows'
                               else 'seccomp_socket_denied'),
                private_read_denied=True, private_write_denied=True,
                file_creation_denied=True, tcp_denied=True, udp_denied=True,
                child_process_denied=True, ocr_prepared=ocr, additional_landlock=False,
                parent_impersonation_denied=True, lpac_all_packages_denied=True,
                private_desktop_verified=True)


def seeds(version):
    result = {}

    def add(target, name, data):
        if len(data) > MAX_CASE:
            raise ValueError('Seed exceeds the fuzz input limit.')
        result[f'{target}/{name}'] = data

    raw_frames = {
        'empty': b'', 'partial-header': b'\x01\x00',
        'maximum-length-header': b'\xff' * 4,
        'zero-length': frame(b''), 'one-byte': frame(b'S'),
        'truncated-body': b'\x04\x00\x00\x00S',
        'trailing-bytes': frame(b'S') + b'SYNTHETIC TRAILING DATA',
        'ready-limit': frame(b'S' * 8192),
        'over-ready-limit': frame(b'S' * 8193),
    }
    for name, data in raw_frames.items():
        add('reader_frames', name, data)
    linux = proof(version, 'linux')
    messages = {
        'stage': {'type': 'stage', 'stage': 'pipe_identity'},
        'ready': {'type': 'ready', 'proof': linux},
        'failed': {'type': 'failed', 'message': 'SYNTHETIC READER FAILURE'},
        'probe-request': {'files': ['synthetic/canary.txt']},
        'probe-reply': {'type': 'probe', 'proof': linux,
                        'files_tested': 1, 'all_files_denied': True},
        'startup': {'format': 'pdf', 'settings': None, 'probe': True,
                    'canary': 'synthetic/canary.txt', 'tcp_port': 1, 'udp_port': 1,
                    'windows_desktop': None},
        'read-reply': {'type': 'read', 'report': {
            'engine': 'complyph-text-2', 'format': 'pdf', 'status': 'unreadable',
            'summary': 'SYNTHETIC UNREADABLE INPUT', 'units': [], 'warnings': []}},
        'unknown-field': {'files': [], 'unexpected': 'SYNTHETIC ONLY'},
    }
    for name, message in messages.items():
        add('reader_frames', f'{name}.json', encoded(message))
        add('reader_frames', f'{name}.frame', frame(encoded(message)))
    for platform, probe, winsock in (('linux', 'socket', False),
                                     ('windows', 'socket', False),
                                     ('windows', 'winsock', True)):
        for ocr in (False, True):
            add('reader_readiness', f'{platform}-{probe}-ocr-{str(ocr).lower()}.json',
                encoded(proof(version, platform, ocr, winsock)))
    for field in ('private_read_denied', 'private_write_denied', 'file_creation_denied',
                  'tcp_denied', 'udp_denied', 'child_process_denied',
                  'parent_impersonation_denied', 'lpac_all_packages_denied',
                  'private_desktop_verified'):
        add('reader_readiness', f'denied-{field}.json', encoded(dict(linux, **{field: False})))
    for field in ('profile', 'version', 'mechanism', 'network_probe'):
        add('reader_readiness', f'wrong-{field}.json',
            encoded(dict(linux, **{field: 'synthetic-invalid'})))
    add('reader_readiness', 'unknown-field.json', encoded(dict(linux, unexpected=True)))
    add('reader_readiness', 'wrong-type.json', encoded(dict(linux, tcp_denied='true')))
    add('reader_readiness', 'missing-fields.json', b'{}\n')
    add('reader_readiness', 'truncated.json', encoded(linux)[:64])
    for name, value in metadata_cases().items():
        add('reading_metadata', name, encoded(value))
    return result


def metadata_cases():
    processing = dict(width=2800, height=2800, deskew_hundredths=300,
                      contrast_stretched=False, contrast_low=0, contrast_high=255,
                      skew_limit_reached=False, table_lines_detected=False)
    unit = dict(location=dict(type='pdf_page', page=1), text='é₱😀 SYNTHETIC')
    page = dict(page=1, words=1, uncertain=[dict(start=0, end=2, confidence=7999)],
                processing=processing)
    current = dict(engine='complyph-ocr-2', format='pdf', status='ready',
                   summary='SYNTHETIC OCR METADATA ONLY', units=[unit], warnings=[],
                   ocr=dict(engine_version='synthetic', renderer='pdfium-8165', language='eng',
                            model_sha256='7d4322bd2a7749724879683fc3912cb542f19906c83bcc1a52132556427170b2',
                            confidence_threshold=8000, pages=[page],
                            processing=dict(profile='complyph-raster-1', settings=dict(
                                rotation='none', layout='auto', enhance_scan=True))))
    legacy = copy.deepcopy(current)
    legacy['engine'] = 'complyph-ocr-1'
    del legacy['ocr']['processing']
    del legacy['ocr']['pages'][0]['processing']
    word = dict(engine='complyph-text-2', format='docx', status='ready',
                summary='SYNTHETIC CACHE METADATA ONLY', warnings=[],
                units=[dict(location=dict(type='word_paragraph', part='word/document.xml',
                                          paragraph=1, table_cell=None), text='SYNTHETIC WORD')],
                reading=dict(profile='word-xml-3', details=[]))
    old_word = copy.deepcopy(word)
    old_word['reading']['profile'] = 'word-xml-2'
    missing_word = copy.deepcopy(word)
    del missing_word['reading']
    pdf = dict(engine='complyph-text-2', format='pdf', status='ready',
               summary='SYNTHETIC PDF CACHE ONLY', warnings=[], units=[unit])
    cases = {'ocr-current.json': current, 'ocr-legacy.json': legacy,
             'text-word-current.json': word, 'text-word-old.json': old_word,
             'text-word-missing-profile.json': missing_word, 'text-pdf.json': pdf}
    for count, name in [(20, 'ocr-twenty-pages.json'), (21, 'ocr-too-many-pages.json')]:
        report = copy.deepcopy(current)
        report['units'] = [dict(location=dict(type='pdf_page', page=i), text=unit['text'])
                           for i in range(1, count + 1)]
        report['ocr']['pages'] = [dict(copy.deepcopy(page), page=i) for i in range(1, count + 1)]
        cases[name] = report
    for field, value in [('start', 1), ('end', 1), ('end', 18446744073709551615),
                         ('confidence', 8000)]:
        report = copy.deepcopy(current)
        report['ocr']['pages'][0]['uncertain'][0][field] = value
        cases[f'ocr-unsafe-{field}-{value}.json'] = report
    hybrid = copy.deepcopy(legacy)
    hybrid['ocr']['processing'] = copy.deepcopy(current['ocr']['processing'])
    cases['ocr-mixed-provenance.json'] = hybrid
    wrong_model = copy.deepcopy(current)
    wrong_model['ocr']['model_sha256'] = 'synthetic-invalid'
    cases['ocr-wrong-model.json'] = wrong_model
    cases['processing-valid.json'] = processing
    for field, values in [('width', [0, 2801, 4294967295]), ('height', [0, 2801]),
                          ('deskew_hundredths', [-32768, -301, 301, 32767]),
                          ('contrast_high', [0])]:
        for value in values:
            cases[f'processing-{field}-{value}.json'] = dict(processing, **{field: value})
    return cases


def verify(root=ROOT, *, write=False):
    version = tomllib.loads((root / 'Cargo.toml').read_text(encoding='utf-8'))[
        'workspace']['package']['version']
    expected = seeds(version)
    seed_root = root / 'fuzz' / 'seeds'
    manifest_path = root / 'fuzz' / 'seeds.json'
    manifest = encoded({'profile': 'reader-protocol-seeds-v1', 'app_version': version,
                        'files': {name: hashlib.sha256(data).hexdigest()
                                  for name, data in sorted(expected.items())}})
    if write:
        for name, data in expected.items():
            path = seed_root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
        manifest_path.write_bytes(manifest)
    actual = {p.relative_to(seed_root).as_posix() for p in seed_root.rglob('*') if p.is_file()}
    if actual != set(expected):
        raise ValueError('Seed inventory changed; review it before regeneration.')
    for name, data in expected.items():
        if (seed_root / name).read_bytes() != data:
            raise ValueError(f'Synthetic seed changed: {name}; use --write after review.')
    if manifest_path.read_bytes() != manifest:
        raise ValueError('Seed hashes/version do not match the reviewed generator.')
    return len(expected)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--write', action='store_true', help='Regenerate reviewed seeds and hashes.')
    args = parser.parse_args()
    print(f'Verified {verify(write=args.write)} synthetic protocol seeds.')


if __name__ == '__main__':
    try:
        main()
    except (OSError, ValueError, KeyError) as error:
        print(f'Seed verification failed: {error}', file=sys.stderr)
        sys.exit(1)
