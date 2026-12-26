#!/usr/bin/env python3
"""Make the blocks of our own IPL with an invented key. See docs/own-ipl.md#blocks."""
import argparse
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ipl_image import IPL_BLOCK
from psp_crypto import aes_cbc, cmac

# There is no option for a different key, so no console starts these blocks.
INVENTED_KEY = b"\x11" * 16
DATA_KEY, CMAC_KEY = b"\x22" * 16, b"\x33" * 16
KIRK_HEADER, IPL_HEADER = 0x90, struct.Struct("<4I")
DATA_SIZE = IPL_BLOCK - KIRK_HEADER - IPL_HEADER.size
WORD = 4


class BlocksError(Exception):
    pass


def encrypt(plain):
    """See docs/hardware/kirk.md#data-layout-of-command-1."""
    info = struct.pack("<4I2I24x", 1, 0, 0, 0, len(plain), 0)
    data = aes_cbc(DATA_KEY, plain, encrypt=True)
    header = aes_cbc(INVENTED_KEY, DATA_KEY + CMAC_KEY, encrypt=True)
    header += cmac(CMAC_KEY, info) + cmac(CMAC_KEY, info + data)
    return header.ljust(0x60, b"\0") + info + data


def make_blocks(program, load, entry):
    """See docs/hardware/boot-rom.md#6-ipl-blocks."""
    if not program:
        raise BlocksError("the program is empty")
    program += bytes(-len(program) % WORD)
    blocks, checksum = b"", 0
    for at in range(0, len(program), DATA_SIZE):
        data = program[at:at + DATA_SIZE]
        is_last = at + DATA_SIZE >= len(program)
        header = IPL_HEADER.pack(load + at, len(data), entry if is_last else 0, checksum)
        blocks += encrypt((header + data).ljust(IPL_BLOCK - KIRK_HEADER, b"\0"))
        checksum = sum(struct.unpack(f"<{len(data) // WORD}I", data)) & 0xFFFFFFFF
    return blocks


def key_file():
    return f"kirk1 = {INVENTED_KEY.hex()}\n"


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("program", type=Path, help="the plain program")
    parser.add_argument("address", type=lambda text: int(text, 0),
                        help="the load address, which is also the entry point")
    parser.add_argument("blocks", type=Path, help="the file for the blocks")
    parser.add_argument("keys", type=Path, help="the file for the invented key")
    args = parser.parse_args(argv)
    try:
        args.blocks.write_bytes(make_blocks(args.program.read_bytes(), args.address, args.address))
        args.keys.write_text(key_file())
    except (BlocksError, OSError) as error:
        print(f"ipl_blocks: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
