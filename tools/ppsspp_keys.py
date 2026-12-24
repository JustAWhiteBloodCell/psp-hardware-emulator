#!/usr/bin/env python3
"""Write firmware/keys.txt from a PPSSPP source folder. See firmware/README.md."""
import argparse
import re
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fw_inventory import default_root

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


def curve(source):
    """Return the ECDSA numbers of KIRK command 1. Each one has 21 bytes, high byte first."""
    sizes = {"ec_p": 20, "ec_a": 20, "ec_N1": 21, "Gx1": 20, "Gy1": 20, "Px1": 20, "Py1": 20}
    return b"".join(bytes(numbers(source, name, size)).rjust(21, b"\0")
                    for name, size in sizes.items())


def kirk_keys(source):
    yield "kirk1", bytes(numbers(source, "kirk1_key", 16))
    yield "kirk1-ecdsa", curve(source)
    vault = bytes(numbers(source, "keyvault", SLOTS * 16))
    for slot in range(SLOTS):
        yield f"kirk7-{slot:02x}", vault[slot * 16:][:16]


def module_tables(source):
    """Return the tables by name, and the tags that this tool does not convert."""
    match = re.search(r"\bg_tagInfo\[\]\s*=\s*\{(.*?)\n\};", source, re.DOTALL)
    rows = ROW.findall(match[1]) if match else []
    if not rows:
        raise SourceError("the source has no g_tagInfo table")
    tables, raw, seen = {}, [], set()
    for tag, array, slot, is_raw in rows:
        tag = int(tag, 16)
        if tag in seen:  # PPSSPP also uses the first row
            continue
        seen.add(tag)
        if is_raw:
            raw.append(tag)
            continue
        words = numbers(source, array, TABLE_WORDS)
        tables[f"module-{tag:08x}-{int(slot, 16):02x}"] = struct.pack(f"<{TABLE_WORDS}I", *words)
    return tables, raw


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ppsspp", type=Path, help="the PPSSPP source folder")
    args = parser.parse_args(argv)
    out = default_root() / "keys.txt"
    try:
        tables, raw = module_tables((args.ppsspp / DECRYPTER).read_text())
        keys = {**dict(kirk_keys((args.ppsspp / ENGINE).read_text())), **tables}
        with out.open("x") as file:
            file.write("# Do not share this file. See firmware/README.md.\n")
            file.writelines(f"{name} = {key.hex()}\n" for name, key in keys.items())
    except (SourceError, OSError) as error:
        print(f"ppsspp_keys: {error}", file=sys.stderr)
        return 1
    print(f"wrote {len(keys)} keys to {out}")
    for tag in raw:
        print(f"skipped tag {tag:#010x}: its table is in a different form")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
