#!/usr/bin/env python3
"""Read the key of the name lists from an updater into keys.txt. It shows no key.

See docs/formats/psar.md#key-of-the-name-lists.
"""
import argparse
import re
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import pbp
from decrypt_psp import ModuleError, decrypt_module, open_firmware
from fw_inventory import default_root, parse_sfo
from key_file import add_lines, key_lines
from psar import NAME_LIST, NAMES_KEY, PsarError, read_archive, read_name_list

# lui a2 / ori a2 / lui a3 / ori a3: the low and the high half of the key.
# lui v0 / addiu s0,v0: the address of the start value. Other instructions can be between them.
FUNCTION = re.compile(rb"(..)\x06\x3c(..)\xc6\x34(..)\x07\x3c(..)\xe7\x34"
                      rb".{0,64}?(..)\x02\x3c.{0,64}?(..)\x50\x24", re.DOTALL)
FIRST_SEGMENT = struct.Struct("<4x2I")
SEGMENTS_AT = 0x1C


class KeyNotFound(Exception):
    pass


def possible_keys(program):
    """Give the DES key and the start value of each place that has the form of the function."""
    for match in FUNCTION.finditer(program):
        low_high, low_low, high_high, high_low, address_high, address_low = match.groups()
        key = b"".join(half[::-1] for half in (high_high, high_low, low_high, low_low))
        address = (struct.unpack("<H", address_high)[0] << 16) + struct.unpack("<h", address_low)[0]
        start = read_address(program, address, 8)
        if len(start) == 8:
            yield key + start


def read_address(program, address, size):
    """The code and its constants are in the first segment."""
    header, = struct.unpack_from("<I", program, SEGMENTS_AT)
    offset, first = FIRST_SEGMENT.unpack_from(program, header)
    at = offset + address - first
    return program[at:at + size]


def find_key(program, name_list, keys):
    """Only the correct key opens the list."""
    others = {name: key for name, key in keys.items() if not name.startswith(NAMES_KEY)}
    for key in possible_keys(program):
        try:
            read_name_list(name_list, {**others, f"{NAMES_KEY}000": key})
        except PsarError:
            continue
        return key
    raise KeyNotFound("the updater program has no key that opens the list")


def read_updater(updater, keys):
    """Give the name of the key and its value."""
    sections = dict(zip(pbp.SECTIONS, (data for _, data in pbp.parse(updater)[1]), strict=True))
    version = parse_sfo(sections["PARAM.SFO"]).get("UPDATER_VER", "")
    archive = read_archive(sections["DATA.PSAR"], keys)
    name_list = next((content for name, content in archive if name == NAME_LIST), None)
    if name_list is None:
        raise KeyNotFound("the archive has no name list, so no key is necessary")
    program = decrypt_module(sections["DATA.PSP"], keys)
    return NAMES_KEY + version.replace(".", ""), find_key(program, name_list, keys)


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("updater", type=Path, help="the EBOOT.PBP file of an updater")
    args = parser.parse_args(argv)
    file = default_root() / "keys.txt"
    try:
        name, key = read_updater(args.updater.read_bytes(), open_firmware())
        is_new = name not in key_lines(file)
        add_lines(file, {name: f"{name} = {key.hex()}"})
    except (KeyNotFound, PsarError, ModuleError, pbp.PbpError, ValueError, struct.error, OSError) as error:
        print(f"name_list_key: {error}", file=sys.stderr)
        return 1
    print(f"wrote {name} to {file}" if is_new else f"{file} has {name}, and it did not change")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
