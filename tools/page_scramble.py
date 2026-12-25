"""Scramble the pages of flash0. See docs/hardware/nand.md#scramble-of-the-page-data."""
import struct

from console_layer import major_version

# Invented, and equal to the fuse ID of the emulator. There is no option for a different one.
FUSE_ID = 0x0000_1234_5678_9ABC
FIRST_MAJOR_VERSION = 3
AFTER_FIRST_BLOCK = 0x556D81FE
GROUPS = 32
GROUP = struct.Struct("<4I")
PAGE = GROUPS * GROUP.size
MASK = 0xFFFFFFFF


def is_necessary(files):
    return major_version(files) >= FIRST_MAJOR_VERSION


def flash0_seed(block):
    """Give the seed for a block of the partition. The first block has its own seed."""
    seed = (FUSE_ID ^ FUSE_ID >> 32) & MASK
    return seed ^ AFTER_FIRST_BLOCK if block else seed


def turn_right(value, count):
    return (value >> count | value << 32 - count) & MASK


def reverse_bits(value):
    return int(f"{value:032b}"[::-1], 2)


def start(seed, page):
    """Give the turned seed, the first sum, and the first group in the scrambled page."""
    turned = turn_right(seed, 21)
    return turned, turn_right(page, 17) ^ turned * 7 & MASK, (page ^ turned) % GROUPS


def following(total, turned, plain):
    a, b, c, d = plain
    return reverse_bits(((total + a ^ b) - c + d + turned) & MASK)


def scramble(data, seed, page):
    """`page` is the physical number of the page in the NAND."""
    if not seed:
        return data
    turned, total, first = start(seed, page)
    groups = [b""] * GROUPS
    for number, plain in enumerate(GROUP.iter_unpack(data)):
        a, b, c, d = plain
        second = total + a
        third = (second & MASK) ^ b
        groups[(first + number) % GROUPS] = GROUP.pack(
            second & MASK, second + b & MASK, third + c & MASK, third - c + d & MASK)
        total = following(total, turned, plain)
    return b"".join(groups)


def descramble(data, seed, page):
    if not seed:
        return data
    turned, total, first = start(seed, page)
    groups = list(GROUP.iter_unpack(data))
    out = []
    for number in range(GROUPS):
        a, b, c, d = groups[(first + number) % GROUPS]
        plain_a = a - total & MASK
        plain_b = b - a & MASK
        third = a ^ plain_b
        plain_c = c - third & MASK
        plain = plain_a, plain_b, plain_c, d - third + plain_c & MASK
        out.append(GROUP.pack(*plain))
        total = following(total, turned, plain)
    return b"".join(out)
