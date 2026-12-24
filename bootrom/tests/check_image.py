"""Examine the boot ROM image. See docs/hardware/boot-rom.md#fixed-locations-in-the-rom"""
import struct
import sys

ROM_SIZE = 4096
VERSION = 0x20040420
MIPS_BRANCH_ALWAYS = 0x1000


def branch_target(word, offset):
    """Return the target of an unconditional branch, or None."""
    if word >> 16 != MIPS_BRANCH_ALWAYS:
        return None
    distance = struct.unpack("<h", struct.pack("<H", word & 0xFFFF))[0]
    return offset + 4 + distance * 4


def main(path):
    with open(path, "rb") as file:
        image = file.read()
    failures = 0

    def check(what, correct):
        nonlocal failures
        print(("ok   " if correct else "FAIL ") + what)
        failures += not correct

    check(f"image: {ROM_SIZE} bytes (got {len(image)})", len(image) == ROM_SIZE)
    if failures:
        return 1
    words = struct.unpack("<1024I", image)
    check("image: code at offset 0x000", words[0] != 0)
    check("image: offset 0x200 branches to offset 0x000", branch_target(words[0x80], 0x200) == 0)
    check("image: version word at offset 0xFFC", words[0x3FF] == VERSION)
    check("image: bit 31 of the version word is 0", words[0x3FF] >> 31 == 0)
    return int(failures != 0)


sys.exit(main(sys.argv[1]))
