import struct
import unittest

from verify_apk_native import verify_elf


def elf_fixture(elf_class, machine, alignment=16384):
    data = bytearray(128)
    data[:6] = bytes.fromhex("7f454c46") + bytes((elf_class, 1))
    struct.pack_into("<H", data, 18, machine)
    if elf_class == 2:
        struct.pack_into("<Q", data, 32, 64)
        struct.pack_into("<HH", data, 54, 56, 1)
        struct.pack_into("<I", data, 64, 1)
        struct.pack_into("<Q", data, 112, alignment)
    else:
        struct.pack_into("<I", data, 28, 52)
        struct.pack_into("<HH", data, 42, 32, 1)
        struct.pack_into("<I", data, 52, 1)
        struct.pack_into("<I", data, 80, alignment)
    return data


class NativeVerification(unittest.TestCase):
    def test_supported_abis(self):
        for abi, cls, machine in [("arm64-v8a", 2, 183), ("armeabi-v7a", 1, 40),
                                  ("x86_64", 2, 62)]:
            with self.subTest(abi=abi):
                verify_elf(elf_fixture(cls, machine), abi)

    def test_reject_wrong_machine_and_alignment(self):
        for data in [elf_fixture(2, 62), elf_fixture(2, 183, 4096)]:
            with self.assertRaises(ValueError):
                verify_elf(data, "arm64-v8a")
