#!/usr/bin/env python3
"""Reads a recording of cases. See tools/case_record/README.md#file-format."""
import struct
import sys
import zlib
from dataclasses import dataclass

START = struct.Struct("<8sII")
GROUP = struct.Struct("<16sII")
MAGIC, VERSION = b"PSPCASE\0", 1
WORD, CODE_WORDS = 4, 8
SCALAR, VECTOR = range(2)
STATE_WORDS = {SCALAR: 20, VECTOR: 160}


class DamagedFile(Exception):
    """The file is not a recording of cases, or its contents changed."""


@dataclass
class Case:
    code: tuple
    before: tuple
    after: tuple


@dataclass
class Group:
    name: str
    kind: int
    cases: list


@dataclass
class Recording:
    firmware: int
    groups: list
    is_complete: bool


def read(data):
    """Give the groups. A file that stops too early is not complete."""
    if len(data) < START.size:
        raise DamagedFile("the file is too short")
    magic, version, firmware = START.unpack_from(data)
    if (magic, version) != (MAGIC, VERSION):
        raise DamagedFile("the file is not a recording of this version")
    groups, at = [], START.size
    while (found := read_group(data, at)) is not None:
        group, at = found
        if group.name == "END":
            return Recording(firmware, groups, True)
        groups.append(group)
    return Recording(firmware, groups, False)


def read_group(data, at):
    """Give the group and the position after it, or None if the file stops."""
    if at + GROUP.size > len(data):
        return None
    name, kind, count = GROUP.unpack_from(data, at)
    if kind not in STATE_WORDS:
        raise DamagedFile(f"the kind {kind} at position {at} is unknown")
    size = CODE_WORDS + 2 * STATE_WORDS[kind]
    first = at + GROUP.size
    end = first + count * size * WORD
    if end + WORD > len(data):
        return None
    if zlib.crc32(data[at:end]) != int.from_bytes(data[end:end + WORD], "little"):
        raise DamagedFile(f"the checksum at position {at} is not correct")
    words = struct.unpack(f"<{count * size}I", data[first:end])
    cases = [split(words[start:start + size], kind) for start in range(0, len(words), size)]
    return Group(name.rstrip(b"\0").decode("ascii", "replace"), kind, cases), end + WORD


def split(words, kind):
    after = CODE_WORDS + STATE_WORDS[kind]
    return Case(words[:CODE_WORDS], words[CODE_WORDS:after], words[after:])


def main(path):
    with open(path, "rb") as file:
        recording = read(file.read())
    for group in recording.groups:
        print(f"{group.name:16} {len(group.cases):5} cases")
    print(f"firmware {recording.firmware:08x}, {len(recording.groups)} groups")
    print("complete" if recording.is_complete else "NOT COMPLETE")
    return 0 if recording.is_complete else 1


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("usage: cases.py FILE")
    try:
        sys.exit(main(sys.argv[1]))
    except (DamagedFile, OSError) as error:
        sys.exit(f"error: {error}")
