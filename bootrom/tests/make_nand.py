"""Make an invented NAND image with a block table and an IPL of two blocks."""
import struct
import sys

PAGE = 512
TABLE_PAGE = 128
IPL_NAND_BLOCK = 8
IPL_PAGE = IPL_NAND_BLOCK * 32
LOAD = 0x04000000
BRANCH_TO_SELF = 0x1000FFFF


def ipl_block(load, data, entry, previous):
    header = struct.pack("<4I", load, len(data), entry, previous)
    return (header + data).ljust(4096, b"\0")


first = struct.pack("<4I", BRANCH_TO_SELF, 0, 0xFFFFFFFF, 0x11111111)
checksum = sum(struct.unpack("<4I", first)) & 0xFFFFFFFF
blocks = ipl_block(LOAD, first, 0, 0)
blocks += ipl_block(LOAD + 0x100, struct.pack("<I", 0x22222222), LOAD, checksum)
blocks += bytes(4096)

image = bytearray(IPL_PAGE * PAGE)
image[TABLE_PAGE * PAGE : (TABLE_PAGE + 1) * PAGE] = struct.pack("<256H", *[IPL_NAND_BLOCK] * 256)
with open(sys.argv[1], "wb") as file:
    file.write(image + blocks)
