#!/usr/bin/env python3
"""Make a full NAND image. See docs/formats/nand-image.md#full-image."""
import argparse
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import certificate_leaf
import console_layer
import id_storage
import ipl_image
import page_scramble
import region_leaves
from decrypt_psp import ModuleError, open_firmware
from fat_image import FatError, make_volume
from fat_read import read_volume
from ipl_image import (NAND_BLOCKS, PAGE, PAGE_ECC, PAGES_PER_BLOCK, SPARE, ImageError,
                       raw_page, spare_data, spare_ecc)

FLASH_BLOCK = 64
SEGMENTS = 4
PHYSICAL_BLOCKS = 496
LOGICAL_BLOCKS = 480
BLOCK = PAGE * PAGES_PER_BLOCK
RAW_PAGE = PAGE + SPARE
RAW_BLOCK = RAW_PAGE * PAGES_PER_BLOCK
AREA_BLOCKS = SEGMENTS * LOGICAL_BLOCKS
GOOD_BLOCK = 0xFF
EMPTY = b"\xff"
# Each partition follows its extended boot record: record block, number of blocks.
FLASH0 = (0x002, 0x5FF)
FLASH1 = (0x602, 0x0FF)
FLASH2 = (0x702, 0x03F)
FLASH3 = (0x742, 0x03D)
OLD_PARTITIONS = (FLASH0, FLASH1)
PARTITIONS = (FLASH0, FLASH1, FLASH2, FLASH3)
FAT12, EXTENDED = 0x01, 0x05
EXTENDED_TYPES = (0x05, 0x0F)
RECORD = struct.Struct("<4xB3xII")
RECORDS = 0x1BE
MARK = b"\x55\xaa"


def flash_spare(logical):
    return spare_data(b"\0" + bytes([GOOD_BLOCK]) + struct.pack(">H", logical) + bytes(4))


def table(*records):
    """Give a boot record. Each entry has a type, a first sector and a number of sectors."""
    sector = bytearray(PAGE)
    for number, (kind, first, blocks) in enumerate(records):
        RECORD.pack_into(sector, RECORDS + number * RECORD.size, kind,
                         first * PAGES_PER_BLOCK, blocks * PAGES_PER_BLOCK)
    sector[-2:] = MARK
    return bytes(sector)


def physical_block(logical):
    segment, number = divmod(logical, LOGICAL_BLOCKS)
    return FLASH_BLOCK + segment * PHYSICAL_BLOCKS + number


def change_pages(area, change, rule):
    """Scramble the pages of the partitions that need it, or give the plain pages back."""
    for partition, (record, blocks) in enumerate(PARTITIONS):
        if partition in page_scramble.SCRAMBLED_PARTITIONS:
            change_partition(area, change, rule, partition, record + 1, blocks)


def change_partition(area, change, rule, partition, first, blocks):
    for number in range(blocks):
        seed = page_scramble.page_seed(rule, partition, number)
        page = physical_block(first + number) * PAGES_PER_BLOCK
        start = (first + number) * BLOCK
        for at in range(start, start + BLOCK, PAGE):
            area[at:at + PAGE] = change(bytes(area[at:at + PAGE]), seed, page)
            page += 1


def make_area(files, folders=()):
    """Give the logical blocks. Only flash0 has files, and only flash1 has empty folders."""
    area = bytearray(EMPTY * (AREA_BLOCKS * BLOCK))

    def put(block, content):
        area[block * BLOCK:block * BLOCK + len(content)] = content

    chain = FLASH0[0]
    put(0, table((EXTENDED, chain, AREA_BLOCKS - chain)))
    layout = PARTITIONS if page_scramble.rule_for(files) else OLD_PARTITIONS
    contents = (files, dict.fromkeys(folders, {}), {}, {})
    for number, (record, size) in enumerate(layout):
        following = [(EXTENDED, first - chain, 1 + blocks)
                     for first, blocks in layout[number + 1:number + 2]]
        put(record, table((FAT12, 1, size), *following))
        start = record + 1
        put(start, make_volume(contents[number], size * PAGES_PER_BLOCK, start * PAGES_PER_BLOCK))
    return area


def make_image(ipl, files, leaves=None, folders=()):
    image = bytearray(ipl_image.make_image(ipl))
    if leaves:
        id_storage.add_storage(image, leaves)
    area = make_area(files, folders)
    if rule := page_scramble.rule_for(files):
        change_pages(area, page_scramble.scramble, rule)
    for logical in range(AREA_BLOCKS):
        block = physical_block(logical)
        spare = flash_spare(logical)
        pages = range(logical * BLOCK, (logical + 1) * BLOCK, PAGE)
        image[block * RAW_BLOCK:(block + 1) * RAW_BLOCK] = b"".join(
            raw_page(area[at:at + PAGE], spare) for at in pages)
    return bytes(image)


def block_data(image, block):
    pages = range(block * RAW_BLOCK, (block + 1) * RAW_BLOCK, RAW_PAGE)
    return b"".join(image[at:at + PAGE] for at in pages)


def logical_number(image, block):
    """Give the number in the spare data, or None for an empty block."""
    start = block * RAW_BLOCK + PAGE
    pages = [bytes(image[start + page * RAW_PAGE:start + page * RAW_PAGE + SPARE])
             for page in range(PAGES_PER_BLOCK)]
    if set(pages) == {EMPTY * SPARE}:
        return None
    spares = {spare[PAGE_ECC:] for spare in pages}
    for spare in spares:
        if struct.unpack_from("<H", spare, 8)[0] != 0xF000 | spare_ecc(spare[:8]):
            raise ImageError(f"block {block} has an incorrect spare ECC")
    if len(spares) != 1:
        raise ImageError(f"block {block} has pages with different spare data")
    return struct.unpack_from(">H", spares.pop(), 2)[0]


