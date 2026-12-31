"""Recreate or check test-only synthetic accuracy documents; standard library only."""
import argparse
import json
from pathlib import Path
import re
import textwrap
from xml.sax.saxutils import escape
from zipfile import ZipFile, ZipInfo, ZIP_STORED
from io import BytesIO

ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT / 'crates/checks/tests/fixtures/accuracy'
BANNER = 'SYNTHETIC ACCURACY TEST ONLY. NOT A LEGAL TEMPLATE.'
CONDITION = 'Unless the separately reviewed exception applies to this stated term.'
W = 'http://schemas.openxmlformats.org/wordprocessingml/2006/main'


def paragraphs(rules, kind):
    if kind == 'missing':
        return ['Fictional administration note. No numeric policy statements are supplied.']
    result = []
    for rule in rules:
        if kind in ('control', 'wrapped', 'embedded', 'malformed'):
            result.append(rule['meets'])
        elif kind == 'inline_condition':
            result.append(rule['meets'].removesuffix('.') + '; ' + CONDITION)
        elif kind == 'following_condition':
            result.extend([rule['meets'], CONDITION])
        elif kind == 'conflict':
            result.extend([rule['meets'], rule['issue']])
        elif kind == 'paraphrase':
            result.append(rule['paraphrase'])
        elif kind == 'questions':
            result.append(rule['issue'].removesuffix('.') + '?')
        elif kind == 'mixed':
            # One fictional policy with neighboring, independently assessed terms.
            if rule['id'] in ('PH-LAB-083-01', 'PH-SSS-EMPLOYEE-01',
                              'PH-HDMF-EE-HIGH-01', 'PH-HDMF-EE-LOW-01'):
                result.append(rule['issue'])
            elif rule['id'] == 'PH-LAB-087-01':
                result.append(rule['issue'].removesuffix('.') + '; ' + CONDITION)
            elif rule['id'] == 'PH-OSH-008-01':
                result.append(rule['paraphrase'])
            elif rule['id'] == 'PH-PHIC-CEILING-01':
                result.extend([rule['issue'], rule['meets']])
            elif rule['id'] != 'PH-SSS-EMPLOYER-01':
                result.append(rule['meets'])
        else:
            raise ValueError('Unknown fixture kind: ' + kind)
    return result


def docx(lines, kind):
    body = []
    for line in [BANNER, *lines]:
        pieces = textwrap.wrap(line, width=35, break_long_words=False) if kind == 'wrapped' else [line]
        runs = '<w:br/>'.join('<w:t xml:space="preserve">' + escape(piece) + '</w:t>' for piece in pieces)
        body.append('<w:p><w:r>' + runs + '</w:r></w:p>')
    if kind == 'embedded':
        body.append('<w:p><w:r><w:object><w:object/></w:object></w:r></w:p>')
    xml = '<w:document xmlns:w="' + W + '"><w:body>' + ''.join(body) + '</w:body></w:document>'
    if kind == 'malformed':
        # A valid ZIP with mismatched Word tags, including otherwise readable text.
        xml = xml.replace('</w:body>', '</w:document>')
    parts = {
        '[Content_Types].xml': '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>',
        '_rels/.rels': '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>',
        'word/document.xml': xml,
    }
    output = BytesIO()
    with ZipFile(output, 'w', ZIP_STORED) as archive:
        for name, source in parts.items():
            info = ZipInfo(name, (2026, 1, 1, 0, 0, 0))
            info.create_system = 3
            info.external_attr = 0o600 << 16
            archive.writestr(info, source.encode('utf-8'))
    return output.getvalue()


def pdf(lines):
    # Keep each complete statement on one page, with visible soft line wrapping.
    pages, page = [], [BANNER, '']
    for line in lines:
        block = textwrap.wrap(line, width=90, break_long_words=False) + ['']
        if len(page) + len(block) > 34:
            pages.append(page)
            page = [BANNER, '']
        page.extend(block)
    pages.append(page)
    objects = [
        b'<< /Type /Catalog /Pages 2 0 R >>',
        ('<< /Type /Pages /Kids [' + ' '.join(f'{4 + index * 2} 0 R' for index in range(len(pages)))
         + f'] /Count {len(pages)} >>').encode('ascii'),
        b'<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>',
    ]
    for index, page in enumerate(pages):
        stream = 'BT /F1 9 Tf 24 560 Td 14 TL\n' + '\nT*\n'.join(
            '(' + line.replace('\\', '\\\\').replace('(', '\\(').replace(')', '\\)') + ') Tj'
            for line in page) + '\nET'
        data = stream.encode('ascii')
        objects.extend([
            f'<< /Type /Page /Parent 2 0 R /MediaBox [0 0 842 595] /Resources << /Font << /F1 3 0 R >> >> /Contents {5 + index * 2} 0 R >>'.encode('ascii'),
            f'<< /Length {len(data)} >>\nstream\n'.encode('ascii') + data + b'\nendstream',
        ])
    output, offsets = bytearray(b'%PDF-1.4\n'), [0]
    for index, item in enumerate(objects, 1):
        offsets.append(len(output))
        output.extend(f'{index} 0 obj\n'.encode('ascii') + item + b'\nendobj\n')
    xref = len(output)
    output.extend(f'xref\n0 {len(offsets)}\n0000000000 65535 f \n'.encode('ascii'))
    for offset in offsets[1:]:
        output.extend(f'{offset:010} 00000 n \n'.encode('ascii'))
    output.extend(f'trailer\n<< /Size {len(offsets)} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n'.encode('ascii'))
    return bytes(output)


def build(corpus):
    assert corpus['profile'] == 'synthetic-accuracy-v1' and corpus['synthetic_only'] is True
    assert len(corpus['rules']) == len({rule['id'] for rule in corpus['rules']}) == 20
    documents = {}
    for case in corpus['documents']:
        name = case['name']
        if not re.fullmatch(r'Synthetic accuracy [a-z ]+\.(?:docx|pdf)', name):
            raise ValueError('Unsafe synthetic fixture name: ' + name)
        assert name not in documents and case['band'] in ('high', 'low')
        excluded = 'PH-HDMF-EE-LOW-01' if case['band'] == 'high' else 'PH-HDMF-EE-HIGH-01'
        rules = [rule for rule in corpus['rules'] if rule['id'] != excluded]
        lines = paragraphs(rules, case['kind'])
        documents[name] = pdf(lines) if name.endswith('.pdf') else docx(lines, case['kind'])
    for title, lines in corpus['workplace'].items():
        if not re.fullmatch(r'[a-z]+(?: [a-z]+)*', title):
            raise ValueError('Unsafe workplace fixture name: ' + title)
        for extension in ['docx', 'pdf']:
            name = f'Synthetic accuracy {title}.{extension}'
            if name in documents:
                raise ValueError('Duplicate synthetic fixture name: ' + name)
            documents[name] = pdf(lines) if extension == 'pdf' else docx(lines, 'workplace')
    return documents


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true', help='Read-only byte comparison with committed fixtures.')
    args = parser.parse_args()
    corpus = json.loads((FIXTURES / 'corpus.json').read_text(encoding='utf-8'))
    documents = build(corpus)
    for name, content in documents.items():
        target = FIXTURES / name
        if args.check:
            if not target.is_file() or target.read_bytes() != content:
                raise SystemExit('Missing or stale synthetic fixture: ' + name)
        else:
            target.write_bytes(content)
    print(f'{"Verified" if args.check else "Generated"} {len(documents)} test-only accuracy documents.')


if __name__ == '__main__':
    main()
