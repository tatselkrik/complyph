"""Keep native activation metadata out of the zero-capability reader bundle."""
import importlib.util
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