def read_area(image):
    blocks = {}
    for block in range(FLASH_BLOCK, NAND_BLOCKS):
        logical = logical_number(image, block)
        if logical is None:
            continue
        segment = (block - FLASH_BLOCK) // PHYSICAL_BLOCKS
        if logical in blocks or logical // LOGICAL_BLOCKS != segment:
            raise ImageError(f"block {block} has an incorrect logical number {logical}")
        blocks[logical] = block_data(image, block)
    for logical in range(AREA_BLOCKS):
        if logical not in blocks:
            raise ImageError(f"logical block {logical} is absent")
    return b"".join(blocks[logical] for logical in range(AREA_BLOCKS))


def records(area, sector):
    data = area[sector * PAGE:(sector + 1) * PAGE]
    if data[-2:] != MARK:
        raise ImageError(f"sector {sector} is not a boot record")
    return [RECORD.unpack_from(data, RECORDS + number * RECORD.size) for number in range(4)]


def partitions(area):
    """Follow the chain of extended records. Give the first sector and size of each partition."""
    kind, chain, _ = records(area, 0)[0]
    record, found = chain, []
    while kind in EXTENDED_TYPES:
        (_, first, size), (kind, following, _), *_ = records(area, record)
        found.append((record + first, size))
        record = chain + following
    return found


def read_image(image, ipl_size, rule=None):
    """Give the IPL and the files of flash0. A scrambled image needs the rule for its seeds."""
    entries = ipl_image.TABLE.unpack_from(image, ipl_image.TABLE_BLOCK * RAW_BLOCK)
    count = -(-ipl_size // BLOCK)
    ipl = b"".join(block_data(image, block) for block in entries[:count])[:ipl_size]
    area = bytearray(read_area(image))
    if rule:
        change_pages(area, page_scramble.descramble, rule)
    first, size = partitions(area)[0]
    return ipl, read_volume(area[first * PAGE:(first + size) * PAGE])


def compare(image, ipl, files, leaves):
    found_ipl, found = read_image(image, len(ipl), page_scramble.rule_for(files))
    if found_ipl != ipl:
        raise ImageError("the IPL in the image is different")
    if id_storage.read_storage(image) != leaves:
        raise ImageError("the ID storage in the image is different")
    for name in sorted(files.keys() | found.keys()):
        if files.get(name) != found.get(name):
            raise ImageError(f"{name} is different in the image")


def read_folder(folder):
    files = {path.relative_to(folder).as_posix(): path.read_bytes()
             for path in folder.rglob("*") if path.is_file()}
    if not files:
        raise ImageError(f"{folder} contains no files")
    return files


def empty_folders(folder):
    """Give the folders for flash1. A file there is an error, because the tool does not write it."""
    found = []
    for path in sorted(folder.rglob("*")):
        if not path.is_dir():
            raise ImageError(f"flash1 can have only folders, but {path.name} is a file")
        if not any(path.iterdir()):
            found.append(path.relative_to(folder).as_posix())
    return found


def read_leaves(args):
    if args.id_storage:
        return id_storage.read_dump(args.id_storage.read_bytes())
    if args.invented_regions is not None:
        leaves = region_leaves.make_leaves(args.invented_regions or region_leaves.CODES)
        return leaves | (certificate_leaf.make_leaves() if args.invented_certificate else {})
    return {}


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ipl", type=Path, help="encrypted IPL blocks of 4096 bytes")
    parser.add_argument("flash0", type=Path, help="a folder with the files of flash0")
    parser.add_argument("out", type=Path,
                        help="a new file in firmware/nand or in firmware/consoles/NAME")
    parser.add_argument("--flash1", type=Path, metavar="FOLDER",
                        help="a folder with the empty folders of flash1")
    leaf_options = parser.add_mutually_exclusive_group()
    leaf_options.add_argument("--id-storage", type=Path, metavar="FILE",
                              help="leaves 0 to 0x13F from a console, 512 bytes each")
    leaf_options.add_argument("--invented-regions", type=lambda text: int(text, 0), nargs="*",
                              metavar="CODE", help="a region table with these codes, or with all")
    parser.add_argument("--invented-certificate", action="store_true",
                        help="the code of a PSP-1000, only together with --invented-regions")
    args = parser.parse_args(argv)
    if args.invented_certificate and args.invented_regions is None:
        parser.error("--invented-certificate needs --invented-regions")
    try:
        ipl = args.ipl.read_bytes()
        updater_files = read_folder(args.flash0)
        files = console_layer.add_to_files(updater_files, open_firmware)
        leaves = read_leaves(args)
        folders = empty_folders(args.flash1) if args.flash1 else ()
        ipl_image.write_image(make_image(ipl, files, leaves, folders), args.out)
        compare(args.out.read_bytes(), ipl, files, leaves)
    except (ImageError, FatError, ModuleError, OSError) as error:
        print(f"nand_image: {error}", file=sys.stderr)
        return 1
    print(f"wrote {args.out} and compared {len(files)} files")
    if files != updater_files:
        print("the modules have the layer of the emulated console")
    if args.invented_regions is not None:
        print("the ID storage has only an invented region table")
        if args.invented_certificate:
            print("and an invented certificate. Use the option --accept-certificates of psp")
    elif leaves:
        print(f"the ID storage has {len(leaves)} {'leaf' if len(leaves) == 1 else 'leaves'}. "
              "This image identifies a console, so do not share it")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
