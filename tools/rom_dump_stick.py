#!/usr/bin/env python3
"""Add the dump program for the boot ROM to a Memory Stick, and read its dump. See docs/rom-dump.md."""
import argparse
import os
import re
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fw_inventory import default_root

SECTOR = 512
PROGRAM_FILE = Path(__file__).resolve().parents[1] / "guest/rom-dump/ipl.bin"
# See docs/rom-dump.md#form-of-the-program
PROGRAM_ADDRESS, PROGRAM_SIZE = 0x040E0000, 0x3000
JUMP = 2 << 26
# See docs/rom-dump.md#form-of-the-dump
MAGIC = b"PSP ROM DUMP 2\0\0"
HEADER = struct.Struct("<16s4I")
DATA_SIZE = 256
INCOMPLETE, COMPLETE = 0, 1
# The numbers of the LEDs. See docs/rom-dump.md#leds
ERRORS = {1: "the two reads of the boot ROM are different", 4: "the stick refused a sector",
          5: "the stick gave different data after a write",
          6: "the boot ROM is not visible after this loader"}
ROM_SIZE, VERSION_WORD = 0x1000, 0xFFC
SECTORS = 1 + 2 * ROM_SIZE // DATA_SIZE
# See docs/rom-dump.md#list-of-the-loader
CONFIG, OURS = "TM/config.txt", "TM/ROMDUMP"
CONFIG_SIZE = 1024
LINE = re.compile(r'\s*([A-Z+]+)\s*=\s*"[^"]*"\s*;\s*')
NAMES = {"RTRIGGER": "R", "LTRIGGER": "L"}
KEYS = ("R", "SQUARE", "TRIANGLE", "CIRCLE", "CROSS", "START")


class DumpError(Exception):
    pass


def make_form(program):
    """The loader starts at offset 0 or at the jump at the end."""
    if not program or len(program) % 4 or len(program) > PROGRAM_SIZE:
        raise DumpError("the size of the program is not correct")
    return program.ljust(PROGRAM_SIZE, b"\0") + struct.pack("<II", JUMP | PROGRAM_ADDRESS >> 2, 0)


def seal(position, run, state=INCOMPLETE, error=0, data=b""):
    """A sector with the sum of its words at the end."""
    sector = (HEADER.pack(MAGIC, position, run, state, error) + data).ljust(SECTOR - 4, b"\0")
    return sector + struct.pack("<I", sum_of(sector))


def sum_of(data):
    return sum(struct.unpack(f"<{len(data) // 4}I", data)) & 0xFFFFFFFF


def make_dump(run, state, copies, error=0):
    parts = [copies[at:at + DATA_SIZE] for at in range(0, len(copies), DATA_SIZE)]
    return seal(0, run, state, error) + b"".join(
        seal(position, run, data=part) for position, part in enumerate(parts, 1))


def empty_dump():
    return make_dump(0, INCOMPLETE, bytes(2 * ROM_SIZE))


def unseal(sector, position):
    """Give the number of the run, the state, the error and the data."""
    _, _, run, state, error = HEADER.unpack_from(sector)
    data = sector[HEADER.size:HEADER.size + DATA_SIZE]
    if sector != seal(position, run, state, error, data):
        raise DumpError(f"sector {position} of the dump is damaged")
    return run, state, error, data


def read_sectors(data):
    """Give the boot ROM and the number of the run."""
    if len(data) != SECTORS * SECTOR:
        raise DumpError("the size of the dump is not correct")
    run, state, error, _ = unseal(data[:SECTOR], 0)
    if run == 0:
        raise DumpError("the program did not write to this file yet")
    if state != COMPLETE:
        reason = (f"Error {error}: {ERRORS.get(error, 'unknown')}" if error
                  else "The program stopped while it wrote the copies")
        raise DumpError(f"run {run} is not complete. {reason}")
    parts = [unseal(data[at * SECTOR:(at + 1) * SECTOR], at) for at in range(1, SECTORS)]
    if any(part[0] != run for part in parts):
        raise DumpError("the sectors are from different runs")
    copies = b"".join(part[3] for part in parts)
    if copies[:ROM_SIZE] != copies[ROM_SIZE:]:
        raise DumpError("the two copies are different")
    return copies[:ROM_SIZE], run


