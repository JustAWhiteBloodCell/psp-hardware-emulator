#!/usr/bin/env python3
"""Put a loader into the sectors before the first partition. See docs/magic-memory-stick.md."""
import argparse
import os
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from disk_target import TargetError, examine_disk, find_target, open_target
from partition_table import HEAD, SECTOR, TableError, read_table

# See docs/hardware/boot-rom.md#9-memory-stick
FIRST_SECTOR = 16
BLOCK = 0x1000
# See docs/hardware/kirk.md#data-layout-of-command-1
KIRK_HEADER, KIRK_MODE, KIRK_SIZES = 0x90, 0x60, 0x70
ENCRYPTED_KEYS = 32
# A larger space is not usual, and the script keeps all of it in memory.
MOST_SECTORS = 1 << 16


class StickError(Exception):
    pass


def is_block(data):
    """Examine the open part of the header. Nobody can examine the signature without the key."""
    if len(data) < BLOCK:
        return False
    mode, = struct.unpack_from("<I", data, KIRK_MODE)
    size, offset = struct.unpack_from("<2I", data, KIRK_SIZES)
    return mode == 1 and size > 0 and KIRK_HEADER + offset + size <= BLOCK and any(data[:ENCRYPTED_KEYS])


def count_blocks(data):
    """Give the number of blocks in sequence from the start."""
    count = 0
    while is_block(data[count * BLOCK:(count + 1) * BLOCK]):
        count += 1
    return count


def read_loader(path):
    """Give the full sectors of the loader."""
    if path.stat().st_size > MOST_SECTORS * SECTOR:
        raise StickError(f"{path} is too large for a loader")
    data = path.read_bytes()
    if not is_block(data):
        raise StickError(f"{path} does not start with an encrypted IPL block, so it is not a loader")
    return data + bytes(-len(data) % SECTOR)


class Start:
    """The sectors before the first partition. All writes of the script are in this class."""

    def __init__(self, descriptor, total):
        self.descriptor = descriptor
        self.partitions = read_table(os.pread(descriptor, HEAD, 0), total)
        self.end = self.partitions[0].first
        if self.end > MOST_SECTORS:
            raise StickError(f"the first partition starts at sector {self.end}, which is not usual")

    @property
    def room(self):
        """The number of sectors for a loader."""
        return max(self.end - FIRST_SECTOR, 0)

    def read(self, first=0):
        """Give the sectors from `first` to the partition."""
        size = (self.end - first) * SECTOR
        data = b""
        while len(data) < size:
            part = os.pread(self.descriptor, size - len(data), first * SECTOR + len(data))
            if not part:
                raise StickError("the stick ended too early")
            data += part
        return data

    def write(self, first, data):
        """Never write the partition table or a partition. Then read all sectors again."""
        if first < 1 or len(data) % SECTOR or first + len(data) // SECTOR > self.end:
            raise StickError("refused a write outside the space before the partition")
        expected = bytearray(self.read())
        expected[first * SECTOR:first * SECTOR + len(data)] = data
        done = 0
        while done < len(data):
            done += os.pwrite(self.descriptor, data[done:], first * SECTOR + done)
        os.fsync(self.descriptor)
        # Without this, Linux can give the data from its memory and not from the stick.
        os.posix_fadvise(self.descriptor, 0, self.end * SECTOR, os.POSIX_FADV_DONTNEED)
        if self.read() != expected:
            raise StickError("the stick gives different data after the write")


