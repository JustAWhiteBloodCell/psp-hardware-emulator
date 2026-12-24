"""Make leaves of the ID storage with a region table and no data of a console.

See docs/formats/nand-image.md#region-table.
"""
import struct

from ipl_image import PAGE, ImageError

FIRST_LEAF, LEAVES, BACKUP = 0x102, 5, 0x20
TABLE = 0x8C
PAIRS, TAIL = 36, 16
PAIR = struct.Struct("<II")
VALUE = 16
AREA = 1 << 31
LAST = (1, 0)
UNUSED = (0, 0)
# See docs/hardware/umd.md#region-codes
CODES = (0x02, 0x0F, 0x12, 0x1F, 0x22, 0x2F, 0x32, 0x3F, 0x42, 0x4F, 0x1000000F, 0x1000001F,
         0x1000002F, 0x1000003F, 0x1000004F, 0x2000000F)


def make_table(codes):
    """The driver calculates 5 pairs from 6 in the first word, and it ignores the first pair."""
    pairs = [UNUSED, *((code, AREA) for code in codes), LAST]
    pairs += [UNUSED] * (-len(pairs) % 5)
    header = struct.pack("<I", len(pairs) // 5 * 6).ljust(PAIRS, b"\0")
    return header + b"".join(PAIR.pack(*pair) for pair in pairs) + bytes(len(pairs) * VALUE + TAIL)


def make_leaves(codes):
    """Give the leaves and their backups. All bytes that are not in the table are 0."""
    if not codes or len(set(codes)) != len(codes) or not all(1 < c < 1 << 32 for c in codes):
        raise ImageError("each region code must be different and between 2 and 0xFFFFFFFF")
    data = bytes(TABLE) + make_table(codes)
    if len(data) > LEAVES * PAGE:
        raise ImageError("too many region codes")
    data = data.ljust(LEAVES * PAGE, b"\0")
    leaves = {FIRST_LEAF + at: data[at * PAGE:(at + 1) * PAGE] for at in range(LEAVES)}
    return leaves | {number + BACKUP: leaf for number, leaf in leaves.items()}
