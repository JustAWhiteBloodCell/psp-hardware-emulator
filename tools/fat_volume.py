"""Write a FAT volume. The layout selects the type and the sizes."""
import array
import shutil
import struct
import sys
from dataclasses import dataclass
from pathlib import Path

from fat_names import (ARCHIVE, FOLDER, FatError, folder_size, name_entries, short_entry,
                       short_names)

SECTOR = 512
MEDIA = 0xF8
FATS = 2
BOOT = struct.Struct("<3s8sHBHBHHBHHHII")
FAT32 = struct.Struct("<IHHIHH12x")
BOOT_END = struct.Struct("<BBBI11s8s")


ROOT_CLUSTER = 2
INFORMATION, BOOT_COPY = 1, 6


@dataclass(frozen=True)
class Layout:
    bits: int
    sectors: int
    cluster_sectors: int
    reserved: int
    fat_sectors: int
    root_entries: int
    hidden: int
    maker: bytes

    @property
    def root_start(self):
        return self.reserved + FATS * self.fat_sectors

    @property
    def data_start(self):
        return self.root_start + self.root_entries * 32 // SECTOR

    @property
    def clusters(self):
        return (self.sectors - self.data_start) // self.cluster_sectors

    @property
    def cluster(self):
        """The size of a cluster in bytes."""
        return self.cluster_sectors * SECTOR

    @property
    def last_cluster(self):
        return (1 << min(self.bits, 28)) - 1


def boot_sector(layout):
    is_small, is_fat32 = layout.sectors < 0x10000, layout.bits == 32
    head = BOOT.pack(b"\xeb\x3c\x90", layout.maker, SECTOR, layout.cluster_sectors,
                     layout.reserved, FATS, layout.root_entries,
                     layout.sectors if is_small else 0, MEDIA,
                     0 if is_fat32 else layout.fat_sectors, 32, 64,
                     layout.hidden, 0 if is_small else layout.sectors)
    if is_fat32:
        head += FAT32.pack(layout.fat_sectors, 0, 0, ROOT_CLUSTER, INFORMATION, BOOT_COPY)
    head += BOOT_END.pack(0, 0, 0x29, 0, b"NO NAME    ", f"FAT{layout.bits}   ".encode())
    return head.ljust(SECTOR - 2, b"\0") + b"\x55\xaa"


def information_sector(layout, following):
    """FAT32 keeps the number of free clusters and the next free one."""
    free = layout.clusters + 2 - following
    return (b"RRaA" + bytes(480) + b"rrAa" + struct.pack("<II", free, following)
            + bytes(14) + b"\x55\xaa")


def size_of(content):
    """A file is in the memory, or it is a path."""
    return content.stat().st_size if isinstance(content, Path) else len(content)


def clusters_of(layout, tree, is_root=True):
    """Give the number of clusters that the files and folders need."""
    names = sorted(tree)
    size = folder_size(names, short_names(names)) + (0 if is_root else 64)
    sizes = [] if is_root and layout.root_entries else [max(size, 1)]
    sizes += [size_of(content) for content in tree.values() if not isinstance(content, dict)]
    below = sum(clusters_of(layout, content, False) for content in tree.values()
                if isinstance(content, dict))
    return below + sum(-(-size // layout.cluster) for size in sizes)


class Writer:
    """Writes the files in sequence. Each file has clusters in sequence."""

    def __init__(self, layout, out):
        self.layout = layout
        self.out = out
        self.start = out.tell()
        self.fat = [layout.last_cluster - 0xFF | MEDIA, layout.last_cluster]

    def put(self, sector, content):
        self.out.seek(self.start + sector * SECTOR)
        self.out.write(content)

    def allocate(self, size):
        """Give the first cluster, or 0 if there is no data."""
        if not size:
            return 0
        first = len(self.fat)
        end = first + -(-size // self.layout.cluster)
        if end - 2 > self.layout.clusters:
            raise FatError("the volume is full")
        self.fat += [*range(first + 1, end), self.layout.last_cluster]
        return first

    def put_cluster(self, first, content):
        self.put(self.layout.data_start + (first - 2) * self.layout.cluster_sectors, content)

    def folder_entries(self, folder, own):
        """Write all that is in a folder. Give the entries of the folder."""
        names = sorted(folder)
        short = short_names(names)
        entries = b""
        for name in names:
            content = folder[name]
            if isinstance(content, dict):
                kind, size, cluster = FOLDER, 0, self.write_folder(content, own)
            else:
                kind, size = ARCHIVE, size_of(content)
                cluster = self.write_file(content, size)
            entries += name_entries(name, short[name], kind, cluster, size)
        return entries

    def write_file(self, content, size):
        cluster = self.allocate(size)
        if cluster and isinstance(content, Path):
            self.put_cluster(cluster, b"")
            start = self.out.tell()
            with content.open("rb") as file:
                shutil.copyfileobj(file, self.out)
            if self.out.tell() != start + size:
                raise FatError(f"{content} changed during the copy")
        elif cluster:
            self.put_cluster(cluster, content)
        return cluster

    def write_folder(self, folder, parent):
        names = sorted(folder)
        own = self.allocate(64 + folder_size(names, short_names(names)))
        dots = (short_entry(b".".ljust(11), FOLDER, own, 0)
                + short_entry(b"..".ljust(11), FOLDER, parent, 0))
        self.put_cluster(own, dots + self.folder_entries(folder, own))
        return own

    def write_root(self, tree):
        if not self.layout.root_entries:
            names = sorted(tree)
            own = self.allocate(max(folder_size(names, short_names(names)), 1))
            self.put_cluster(own, self.folder_entries(tree, 0))
            return
        root = self.folder_entries(tree, 0)
        if len(root) > self.layout.root_entries * 32:
            raise FatError("the root folder is full")
        self.put(self.layout.root_start, root)

    def write_fats(self):
        fat = packed(self.fat, self.layout.bits)
        for number in range(FATS):
            self.put(self.layout.reserved + number * self.layout.fat_sectors, fat)


    def write_boot_sectors(self):
        self.put(0, boot_sector(self.layout))
        if self.layout.bits == 32:
            information = information_sector(self.layout, len(self.fat))
            self.put(INFORMATION, information)
            self.put(BOOT_COPY, boot_sector(self.layout) + information)


def packed(fat, bits):
    if bits != 12:
        entries = array.array({16: "H", 32: "I"}[bits], fat)
        if sys.byteorder == "big":
            entries.byteswap()
        return entries.tobytes()
    # Two entries of 12 bits have 3 bytes.
    entries = fat + [0] * (len(fat) % 2)
    pairs = (low | high << 12 for low, high in zip(entries[::2], entries[1::2]))
    return b"".join(pair.to_bytes(3, "little") for pair in pairs)


def write_volume(layout, tree, out):
    """Write the volume at the position of the file. The other bytes there must be 0."""
    writer = Writer(layout, out)
    writer.write_root(tree)
    writer.write_fats()
    writer.write_boot_sectors()
