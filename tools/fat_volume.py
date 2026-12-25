"""Write a FAT volume. The layout selects the type and the sizes."""
import struct
from dataclasses import dataclass

from fat_names import (ARCHIVE, FOLDER, FatError, folder_size, name_entries, short_entry,
                       short_names)

SECTOR = 512
MEDIA = 0xF8
FATS = 2
BOOT = struct.Struct("<3s8sHBHBHHBHHHII")
BOOT_END = struct.Struct("<BBBI11s8s")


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
        return (1 << self.bits) - 1


def boot_sector(layout):
    is_small = layout.sectors < 0x10000
    head = BOOT.pack(b"\xeb\x3c\x90", layout.maker, SECTOR, layout.cluster_sectors,
                     layout.reserved, FATS, layout.root_entries,
                     layout.sectors if is_small else 0, MEDIA, layout.fat_sectors, 32, 64,
                     layout.hidden, 0 if is_small else layout.sectors)
    head += BOOT_END.pack(0, 0, 0x29, 0, b"NO NAME    ", f"FAT{layout.bits}   ".encode())
    return head.ljust(SECTOR - 2, b"\0") + b"\x55\xaa"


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
                kind, size = ARCHIVE, len(content)
                cluster = self.write_file(content)
            entries += name_entries(name, short[name], kind, cluster, size)
        return entries

    def write_file(self, content):
        cluster = self.allocate(len(content))
        if cluster:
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
        root = self.folder_entries(tree, 0)
        if len(root) > self.layout.root_entries * 32:
            raise FatError("the root folder is full")
        self.put(self.layout.root_start, root)

    def write_fats(self):
        fat = packed(self.fat)
        for number in range(FATS):
            self.put(self.layout.reserved + number * self.layout.fat_sectors, fat)


def packed(fat):
    """Two entries of 12 bits have 3 bytes."""
    entries = fat + [0] * (len(fat) % 2)
    pairs = (low | high << 12 for low, high in zip(entries[::2], entries[1::2]))
    return b"".join(pair.to_bytes(3, "little") for pair in pairs)


def write_volume(layout, tree, out):
    """Write the volume at the position of the file. The other bytes there must be 0."""
    writer = Writer(layout, out)
    writer.write_root(tree)
    writer.write_fats()
    writer.put(0, boot_sector(layout))
