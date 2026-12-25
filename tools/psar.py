#!/usr/bin/env python3
"""List and extract the DATA.PSAR of an updater. See docs/formats/psar.md."""
import argparse
import re
import struct
import sys
import zlib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from decrypt_psp import MODULE_HEADER, ModuleError, decrypt_type_0, need, open_firmware
from psp_crypto import aes_cbc, des_cbc

FILE_HEADER = struct.Struct("<4s3I")
ENTRY = struct.Struct("<I252s4I")
MANGLED = slice(0x20, MODULE_HEADER)
MANGLE_KEY = "kirk7-55"
NAMES_KEY = "psar-names-"
# The list for the PSP-1000. See docs/formats/psar.md#name-lists
NAME_LIST = "00001"
SAFE_NAME = re.compile(r"(flash\d|ipl):(/[A-Za-z0-9_-][A-Za-z0-9_.-]*)+")


class PsarError(Exception):
    pass


class Reader:
    """Decrypts one block after the other."""

    def __init__(self, data, keys):
        magic, self.version, size, _ = (
            FILE_HEADER.unpack_from(data) if len(data) >= FILE_HEADER.size else (None,) * 4)
        if magic != b"PSAR":
            raise PsarError("this is not a PSAR archive")
        if self.version not in (1, 2, 3):
            raise PsarError(f"version {self.version} is not supported")
        self.at, self.end = FILE_HEADER.size, FILE_HEADER.size + size
        if self.end > len(data):
            raise PsarError("the archive is truncated")
        self.data, self.keys = data, keys

    def next_block(self):
        header = self.data[self.at:self.at + MODULE_HEADER]
        try:
            if self.version >= 2:
                clear = aes_cbc(need(self.keys, MANGLE_KEY), header[MANGLED])
                header = header[:MANGLED.start] + clear
            size, = struct.unpack_from("<I", header, 0xB0)
            body = self.at + MODULE_HEADER
            end = body + size + -size % 16
            plain = decrypt_type_0(header + self.data[body:end], self.keys)
        except (ModuleError, ValueError, struct.error) as error:
            raise PsarError(f"block at {self.at:#x}: {error}") from error
        self.at = end
        return plain


def read_archive(data, keys):
    """Give the name and the contents of each file. A folder has None."""
    reader = Reader(data, keys)
    blocks, = struct.unpack_from("<I", reader.next_block(), 8)
    if reader.version >= 2:
        reader.next_block()
    count = 0
    while reader.at < reader.end:
        yield read_file(reader)
        count += 1
    if count != blocks - 1:
        raise PsarError(f"the archive has {count} files, not {blocks - 1}")


def read_file(reader):
    entry = reader.next_block()
    if len(entry) != ENTRY.size:
        raise PsarError(f"the entry before {reader.at:#x} has an incorrect size")
    _, name, _, packed_size, size, _ = ENTRY.unpack(entry)
    name = name.split(b"\0")[0].decode("ascii", "replace")
    if size == 0 and packed_size == 0:
        return name, None
    start = reader.at
    packed = reader.next_block()
    try:
        content = zlib.decompress(packed)
    except zlib.error as error:
        raise PsarError(f"{name}: {error}") from error
    if reader.at - start != packed_size or len(content) != size:
        raise PsarError(f"{name}: the sizes in the entry are incorrect")
    return name, content


def read_name_list(content, keys):
    """Give the name of each number. Only the correct key gives a correct hash."""
    for name, key in keys.items():
        if not name.startswith(NAMES_KEY):
            continue
        try:
            text = decrypt_type_0(des_cbc(key[:8], key[8:], content), keys)
        except (ModuleError, ValueError):
            continue
        rows = [line.split(",") for line in text.decode("ascii", "replace").splitlines()]
        names = dict(row for row in rows if len(row) == 2)
        if len(names) != len(rows) or len(set(names.values())) != len(rows):
            raise PsarError("the name list has an incorrect line")
        return names
    raise PsarError("keys.txt has no key for the name list")


def give_names(files, keys):
    """Replace the numbers. Also give the numbers that the PSP-1000 does not use."""
    contents = dict(files)
    if NAME_LIST not in contents:
        return files, []
    names = read_name_list(contents[NAME_LIST], keys)
    if not names.keys() <= contents.keys():
        raise PsarError("the name list has a number that is not in the archive")
    named = [(names[number], content) for number, content in files if number in names]
    return named, [number for number, _ in files if number not in names]


def list_files(args):
    for name, content in read_archive(args.file.read_bytes(), open_firmware()):
        size = "folder" if content is None else len(content)
        print(f"{size:>10} {name}")


def extract(args):
    keys = open_firmware(args.folder)
    files, unnamed = give_names(list(read_archive(args.file.read_bytes(), keys)), keys)
    for name, _ in files:
        if not SAFE_NAME.fullmatch(name):
            raise PsarError(f"the name {name!r} is not safe")
    args.folder.mkdir()
    for name, content in files:
        path = args.folder / name.replace(":", "")
        if content is None:
            path.mkdir(parents=True, exist_ok=True)
            continue
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open("xb") as out:
            out.write(content)
    print(f"wrote {len(files)} files to {args.folder}")
    if unnamed:
        print(f"{len(unnamed)} entries have no name for the PSP-1000: {' '.join(unnamed)}")


def main(argv):
    top = argparse.ArgumentParser(description=__doc__)
    commands = top.add_subparsers(required=True)
    listing = commands.add_parser("list", help="show the files")
    listing.set_defaults(run=list_files)
    listing.add_argument("file", type=Path)
    extraction = commands.add_parser("extract", help="write the files to a new folder")
    extraction.set_defaults(run=extract)
    extraction.add_argument("file", type=Path)
    extraction.add_argument("folder", type=Path, help="a new folder in the firmware folder")
    args = top.parse_args(argv)
    try:
        args.run(args)
    except (PsarError, ModuleError, OSError) as error:
        print(f"psar: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
