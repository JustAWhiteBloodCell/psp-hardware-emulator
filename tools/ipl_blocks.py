#!/usr/bin/env python3
"""Make the blocks of our own IPL. See docs/own-ipl.md#blocks."""
import argparse
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from decrypt_psp import ModuleError, find_table, need, open_firmware
from ipl_image import IPL_BLOCK
from psp_crypto import aes_cbc, cmac

# No console starts blocks with this key.
INVENTED_KEY = b"\x01" * 16
DATA_KEY, CMAC_KEY = b"\x22" * 16, b"\x33" * 16
KIRK_HEADER, IPL_HEADER = 0x90, struct.Struct("<4I")
DATA_SIZE = IPL_BLOCK - KIRK_HEADER - IPL_HEADER.size
WORD = 4
# See docs/own-ipl.md#tables
TABLES_ADDRESS, TABLES_MARK = 0x84070000, b"TABL"


class BlocksError(Exception):
    pass


def encrypt(plain, key):
    """See docs/hardware/kirk.md#data-layout-of-command-1."""
    info = struct.pack("<4I2I24x", 1, 0, 0, 0, len(plain), 0)
    data = aes_cbc(DATA_KEY, plain, encrypt=True)
    header = aes_cbc(key, DATA_KEY + CMAC_KEY, encrypt=True)
    header += cmac(CMAC_KEY, info) + cmac(CMAC_KEY, info + data)
    return header.ljust(0x60, b"\0") + info + data


def divide(program, load):
    """Give the address and the data for each block."""
    program += bytes(-len(program) % WORD)
    return [(load + at, program[at:at + DATA_SIZE]) for at in range(0, len(program), DATA_SIZE)]


def make_blocks(program, load, entry, tables=b"", key=INVENTED_KEY):
    """See docs/hardware/boot-rom.md#6-ipl-blocks."""
    if not program:
        raise BlocksError("the program is empty")
    parts = divide(tables, TABLES_ADDRESS) + divide(program, load)
    blocks, checksum = b"", 0
    for number, (address, data) in enumerate(parts, 1):
        header = IPL_HEADER.pack(address, len(data), entry if number == len(parts) else 0, checksum)
        blocks += encrypt((header + data).ljust(IPL_BLOCK - KIRK_HEADER, b"\0"), key)
        checksum = sum(struct.unpack(f"<{len(data) // WORD}I", data)) & 0xFFFFFFFF
    return blocks


def make_tables(keys, tags):
    """Give the tables of these tags, with the numbers of their KIRK keys."""
    tables = TABLES_MARK + struct.pack("<I", len(tags))
    for tag in tags:
        table, _ = find_table(tag, keys)
        name = next(name for name in keys if name.startswith(f"module-{tag:08x}-"))
        tables += struct.pack("<II", tag, int(name[-2:], 16)) + table
    return tables


def key_file():
    return f"kirk1 = {INVENTED_KEY.hex()}\n"


def write_files(args):
    """The key and the tables of the user must not go out of the firmware folder."""
    if args.user_key == bool(args.keys):
        raise BlocksError("give the file for the invented key, or --user-key")
    has_secret = args.user_key or args.tables
    keys = open_firmware(args.blocks) if has_secret else {}
    key = need(keys, "kirk1") if args.user_key else INVENTED_KEY
    tables = make_tables(keys, args.tables) if args.tables else b""
    args.blocks.write_bytes(make_blocks(args.program.read_bytes(), args.address, args.address,
                                        tables, key))
    if args.keys:
        args.keys.write_text(key_file())


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("program", type=Path, help="the plain program")
    parser.add_argument("address", type=lambda text: int(text, 0),
                        help="the load address, which is also the entry point")
    parser.add_argument("blocks", type=Path, help="the file for the blocks")
    parser.add_argument("keys", type=Path, nargs="?", help="the file for the invented key")
    parser.add_argument("--user-key", action="store_true",
                        help="use kirk1 of firmware/keys.txt in place of the invented key. The "
                             "blocks must then be in firmware/, and nobody can share them")
    parser.add_argument("--tables", type=lambda text: int(text, 16), nargs="+", metavar="TAG",
                        help="add these tables of firmware/keys.txt. The blocks must then be in "
                             "firmware/, and nobody can share them")
    args = parser.parse_args(argv)
    try:
        write_files(args)
    except (BlocksError, ModuleError, OSError) as error:
        print(f"ipl_blocks: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
