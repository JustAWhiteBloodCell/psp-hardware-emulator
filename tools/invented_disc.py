#!/usr/bin/env python3
"""Make a small disc image with invented contents and no program.

See docs/formats/invented-disc.md.
"""
import argparse
import re
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import param_sfo

SECTOR = 2048
VOLUME, END, LITTLE_TABLE, BIG_TABLE = 16, 17, 18, 20
ROOT, GAME, SYSTEM = 22, 23, 24
UMD_DATA, PARAMETERS, PROGRAM = 25, 26, 27
SECTORS = 32
ROOT_NAME, PARENT_NAME = b"\0", b"\1"
# Name, sector, and the number of the parent in this list, from 1.
FOLDERS = ((ROOT_NAME, ROOT, 1), (b"PSP_GAME", GAME, 1), (b"SYSDIR", SYSTEM, 2))
DISC_ID = "TEST-00001"
TITLE_BYTES = 127
DATE = bytes([106, 1, 1, 0, 0, 0, 0])
LONG_DATE = b"2006010100000000\0"


class DiscError(Exception):
    pass


def both(kind, value):
    """ISO 9660 has most numbers in the two byte sequences."""
    return struct.pack("<" + kind, value) + struct.pack(">" + kind, value)


def plain_record(name, at, size, is_folder):
    size_and_place = both("I", at) + both("I", size) + DATE
    rest = bytes([2 if is_folder else 0, 0, 0]) + both("H", 1) + bytes([len(name)]) + name
    data = b"\0" + size_and_place + rest
    data += bytes((len(data) + 1) % 2)
    return bytes([len(data) + 1]) + data


def record(name, at, size=SECTOR, is_folder=False):
    """The PSP needs the 14 bytes of CD-XA at the end."""
    data = plain_record(name, at, size, is_folder)
    extra = bytes(4) + (b"\x8d\x55" if is_folder else b"\x0d\x55") + b"UA" + bytes(6)
    return bytes([len(data) + len(extra)]) + data[1:] + extra


def folder(at, parent, *records):
    own = record(ROOT_NAME, at, is_folder=True)
    return own + record(PARENT_NAME, parent, is_folder=True) + b"".join(records)


def path_table(order):
    rows = (bytes([len(name), 0]) + struct.pack(order + "IH", at, parent) + name + bytes(len(name) % 2)
            for name, at, parent in FOLDERS)
    return b"".join(rows)


def volume_descriptor():
    data = bytearray(SECTOR)

    def put(at, value):
        data[at:at + len(value)] = value

    put(0, b"\1CD001\1")
    put(8, b"PSP GAME".ljust(32) + b"INVENTED".ljust(32))
    put(80, both("I", SECTORS))
    put(120, both("H", 1) + both("H", 1) + both("H", SECTOR) + both("I", len(path_table("<"))))
    put(140, struct.pack("<I", LITTLE_TABLE))
    put(148, struct.pack(">I", BIG_TABLE))
    put(156, plain_record(ROOT_NAME, ROOT, SECTOR, True))
    put(190, b" " * 623 + LONG_DATE * 4 + b"\1")
    put(1024, b"CD-XA001")
    return bytes(data)


def parameters(title, version):
    return param_sfo.make({
        "BOOTABLE": 1, "CATEGORY": "UG", "DISC_ID": DISC_ID.replace("-", ""), "DISC_NUMBER": 1,
        "DISC_TOTAL": 1, "DISC_VERSION": "1.00", "PARENTAL_LEVEL": 1, "PSP_SYSTEM_VER": version,
        "REGION": 0x8000, "TITLE": title})


def make_image(title, version):
    if not re.fullmatch(r"[0-9]\.[0-9]{2}", version):
        raise DiscError("the version must be as 1.50")
    if not 0 < len(title.encode()) <= TITLE_BYTES:
        raise DiscError(f"the title must have 1 to {TITLE_BYTES} bytes")
    umd_data = f"{DISC_ID}|{0:016}|0001|G".encode().ljust(47) + b"|"
    param = parameters(title, version)
    parts = {
        VOLUME: volume_descriptor(),
        END: b"\xffCD001\1",
        LITTLE_TABLE: path_table("<"),
        BIG_TABLE: path_table(">"),
        ROOT: folder(ROOT, ROOT, record(b"PSP_GAME", GAME, is_folder=True),
                     record(b"UMD_DATA.BIN", UMD_DATA, len(umd_data))),
        GAME: folder(GAME, ROOT, record(b"PARAM.SFO", PARAMETERS, len(param)),
                     record(b"SYSDIR", SYSTEM, is_folder=True)),
        SYSTEM: folder(SYSTEM, GAME, record(b"EBOOT.BIN", PROGRAM)),
        UMD_DATA: umd_data,
        PARAMETERS: param,
    }
    return b"".join(parts.get(at, b"").ljust(SECTOR, b"\0") for at in range(SECTORS))


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path, help="a new file, for example in firmware/")
    parser.add_argument("--title", default="Invented disc")
    parser.add_argument("--system-version", default="1.00", help="the firmware that the disc needs")
    args = parser.parse_args(argv)
    try:
        image = make_image(args.title, args.system_version)
        with args.out.open("xb") as file:
            file.write(image)
    except (DiscError, OSError) as error:
        print(f"invented_disc: {error}", file=sys.stderr)
        return 1
    print(f"wrote {args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
