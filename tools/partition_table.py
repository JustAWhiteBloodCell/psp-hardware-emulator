"""Read the partition table of a Memory Stick. See docs/magic-memory-stick.md#sectors."""
import struct
from typing import NamedTuple

SECTOR = 512
TABLE, ENTRIES = 0x1BE, 4
ENTRY = struct.Struct("<B3xB3xII")
SIGNATURE = b"\x55\xaa"
GPT_TYPE, GPT_MARK = 0xEE, b"EFI PART"
FAT_TYPES = {0x01, 0x04, 0x06, 0x0B, 0x0C, 0x0E}
# A disk without a table can have the boot sector of a file system here.
FAT_MARKS = {0x36: b"FAT", 0x52: b"FAT32"}
HEAD = 2 * SECTOR


class TableError(Exception):
    pass


class Partition(NamedTuple):
    kind: int
    first: int
    count: int

    @property
    def end(self):
        return self.first + self.count


def read_table(head, total):
    """`head` has the first two sectors, and `total` is the number of sectors of the disk."""
    if len(head) != HEAD or head[SECTOR - 2:SECTOR] != SIGNATURE:
        raise TableError("there is no partition table in sector 0")
    entries = [ENTRY.unpack_from(head, TABLE + at * 16) for at in range(ENTRIES)]
    if head[SECTOR:].startswith(GPT_MARK) or any(entry[1] == GPT_TYPE for entry in entries):
        raise TableError("this disk has a GPT, and a Memory Stick has an MBR")
    if any(head[at:].startswith(mark) for at, mark in FAT_MARKS.items()):
        raise TableError("the file system starts at sector 0, so there is no partition table")
    partitions = sorted((Partition(*entry[1:]) for entry in entries if any(entry)),
                        key=lambda partition: partition.first)
    if any(entry[0] not in (0, 0x80) for entry in entries) or not are_correct(partitions, total):
        raise TableError("the partition table is not correct")
    if any(partition.kind not in FAT_TYPES for partition in partitions):
        raise TableError("a partition is not a FAT one, so this is probably not a Memory Stick")
    return partitions


def are_correct(partitions, total):
    ends = [1] + [partition.end for partition in partitions]
    return bool(partitions) and ends[-1] <= total and all(
        partition.count and partition.first >= end for partition, end in zip(partitions, ends))
