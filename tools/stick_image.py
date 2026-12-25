#!/usr/bin/env python3
"""Make a Memory Stick image from a folder. See docs/formats/stick-image.md."""
import argparse
import os
import re
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fat_names import FatError
from fat_volume import SECTOR, Layout, clusters_of, write_volume

SIZES = [1 << shift for shift in range(7, 16)]
SECTORS_PER_MEGABYTE = (1 << 20) // SECTOR
FIRST_SECTOR = 2048
RESERVED = 32
LARGEST_FAT16 = 2048
LARGEST_FILE = (1 << 32) - 1
FAT16_TYPE, FAT32_TYPE = 0x06, 0x0C
PARTITION = struct.Struct("<B3sB3sII")
# The firmware uses the sector numbers, and not the cylinders, heads and sectors.
NO_GEOMETRY = b"\xfe\xff\xff"
REFUSED_NAME = re.compile(r'[\x00-\x1f"*/:<>?\\|]|[. ]$')


class StickError(Exception):
    pass


def layout_for(megabytes):
    if megabytes not in SIZES:
        sizes = ", ".join(map(str, SIZES))
        raise StickError(f"the size must be one of these numbers of megabytes: {sizes}")
    sectors = megabytes * SECTORS_PER_MEGABYTE - FIRST_SECTOR
    bits = 16 if megabytes <= LARGEST_FAT16 else 32
    # With larger clusters, the smallest image is FAT12.
    cluster_sectors = 32 if megabytes == SIZES[0] else 64
    most_clusters = sectors // cluster_sectors + 2
    fat_sectors = -(-most_clusters * bits // 8 // SECTOR)
    return Layout(bits=bits, sectors=sectors, cluster_sectors=cluster_sectors, reserved=RESERVED,
                  fat_sectors=fat_sectors, root_entries=512 if bits == 16 else 0,
                  hidden=FIRST_SECTOR, maker=b"STICKIMG")


def read_folder(folder):
    """Give the paths of the files in dictionaries, one for each folder."""
    tree = {}
    with os.scandir(folder) as found:
        entries = list(found)
    for entry in entries:
        if len(entry.name.encode("utf-16-le")) > 510 or REFUSED_NAME.search(entry.name):
            raise FatError(f"{entry.path}: a FAT file system cannot have this name")
        if entry.is_dir(follow_symlinks=False):
            tree[entry.name] = read_folder(entry.path)
        elif not entry.is_file(follow_symlinks=False):
            raise StickError(f"{entry.path}: this is a link or a special file")
        elif entry.stat().st_size > LARGEST_FILE:
            raise StickError(f"{entry.path}: the file is too large for FAT")
        else:
            tree[entry.name] = Path(entry.path)
    return tree


def smallest_layout(tree):
    for megabytes in SIZES:
        layout = layout_for(megabytes)
        if clusters_of(layout, tree) <= layout.clusters:
            return layout
    raise StickError(f"the files do not fit in {SIZES[-1]} megabytes")


def boot_record(layout):
    kind = FAT16_TYPE if layout.bits == 16 else FAT32_TYPE
    entry = PARTITION.pack(0x80, NO_GEOMETRY, kind, NO_GEOMETRY, layout.hidden, layout.sectors)
    return bytes(446) + entry.ljust(64, b"\0") + b"\x55\xaa"


def make_image(folder, out, megabytes=None):
    """Without a size, the image has the smallest one that is sufficient."""
    if not folder.is_dir():
        raise StickError(f"{folder}: this is not a folder")
    tree = read_folder(folder)
    layout = smallest_layout(tree) if megabytes is None else layout_for(megabytes)
    with out.open("xb") as file:
        try:
            file.truncate((layout.hidden + layout.sectors) * SECTOR)
            file.write(boot_record(layout))
            file.seek(layout.hidden * SECTOR)
            write_volume(layout, tree, file)
        except BaseException:
            out.unlink()
            raise


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path, help="its contents become the root of the stick")
    parser.add_argument("out", type=Path, help="a new file, for example firmware/sticks/NAME.img")
    parser.add_argument("--megabytes", type=int, help="a power of two from 128 to 32768")
    args = parser.parse_args(argv)
    try:
        make_image(args.folder, args.out, args.megabytes)
    except (StickError, FatError, OSError) as error:
        print(f"stick_image: {error}", file=sys.stderr)
        return 1
    print(f"wrote {args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
