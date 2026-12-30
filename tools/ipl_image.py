#!/usr/bin/env python3
"""Make a NAND image that contains only an IPL. See docs/formats/nand-image.md."""
import argparse
import functools
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fw_inventory import default_root

PAGE = 512
SPARE = 16
# The first spare bytes are for the page ECC, so they can be different in each page.
PAGE_ECC = 4
PAGE_BITS = PAGE * 8
INDEX_BITS = 12
# Each pair of ECC bits is for one bit of the index of a data bit. This mask has the data bits
# with 1 in that index bit.
ECC_MASKS = [sum(1 << index for index in range(PAGE_BITS) if index >> (pair + 3) % INDEX_BITS & 1)
             for pair in range(INDEX_BITS)]
PAGES_PER_BLOCK = 32
NAND_BLOCKS = 2048
TABLE_BLOCK = 4
FIRST_IPL_BLOCK = 5
ID_STORAGE_BLOCK = 48
IPL_BLOCK = 4096
IPL_BLOCKS_PER_BLOCK = PAGE * PAGES_PER_BLOCK // IPL_BLOCK
MOST_IPL_BLOCKS = (ID_STORAGE_BLOCK - FIRST_IPL_BLOCK) * IPL_BLOCKS_PER_BLOCK
KIRK_MODE = 0x60
IPL_SPARE_ID = 0x6DC64A38
TABLE = struct.Struct("<256H")
# This block is not in the chip, so a read after the last entry is an error.
NO_BLOCK = 0xFFFF


class ImageError(Exception):
    pass


def spare_ecc(data):
    """See docs/hardware/nand.md#ecc."""
    ones = [bit for bit in range(64) if data[bit // 8] >> bit % 8 & 1]
    high = 0
    for bit in ones:
        high ^= bit
    low = high ^ 0x3F if len(ones) % 2 else high
    return high << 6 | low


# Most pages of an image are equal, because they are empty.
@functools.lru_cache(maxsize=16)
def page_ecc(data):
    """Give the spare bytes 0 to 3. See docs/hardware/nand.md#ecc."""
    bits = int.from_bytes(data, "little")
    total = bits.bit_count() & 1
    ecc = 0
    for pair, mask in enumerate(ECC_MASKS):
        one = (bits & mask).bit_count() & 1
        ecc |= (one << 1 | one ^ total) << pair * 2
    return struct.pack("<I", ecc)


def raw_page(data, spare):
    """Give the page as it is in the chip, with its page ECC."""
    data = bytes(data)
    return data + page_ecc(data) + spare[PAGE_ECC:]


def spare_data(area):
    """Give the 16 spare bytes that have these 8 bytes from byte 4, without a page ECC."""
    return b"\xff" * 4 + area + struct.pack("<HH", 0xF000 | spare_ecc(area), 0xFFFF)


def ipl_spare():
    return spare_data(b"\xff" * 4 + struct.pack("<I", IPL_SPARE_ID))


def check_ipl(ipl):
    if not ipl or len(ipl) % IPL_BLOCK:
        raise ImageError(f"the IPL must have complete blocks of {IPL_BLOCK} bytes")
    if len(ipl) // IPL_BLOCK > MOST_IPL_BLOCKS:
        raise ImageError(f"the IPL has more than {MOST_IPL_BLOCKS} blocks")
    for start in range(0, len(ipl), IPL_BLOCK):
        mode, = struct.unpack_from("<I", ipl, start + KIRK_MODE)
        if mode != 1:
            raise ImageError(f"block {start // IPL_BLOCK} is not an input of KIRK command 1")


def write_pages(image, block, data):
    """Write from the first page of a NAND block."""
    spare = ipl_spare()
    for number, start in enumerate(range(0, len(data), PAGE), block * PAGES_PER_BLOCK):
        at = number * (PAGE + SPARE)
        image[at:at + PAGE + SPARE] = raw_page(data[start:start + PAGE], spare)


def make_image(ipl):
    check_ipl(ipl)
    count = -(-len(ipl) // (IPL_BLOCK * IPL_BLOCKS_PER_BLOCK))
    entries = [FIRST_IPL_BLOCK + number for number in range(count)]
    entries += [NO_BLOCK] * (256 - count)
    image = bytearray(b"\xff" * (NAND_BLOCKS * PAGES_PER_BLOCK * (PAGE + SPARE)))
    write_pages(image, TABLE_BLOCK, TABLE.pack(*entries))
    write_pages(image, FIRST_IPL_BLOCK, ipl)
    return bytes(image)


def check_output(out):
    """Git ignores these folders, so nobody commits an image."""
    root = default_root().resolve()
    folder = out.resolve().parent
    if folder != root / "nand" and folder.parent != root / "consoles":
        raise ImageError(f"the output must be in {root}/nand or in {root}/consoles/NAME")


def write_image(image, out):
    """Write a new file in firmware/nand or in the folder of a console."""
    check_output(out)
    out.parent.mkdir(parents=True, exist_ok=True)
    with out.open("xb") as file:
        file.write(image)


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ipl", type=Path, help="encrypted IPL blocks of 4096 bytes")
    parser.add_argument("out", type=Path,
                        help="a new file in firmware/nand or in firmware/consoles/NAME")
    args = parser.parse_args(argv)
    try:
        write_image(make_image(args.ipl.read_bytes()), args.out)
    except (ImageError, OSError) as error:
        print(f"ipl_image: {error}", file=sys.stderr)
        return 1
    print(f"wrote {args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
