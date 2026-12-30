"""Make and read an ID storage. See docs/formats/nand-image.md#id-storage-input.

The data identifies a console. Do not put it in a message or an error text.
"""
import struct

from ipl_image import (ID_STORAGE_BLOCK, PAGE, PAGE_ECC, PAGES_PER_BLOCK, SPARE, ImageError,
                       raw_page, spare_data)

LEAVES = 0x140
FIRST_PAGE = ID_STORAGE_BLOCK * PAGES_PER_BLOCK
MOST_LEAVES = 480
INDEX = struct.Struct("<512H")
INDEX_PAGE = 0xFFF5
NO_LEAF = 0xFFFF
LAST_LEAF = 0xFFEF
INDEX_AREA = b"\xff\xff\x73\x01\x01\x01\xff\xff"
LEAF_AREA = b"\xff" * 8


def read_dump(data):
    """Give the leaves. The dumper repeats the last sector when a leaf is absent."""
    if len(data) != LEAVES * PAGE:
        raise ImageError(f"the ID storage file must have {LEAVES * PAGE} bytes")
    sectors = [data[at:at + PAGE] for at in range(0, len(data), PAGE)]
    before = [bytes(PAGE), *sectors]
    leaves = {number: sector for number, sector in enumerate(sectors) if sector != before[number]}
    if not leaves:
        raise ImageError("the ID storage file has no leaves")
    return leaves


def page_start(number):
    return (FIRST_PAGE + number) * (PAGE + SPARE)


def add_storage(image, leaves):
    """Write the index block, and then one page for each leaf."""
    if len(leaves) > MOST_LEAVES:
        raise ImageError(f"the ID storage has more than {MOST_LEAVES} leaves")
    numbers = [INDEX_PAGE] * PAGES_PER_BLOCK + list(leaves)
    index = INDEX.pack(*numbers, *[NO_LEAF] * (512 - len(numbers)))
    pages = {0: (index[:PAGE], INDEX_AREA), 1: (index[PAGE:], INDEX_AREA)}
    for number, content in enumerate(leaves.values(), PAGES_PER_BLOCK):
        pages[number] = content, LEAF_AREA
    for number, (content, area) in pages.items():
        at = page_start(number)
        image[at:at + PAGE + SPARE] = raw_page(content, spare_data(area))


def read_page(image, number):
    at = page_start(number)
    return image[at:at + PAGE], image[at + PAGE:at + PAGE + SPARE]


def read_storage(image):
    """Give the leaves. An empty storage has none."""
    (first, spare), (second, _) = read_page(image, 0), read_page(image, 1)
    if spare == b"\xff" * SPARE:
        return {}
    if spare[PAGE_ECC:] != spare_data(INDEX_AREA)[PAGE_ECC:]:
        raise ImageError("the first page of the ID storage is not an index")
    numbers = INDEX.unpack(first + second)
    return {number: bytes(read_page(image, at)[0])
            for at, number in enumerate(numbers) if number <= LAST_LEAF}