def warnings(rom):
    """These do not show a value of the dump."""
    if len(set(rom)) < 16:
        yield "almost all bytes are equal, so this is probably not a boot ROM"
    if rom[VERSION_WORD + 3] & 0x80:
        yield "bit 31 of the version word is 1. A correct boot ROM has 0"


def buttons_of(config):
    """Give the buttons of each line."""
    lines = [line for line in config.decode("ascii", "replace").splitlines() if line.strip()]
    found = [LINE.fullmatch(line) for line in lines]
    if not lines or None in found:
        raise DumpError(f"{CONFIG} has an unknown form")
    return [{NAMES.get(name, name) for name in match[1].split("+")} for match in found]


def new_config(config, key):
    """The loader uses the first line that agrees, so our line must be able to win."""
    if any(buttons <= {key, "NOTHING"} for buttons in buttons_of(config)):
        raise DumpError(f"a line of {CONFIG} already uses the button {key}, or no button")
    end = b"\r\n" if b"\r\n" in config else b"\n"
    before = b"" if config.endswith(b"\n") else end
    new = config + before + f'{key} = "/{OURS}/ipl.bin";'.encode() + end
    if len(new) >= CONFIG_SIZE:
        raise DumpError(f"{CONFIG} is too long for the loader")
    return new


def write_file(path, data):
    with path.open("wb") as file:
        file.write(data)
        file.flush()
        os.fsync(file.fileno())
    if path.read_bytes() != data:
        raise DumpError(f"{path} has different data after the write")


def add(stick, key, ask=input):
    config, ours = stick / CONFIG, stick / OURS
    if not config.is_file():
        raise DumpError(f"{stick} has no {CONFIG}, so this loader is not on it")
    if ours.exists():
        raise DumpError(f"{ours} is already there")
    old = config.read_bytes()
    new = new_config(old, key)
    files = {"ipl.bin": PROGRAM_FILE.read_bytes(), "dump.bin": empty_dump(), "config.old": old}
    print(f"The stick: {stick}\nNew files:")
    for name, data in files.items():
        print(f"  {OURS}/{name}, {len(data)} bytes")
    print(f"{CONFIG} now:\n{old.decode('ascii')}\n{CONFIG} after the change:\n{new.decode('ascii')}")
    if ask("All other files stay. To continue, write ADD: ").strip() != "ADD":
        raise DumpError("no confirmation. The stick did not change")
    ours.mkdir()
    for name, data in files.items():
        write_file(ours / name, data)
    # The list is last, so it never points to an absent file.
    write_file(config, new)


def read_dump(stick, out):
    root = default_root().resolve()
    if not out.resolve().is_relative_to(root):
        raise DumpError(f"the output must be in {root}")
    rom, run = read_sectors((stick / OURS / "dump.bin").read_bytes())
    out.parent.mkdir(parents=True, exist_ok=True)
    with out.open("xb") as file:
        file.write(rom)
    return rom, run


def make_parser():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    start = commands.add_parser("add", help="add the program to a stick, after a confirmation")
    start.add_argument("stick", type=Path, help="the folder where the computer shows the stick")
    start.add_argument("--key", choices=KEYS, default="R", help="the default is R")
    read = commands.add_parser("read", help="read the dump. This does not change the stick")
    read.add_argument("stick", type=Path, help="the folder where the computer shows the stick")
    read.add_argument("out", type=Path, help="a new file in the firmware folder")
    form = commands.add_parser("form", help="make the file for the loader from the plain program")
    form.add_argument("program", type=Path)
    form.add_argument("out", type=Path)
    return parser


def run(args):
    if args.command == "add":
        add(args.stick, args.key)
        print("the stick is ready. Unmount it before you remove it")
    elif args.command == "form":
        args.out.write_bytes(make_form(args.program.read_bytes()))
    else:
        rom, number = read_dump(args.stick, args.out)
        for text in warnings(rom):
            print(f"WARNING: {text}")
        print(f"wrote {args.out} from run {number}. The two copies are equal")


def main(argv):
    try:
        run(make_parser().parse_args(argv))
    except (DumpError, OSError) as error:
        print(f"rom_dump_stick: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
