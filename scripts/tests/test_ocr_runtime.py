"""Keep native activation metadata out of the zero-capability reader bundle."""
import importlib.util
import copy
import hashlib
import json
import re
import struct
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location('verify_ocr_runtime', Path(__file__).parents[1] / 'verify_ocr_runtime.py')
runtime = importlib.util.module_from_spec(spec)
spec.loader.exec_module(runtime)


def image(resource_type=None):
    data = bytearray(1024)
    struct.pack_into('<I', data, 0x3c, 0x80)
    data[0x80:0x84] = b'PE\0\0'
    struct.pack_into('<HH', data, 0x84, 0x8664, 1)
    struct.pack_into('<H', data, 0x94, 240)
    opt = 0x98
    struct.pack_into('<H', data, opt, 0x20b)
    struct.pack_into('<IIII', data, opt + 240 + 8, 512, 0x1000, 512, 512)
    if resource_type is not None:
        struct.pack_into('<II', data, opt + 128, 0x1000, 64)
        struct.pack_into('<HH', data, 512 + 12, 0, 1)
        struct.pack_into('<II', data, 512 + 16, resource_type, 0x80000020)
    return bytes(data)


class NativeRuntimePolicy(unittest.TestCase):
    def test_reader_allowlist_matches_the_independently_pinned_native_inventory(self):
        root = Path(__file__).resolve().parents[2]
        inventory = json.loads((root / 'packaging/native/inventory.json').read_bytes())
        source = (root / 'crates/ocr/src/lib.rs').read_text(encoding='utf-8')
        block = re.search(r'pub const WINDOWS_RUNTIME_FILES: &\[&str\] = &\[(.*?)\];', source, re.S)
        self.assertIsNotNone(block)
        names = re.findall(r'"([^"]+)"', block[1])
        self.assertEqual(len(names), len(set(names)))
        self.assertEqual(set(names), set(inventory['runtime_dlls']) | {'eng.traineddata'})

    def test_manifest_rejects_old_unreviewed_and_tampered_runtime(self):
        model = b'SYNTHETIC MODEL CONTROL'
        inventory = {'runtime_dlls': ['pdfium.dll', 'tesseract.dll'],
                     'vcpkg_runtime_versions': {'tesseract': '5.5.5'},
                     'vcpkg_runtime_port_versions': {'tesseract': 0},
                     'vcpkg_commit': 'a' * 40, 'pdfium': {'build': '8165'},
                     'model_sha256': hashlib.sha256(model).hexdigest()}
        raw = json.dumps(inventory).encode()
        files = {'pdfium.dll': image(), 'tesseract.dll': image(), 'eng.traineddata': model}
        manifest = {'native_inventory_sha256': hashlib.sha256(raw).hexdigest(),
                    'native_runtime_versions': inventory['vcpkg_runtime_versions'],
                    'native_runtime_port_versions': inventory['vcpkg_runtime_port_versions'],
                    'vcpkg_commit': inventory['vcpkg_commit'], 'tesseract': '5.5.5', 'pdfium': '8165',
                    'model_sha256': inventory['model_sha256'], 'network_features': False,
                    'legacy_engine': False, 'dll_manifest_resources': False,
                    'files': [{'name': n, 'sha256': hashlib.sha256(b).hexdigest()} for n, b in files.items()]}
        runtime.verify_manifest(manifest, files, raw)
        for mutate in ('old', 'different_patch', 'tampered_dll', 'duplicate_entry', 'unexpected_dll'):
            changed, data = copy.deepcopy(manifest), dict(files)
            if mutate == 'old':
                changed['tesseract'] = '5.5.4'
            elif mutate == 'different_patch':
                changed['native_runtime_port_versions']['tesseract'] = 1
            elif mutate == 'tampered_dll':
                data['tesseract.dll'] += b'changed'
            elif mutate == 'duplicate_entry':
                changed['files'].append(changed['files'][0])
            else:
                data['unreviewed.dll'] = image()
            with self.assertRaises(AssertionError):
                runtime.verify_manifest(changed, data, raw)

    def test_images_without_resources_or_with_version_metadata_are_accepted(self):
        for data in [image(), image(16)]:
            self.assertFalse(runtime.has_activation_manifest(data))
            runtime.verify({'pdfium.dll': data, 'tesseract.dll': data, 'eng.traineddata': b'fictional'})

    def test_optional_dll_manifest_blocks_the_bundle(self):
        self.assertTrue(runtime.has_activation_manifest(image(24)))
        with self.assertRaisesRegex(AssertionError, 'activation manifest'):
            runtime.verify({'pdfium.dll': image(), 'tesseract.dll': image(24), 'eng.traineddata': b'fictional'})

    def test_malformed_resource_table_is_rejected(self):
        data = bytearray(image(24))
        struct.pack_into('<HH', data, 512 + 12, 65535, 65535)
        with self.assertRaisesRegex(AssertionError, 'resource table'):
            runtime.has_activation_manifest(data)

    def test_unmapped_resource_address_is_rejected(self):
        data = bytearray(image())
        struct.pack_into('<I', data, 0x98 + 128, 0x9000)
        with self.assertRaisesRegex(AssertionError, 'Unmapped'):
            runtime.has_activation_manifest(data)


if __name__ == '__main__':
    unittest.main()
