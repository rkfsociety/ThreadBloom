"""Check the native libraries and ZIP alignment in the shipped universal APK."""
import struct
import sys
import zipfile

# ELF class and e_machine for each supported Android ABI.
ABIS = {"arm64-v8a": (2, 183), "armeabi-v7a": (1, 40), "x86_64": (2, 62)}
PAGE = 16384


def verify_elf(data, abi):
    elf_class, machine = ABIS[abi]
    if data[:6] != bytes.fromhex("7f454c46") + bytes((elf_class, 1)):
        raise ValueError(f"{abi}: invalid ELF class or byte order")
    if struct.unpack_from("<H", data, 18)[0] != machine:
        raise ValueError(f"{abi}: incorrect ELF machine")
    if elf_class == 2:
        phoff = struct.unpack_from("<Q", data, 32)[0]
        size, count = struct.unpack_from("<HH", data, 54)
    else:
        phoff = struct.unpack_from("<I", data, 28)[0]
        size, count = struct.unpack_from("<HH", data, 42)
    loads = 0
    for i in range(count):
        pos = phoff + i * size
        kind = struct.unpack_from("<I", data, pos)[0]
        if kind == 1:  # PT_LOAD
            loads += 1
            align = struct.unpack_from("<Q" if elf_class == 2 else "<I",
                                       data, pos + (48 if elf_class == 2 else 28))[0]
            if align < PAGE:
                raise ValueError(f"{abi}: PT_LOAD alignment {align} < {PAGE}")
    if not loads:
        raise ValueError(f"{abi}: no load segments")


def verify_apk(path):
    with zipfile.ZipFile(path) as apk, open(path, "rb") as raw:
        for abi in ABIS:
            name = f"lib/{abi}/libthread_game.so"
            entry = apk.getinfo(name)
            if entry.compress_type != zipfile.ZIP_STORED:
                raise ValueError(f"{name}: library must be uncompressed")
            raw.seek(entry.header_offset + 26)
            name_len, extra_len = struct.unpack("<HH", raw.read(4))
            offset = entry.header_offset + 30 + name_len + extra_len
            if offset % PAGE:
                raise ValueError(f"{name}: ZIP offset {offset} is not 16 KiB aligned")
            verify_elf(apk.read(entry), abi)
            print(f"{abi}: ELF and ZIP alignment verified")


if __name__ == "__main__":
    verify_apk(sys.argv[1])
