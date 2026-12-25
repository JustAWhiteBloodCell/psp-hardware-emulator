#!/usr/bin/env python3
"""Decrypt a ~PSP module into firmware/. See docs/formats/psp-module.md."""
import argparse
import hashlib
import re
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fw_inventory import default_root
from psp_crypto import CURVE_SIZE, aes_cbc, cmac, ecdsa_is_correct, xor

MODULE_HEADER = 0x150
TABLE_SIZE = 0x90
GROUP_SIZE = 5 * 21
KIRK_HEADER = 0x90
KIRK_INFO = 0x60  # The CMAC values and signatures cover the bytes from here
KIRK_MODE_1 = 1
KEY_LINE = re.compile(r"(kirk1|kirk1-ecdsa|kirk17-curve|kirk18|kirk7-[0-9a-f]{2}"
                      r"|psar-names-[0-9]{3}|module-console-[12]"
                      r"|module-[0-9a-f]{8}-[0-9a-f]{2}) *= *([0-9a-f]+)")


class ModuleError(Exception):
    pass


def key_size(name):
    if name == "kirk1-ecdsa":
        return CURVE_SIZE
    if name == "kirk17-curve":
        return GROUP_SIZE
    is_table = name.startswith("module-") and not name.startswith("module-console-")
    return TABLE_SIZE if is_table else 16


def read_keys(text):
    """Return the keys by name. An error message must not contain a key."""
    keys = {}
    for number, line in enumerate(text.splitlines(), 1):
        line = line.strip().lower()
        if not line or line.startswith("#"):
            continue
        match = KEY_LINE.fullmatch(line)
        if not match:
            raise ModuleError(f"keys.txt line {number} is not a key")
        name, value = match.groups()
        if len(value) != 2 * key_size(name):
            raise ModuleError(f"keys.txt line {number} has an incorrect length")
        if name in keys:
            raise ModuleError(f"keys.txt line {number} gives {name} again")
        keys[name] = bytes.fromhex(value)
    return keys


def check(what, is_correct):
    if not is_correct:
        raise ModuleError(f"the {what} is incorrect")


def need(keys, name):
    if name not in keys:
        raise ModuleError(f"keys.txt does not contain {name}")
    return keys[name]


def find_table(tag, keys):
    """Return the module table and its KIRK 7 key."""
    for name, table in keys.items():
        if name.startswith(f"module-{tag:08x}-"):
            return table, need(keys, f"kirk7-{name[-2:]}")
    raise ModuleError(f"keys.txt has no table for tag {tag:#010x}")


def has_correct_hash(module, table):
    hashed = table[:0x14] + module[0xE8:0x150] + module[0x80:0xD0] + module[:0x80]
    return hashlib.sha1(hashed).digest() == module[0xD4:0xE8]


def change_to_type_0(module, key):
    """See docs/formats/psp-module.md#type-1."""
    fields = module[0xD4:MODULE_HEADER] + module[0x80:0xD0]
    fields = fields[:0x0C] + aes_cbc(key, fields[0x0C:0xAC]) + fields[0xAC:]
    return module[:0x80] + fields[0x7C:] + module[0xD0:0xD4] + fields[:0x7C]


def unwrap_type_9(module, table, key):
    """See docs/formats/psp-module.md#type-9."""
    fields = module[0x140:0x150] + module[0x12C:0x140] + module[0x80:0xB0] + module[0xC0:0xD0]
    fields = aes_cbc(key, fields[:0x60]) + fields[0x60:]
    number, digest, hidden = fields[:0x10], fields[0x10:0x24], fields[0x24:]
    sizes = module[0xB0:0xC0]
    hashed = (module[0xD0:0xD4] + table[:0x10] + bytes(0x58) + number + hidden + sizes
              + module[:0x80])
    check("SHA-1 of the header", hashlib.sha1(hashed).digest() == digest)
    header = xor(aes_cbc(key, xor(hidden, table[0x10:0x50])), table[0x50:])
    return header.ljust(KIRK_INFO, b"\0") + struct.pack("<I12x", KIRK_MODE_1) + sizes + bytes(0x10)


def unwrap_kirk_header(module, keys):
    """See docs/formats/psp-module.md#first-layer."""
    tag, = struct.unpack_from("<I", module, 0xD0)
    table, key = find_table(tag, keys)
    if not any(module[0xD4:0x104]):
        return unwrap_type_9(module, table, key)
    if not has_correct_hash(module, table):
        module = change_to_type_0(module, key)
    check("SHA-1 of the header", has_correct_hash(module, table))
    block = module[0x110:0x150] + module[0x80:0xD0]
    hidden = aes_cbc(key, xor(block[:0x70], table[0x14:0x84]))
    return xor(hidden, table[0x20:]) + block[0x70:]


def kirk_1(data, keys):
    """See docs/formats/psp-module.md#second-layer."""
    mode, signature = struct.unpack_from("<IB", data, KIRK_INFO)
    size, offset = struct.unpack_from("<II", data, 0x70)
    if mode != KIRK_MODE_1:
        raise ModuleError(f"KIRK mode {mode} is not supported")
    start = KIRK_HEADER + offset
    end = start + size + -size % 16
    if offset % 16 or end > len(data):
        raise ModuleError("the module is truncated, or its sizes are incorrect")
    pair = aes_cbc(need(keys, "kirk1"), data[:0x20])
    info, signed = data[KIRK_INFO:KIRK_HEADER], data[KIRK_INFO:end]
    if signature & 1:
        curve = need(keys, "kirk1-ecdsa")
        check("header signature", ecdsa_is_correct(curve, info, data[0x10:0x38]))
        check("data signature", ecdsa_is_correct(curve, signed, data[0x38:0x60]))
    else:
        check("header CMAC", cmac(pair[16:], info) == data[0x20:0x30])
        check("data CMAC", cmac(pair[16:], signed) == data[0x30:0x40])
    return aes_cbc(pair[:16], data[start:end])[:size]


def decrypt_module(module, keys):
    if module[:4] != b"~PSP":
        raise ModuleError("this is not a ~PSP module")
    return decrypt_type_0(module, keys)


def decrypt_type_0(module, keys):
    """The blocks of a PSAR archive have the same format, but not the text ~PSP."""
    if len(module) < MODULE_HEADER:
        raise ModuleError("the file is too short for a module header")
    header = unwrap_kirk_header(module, keys)
    return kirk_1(header + module[:0x80] + module[MODULE_HEADER:], keys)


def describe(program):
    if program[:4] == b"\x7fELF":
        return "ELF"
    return "gzip" if program[:2] == b"\x1f\x8b" else "unknown type"


def open_firmware(out=None):
    """Return the keys. If there is an output path, make sure that Git ignores it."""
    root = default_root().resolve()
    if out and not out.resolve().is_relative_to(root):
        raise ModuleError(f"the output must be in {root}")
    return read_keys((root / "keys.txt").read_text())


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("module", type=Path)
    parser.add_argument("out", type=Path, help="a new file in the firmware folder")
    args = parser.parse_args(argv)
    try:
        keys = open_firmware(args.out)
        program = decrypt_module(args.module.read_bytes(), keys)
        with args.out.open("xb") as out:
            out.write(program)
    except (ModuleError, OSError) as error:
        print(f"decrypt_psp: {error}", file=sys.stderr)
        return 1
    print(f"all header checks are correct: {describe(program)}, {len(program)} bytes")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
