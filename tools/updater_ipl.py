#!/usr/bin/env python3
"""Get the encrypted IPL blocks of an updater. See docs/formats/nand-image.md#ipl."""
import argparse
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import pbp
from decrypt_psp import KIRK_INFO, ModuleError, decrypt_module, kirk_1, open_firmware
from ipl_image import IPL_BLOCK

MODULE_NAME = b"IplUpdater"
NAME = slice(0x0A, 0x26)
SIZE = 0x2C
KIRK_MODE_1 = struct.pack("<I", 1)
BLOCK_HEADER = struct.Struct("<4I")


class IplError(Exception):
    pass


def find_module(program):
    """Give the ~PSP module that writes the IPL."""
    at = program.find(b"~PSP")
    while at >= 0:
        if program[at:][NAME].split(b"\0")[0] == MODULE_NAME:
            size, = struct.unpack_from("<I", program, at + SIZE)
            return program[at:at + size]
        at = program.find(b"~PSP", at + 4)
    raise IplError(f"the updater has no module {MODULE_NAME.decode()}")


def entry_point(block, keys):
    """Give the entry point if this is a correct block, or nothing. Only the last block has one."""
    try:
        header = kirk_1(block, keys)[:BLOCK_HEADER.size]
    except (ModuleError, struct.error):
        return None
    return BLOCK_HEADER.unpack(header)[2] if len(header) == BLOCK_HEADER.size else None


def find_blocks(module, keys):
    """Give all blocks from the first correct one to the one with the entry point."""
    mode = module.find(KIRK_MODE_1, KIRK_INFO)
    while mode >= 0:
        start = at = mode - KIRK_INFO
        while (entry := entry_point(module[at:at + IPL_BLOCK], keys)) is not None:
            at += IPL_BLOCK
            if entry:
                return module[start:at]
        if at != start:
            raise IplError(f"IPL block {(at - start) // IPL_BLOCK} is not correct")
        mode = module.find(KIRK_MODE_1, mode + 1)
    raise IplError("the module has no IPL block")


def read_ipl(updater, keys):
    _, sections = pbp.parse(updater)
    _, program = sections[pbp.SECTIONS.index("DATA.PSP")]
    module = find_module(decrypt_module(program, keys))
    return find_blocks(decrypt_module(module, keys), keys)


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("updater", type=Path, help="the EBOOT.PBP file of an updater")
    parser.add_argument("out", type=Path, help="a new file in the firmware folder")
    args = parser.parse_args(argv)
    try:
        ipl = read_ipl(args.updater.read_bytes(), open_firmware(args.out))
        with args.out.open("xb") as out:
            out.write(ipl)
    except (IplError, ModuleError, pbp.PbpError, OSError) as error:
        print(f"updater_ipl: {error}", file=sys.stderr)
        return 1
    print(f"wrote {len(ipl) // IPL_BLOCK} blocks to {args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