def write_new(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("xb") as file:
        file.write(data)
        file.flush()
        os.fsync(file.fileno())
    if path.read_bytes() != data:
        raise StickError(f"{path} has different data after the write. The stick did not change")


def range_text(first, count):
    return f"sectors {first} to {first + count - 1} ({count * SECTOR} bytes)"


def describe(target, start):
    print(f"Disk: {target.name}, {target.model}, {target.size} bytes ({target.size / 1e9:.2f} GB)")
    for number, part in enumerate(start.partitions, 1):
        print(f"Partition {number}: type 0x{part.kind:02X}, {range_text(part.first, part.count)}")
    if start.room:
        print(f"Space for a loader: {range_text(FIRST_SECTOR, start.room)}")
    else:
        print("Space for a loader: none")


def describe_loader(start):
    blocks = count_blocks(start.read(FIRST_SECTOR)) if start.room else 0
    if blocks:
        print(f"Loader: sector {FIRST_SECTOR} has the form of an IPL block. Blocks in sequence: {blocks}")
    else:
        print(f"Loader: none. Sector {FIRST_SECTOR} does not have the form of an IPL block")


def confirm(target, ask):
    try:
        answer = ask(f"To continue, type the name of the disk, {target.name}: ")
    except EOFError:
        answer = ""
    if answer.strip() != target.name:
        raise StickError("no confirmation. The stick did not change")


def open_for_write(args):
    target, facts = find_target(args.target)
    if facts:
        examine_disk(facts, args.fixed_reader)
    return target


def write_sectors(start, first, data, saved):
    try:
        start.write(first, data)
    except (StickError, OSError) as error:
        raise StickError(f"{error}. The start of the stick is possibly incorrect. "
                         f"{saved} has its old sectors") from None


def add(args, ask):
    loader = read_loader(args.loader)
    target = open_for_write(args)
    if args.saved.exists():
        raise StickError(f"{args.saved} is already there. Give a new name")
    with open_target(target, writes=True) as descriptor:
        start = Start(descriptor, target.sectors)
        count = len(loader) // SECTOR
        if count > start.room:
            raise StickError(f"the loader needs {count} sectors, and the space has {start.room}. "
                             "See docs/magic-memory-stick.md#make-more-space")
        describe(target, start)
        describe_loader(start)
        print(f"Save file: {args.saved}, {start.end * SECTOR} bytes")
        print(f"The script writes {range_text(FIRST_SECTOR, count)}. No other sector changes")
        confirm(target, ask)
        write_new(args.saved, start.read())
        write_sectors(start, FIRST_SECTOR, loader, args.saved)
    print("the loader is on the stick, and the sectors are correct after a new read")


def undo(args, ask):
    target = open_for_write(args)
    saved = args.saved.read_bytes()
    with open_target(target, writes=True) as descriptor:
        start = Start(descriptor, target.sectors)
        old = start.read()
        if len(saved) != len(old) or saved[:SECTOR] != old[:SECTOR]:
            raise StickError(f"{args.saved} is not from this stick, or the stick has a new format")
        if saved == old:
            raise StickError("the stick already has these sectors. It did not change")
        describe(target, start)
        print(f"The script writes {range_text(1, start.end - 1)}. No other sector changes")
        confirm(target, ask)
        write_sectors(start, 1, saved[SECTOR:], args.saved)
    print("the old sectors are on the stick, and they are correct after a new read")


def show(args, _):
    target, _ = find_target(args.target)
    with open_target(target) as descriptor:
        start = Start(descriptor, target.sectors)
        describe(target, start)
        describe_loader(start)


def save(args, _):
    target, _ = find_target(args.target)
    with open_target(target) as descriptor:
        start = Start(descriptor, target.sectors)
        write_new(args.saved, start.read())
        print(f"wrote {args.saved} with {range_text(0, start.end)} of {target.name}")


def make_parser():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(required=True)
    for work, text in ((show, "tell what is on the stick. This only reads"),
                       (save, "save the sectors before the partition. This only reads the stick"),
                       (add, "write a loader, after a save and a confirmation"),
                       (undo, "write the saved sectors back, after a confirmation")):
        command = commands.add_parser(work.__name__, help=text)
        command.set_defaults(work=work)
        command.add_argument("target", type=Path, help="a full disk such as /dev/sdb, or an image")
        if work is add:
            command.add_argument("loader", type=Path, help="your file with the loader")
        if work is not show:
            command.add_argument("saved", type=Path, metavar="save_file",
                                 help="the file of an earlier save" if work is undo else "a new file")
        if work in (add, undo):
            command.add_argument("--fixed-reader", action="store_true",
                                 help="accept a USB reader that does not tell that it is removable")
    return parser


def main(argv, ask=input):
    args = make_parser().parse_args(argv)
    try:
        args.work(args, ask)
    except (StickError, TargetError, TableError, OSError) as error:
        if isinstance(error, PermissionError):
            error = f"{error}. A disk needs the rights of the administrator"
        print(f"magic_stick: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
