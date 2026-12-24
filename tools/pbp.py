#!/usr/bin/env python3
"""List, extract, build and verify PBP packages. See docs/formats/pbp.md."""
import argparse
import hashlib
import json
import struct
import sys
from pathlib import Path

MAGIC = b"\0PBP"
HEADER = struct.Struct("<4s9I")
SECTIONS = ("PARAM.SFO", "ICON0.PNG", "ICON1.PMF", "PIC0.PNG",
            "PIC1.PNG", "SND0.AT3", "DATA.PSP", "DATA.PSAR")
INFO = "pbp.json"


class PbpError(Exception):
    pass


def parse(data):
    """Return the version and the (offset, bytes) of each section."""
    if len(data) < HEADER.size:
        raise PbpError("the file is too short for a PBP header")
    magic, version, *offsets = HEADER.unpack_from(data)
    if magic != MAGIC:
        raise PbpError("this is not a PBP package")
    if offsets[0] != HEADER.size:
        raise PbpError("the first section does not follow the header")
    ends = [*offsets[1:], len(data)]
    if any(start > end for start, end in zip(offsets, ends)):
        raise PbpError("the section table is damaged, or the file is truncated")
    return version, [(start, data[start:end]) for start, end in zip(offsets, ends)]


def pack(version, sections):
    offsets, at = [], HEADER.size
    for data in sections:
        offsets.append(at)
        at += len(data)
    return HEADER.pack(MAGIC, version, *offsets) + b"".join(sections)


def list_sections(args):
    version, sections = parse(args.file.read_bytes())
    print(f"version {version:#x}")
    for name, (offset, data) in zip(SECTIONS, sections):
        print(f"{name:<10} {offset:#10x} {len(data):>10}")


def extract(args):
    version, sections = parse(args.file.read_bytes())
    args.folder.mkdir(parents=True)
    for name, (_, data) in zip(SECTIONS, sections):
        if data:
            (args.folder / name).write_bytes(data)
    (args.folder / INFO).write_text(json.dumps({"version": version}) + "\n")


def read_version(folder):
    try:
        version = json.loads((folder / INFO).read_text())["version"]
        struct.pack("<I", version)
        return version
    except (ValueError, KeyError, TypeError, struct.error):
        raise PbpError(f"{INFO} does not contain a correct version") from None


def build(args):
    unknown = {p.name for p in args.folder.iterdir()} - {*SECTIONS, INFO}
    if unknown:
        raise PbpError(f"not a section name: {', '.join(sorted(unknown))}")
    version = read_version(args.folder)
    paths = [args.folder / name for name in SECTIONS]
    data = pack(version, [p.read_bytes() if p.exists() else b"" for p in paths])
    with args.file.open("xb") as out:
        out.write(data)


def verify(args):
    bad = 0
    for path in args.files:
        try:
            data = path.read_bytes()
            parse(data)
            print(f"OK   {path} sha256 {hashlib.sha256(data).hexdigest()}")
        except (PbpError, OSError) as error:
            bad = 1
            print(f"BAD  {path}: {error}")
    return bad


def parser():
    top = argparse.ArgumentParser(description=__doc__)
    commands = top.add_subparsers(required=True)

    def command(name, run, text, *arguments):
        sub = commands.add_parser(name, help=text)
        sub.set_defaults(run=run)
        for argument, count in arguments:
            sub.add_argument(argument, type=Path, nargs=count)

    command("list", list_sections, "show the sections", ("file", None))
    command("extract", extract, "write the sections to a new folder", ("file", None), ("folder", None))
    command("build", build, "make a new package from a folder", ("folder", None), ("file", None))
    command("verify", verify, "examine the structure of packages", ("files", "+"))
    return top


def main(argv):
    args = parser().parse_args(argv)
    try:
        return args.run(args) or 0
    except (PbpError, OSError) as error:
        print(f"pbp: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
