#!/usr/bin/env python3
"""Write firmware/keys.txt from a PPSSPP source folder. See firmware/README.md."""
import argparse
import re
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fw_inventory import default_root
from psp_crypto import aes_cbc

ENGINE = "ext/libkirk/kirk_engine.c"
DECRYPTER = "Core/ELF/PrxDecrypter.cpp"
SLOTS = 0x80
TABLE_WORDS = 0x90 // 4
ROW = re.compile(r"\{\s*0x(\w+),\s*(\w+),\s*0x(\w+)\s*(?:,\s*0x\w+\s*)?(,\s*true\s*)?\}")


class SourceError(Exception):
    pass


def numbers(source, name, count):
    """Return the numbers in the C array with this name."""
    match = re.search(rf"\b{name}(?:\[\w*\])+\s*=\s*(\{{.*?\}})\s*;", source, re.DOTALL)
    if not match:
        raise SourceError(f"the source has no array {name}")
    found = [int(n, 16) for n in re.findall(r"\b0x[0-9a-fA-F]+\b", match[1])]
    if len(found) != count:
        raise SourceError(f"{name} has {len(found)} numbers, not {count}")
    return found


# The numbers of KIRK commands 1 and 17, with their sizes. Command 17 gets the public point as input.
CURVE_1 = {"ec_p": 20, "ec_a": 20, "ec_N1": 21, "Gx1": 20, "Gy1": 20, "Px1": 20, "Py1": 20}
CURVE_17 = {"ec_p": 20, "ec_a": 20, "ec_N2": 21, "Gx2": 20, "Gy2": 20}


def curve(source, sizes):
    """Return the ECDSA numbers of one command. Each one has 21 bytes, high byte first."""
    return b"".join(bytes(numbers(source, name, size)).rjust(21, b"\0")
                    for name, size in sizes.items())


def kirk_keys(source):
    yield "kirk1", bytes(numbers(source, "kirk1_key", 16))
    yield "kirk1-ecdsa", curve(source, CURVE_1)
    yield "kirk17-curve", curve(source, CURVE_17)
    vault = bytes(numbers(source, "keyvault", SLOTS * 16))
    for slot in range(SLOTS):
        yield f"kirk7-{slot:02x}", vault[slot * 16:][:16]


def module_tables(source, keys):
    match = re.search(r"\bg_tagInfo\[\]\s*=\s*\{(.*?)\n\};", source, re.DOTALL)
    rows = ROW.findall(match[1]) if match else []
    if not rows:
        raise SourceError("the source has no g_tagInfo table")
    tables, seen = {}, set()
    for tag, array, slot, is_raw in rows:
        tag, slot = int(tag, 16), int(slot, 16)
        if tag in seen:  # PPSSPP also uses the first row
            continue
        seen.add(tag)
        table = struct.pack(f"<{TABLE_WORDS}I", *numbers(source, array, TABLE_WORDS))
        if is_raw:  # KIRK command 7 changes the raw form into the form that we use
            table = aes_cbc(keys[f"kirk7-{slot:02x}"], table)
        tables[f"module-{tag:08x}-{slot:02x}"] = table
    return tables


def console_constants(source):
    """The names have the sequence of use. See docs/formats/psp-module.md#layer-of-the-console"""
    yield "module-console-1", bytes(numbers(source, "g_signcheckKeys1", 16))
    yield "module-console-2", bytes(numbers(source, "g_signcheckKeys0", 16))


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ppsspp", type=Path, help="the PPSSPP source folder")
    args = parser.parse_args(argv)
    out = default_root() / "keys.txt"
    try:
        keys = dict(kirk_keys((args.ppsspp / ENGINE).read_text()))
        decrypter = (args.ppsspp / DECRYPTER).read_text()
        keys |= module_tables(decrypter, keys) | dict(console_constants(decrypter))
        with out.open("x") as file:
            file.write("# Do not share this file. See firmware/README.md.\n")
            file.writelines(f"{name} = {key.hex()}\n" for name, key in keys.items())
    except (SourceError, OSError) as error:
        print(f"ppsspp_keys: {error}", file=sys.stderr)
        return 1
    print(f"wrote {len(keys)} keys to {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
