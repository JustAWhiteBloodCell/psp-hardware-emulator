#!/usr/bin/env python3
"""Reads a recording of the VFPU. See tools/vfpu_record/README.md#file-format."""
import struct
import sys
import zlib
from dataclasses import dataclass

MAGIC = b"VFPUREC\0"
VERSION = 1
HEADER = struct.Struct("<8sII")
SECTION = struct.Struct("<16s11I")
WORD = 4
MASK = 0xFFFFFFFF
SPREAD, FIXED, RANDOM, CASE = range(4)


class DamagedFile(Exception):
    """The file is not a recording, or its contents changed."""


@dataclass
class Section:
    name: str
    word: int
    kind: int
    base: int
    step: int
    count: int
    inputs: int
    outputs: int
    prefixes: tuple
    condition: int
    cases: memoryview
    values: memoryview

    def operands(self, index):
        """The bits of the operands of one calculation."""
        first = index * self.inputs
        if self.kind == CASE:
            return list(self.cases[first:first + self.inputs])
        return [self.operand(first + lane) for lane in range(self.inputs)]

    def operand(self, number):
        if self.kind == RANDOM:
            return self.base | (mix(number + 1) & self.step)
        value = self.base + number * self.step + (mix(number) & (self.step - 1))
        return bits_of_fraction(value) if self.kind == FIXED else value

    def results(self, index):
        first = index * self.outputs
        return tuple(self.values[first:first + self.outputs])


@dataclass
class Recording:
    version: int
    firmware: int
    sections: list
    is_complete: bool


def mix(value):
    """The last step of MurmurHash3. The console program has the same function."""
    value = (value ^ (value >> 16)) * 0x85EBCA6B & MASK
    value = (value ^ (value >> 13)) * 0xC2B2AE35 & MASK
    return value ^ (value >> 16)


def bits_of_fraction(value):
    """The bits of the number value / 2^23. It is exact below 2."""
    return struct.unpack("<I", struct.pack("<f", value / (1 << 23)))[0]


def read(data):
    """Give the sections. A file that stops too early is not complete."""
    if len(data) < HEADER.size:
        raise DamagedFile("the file is too short")
    magic, version, firmware = HEADER.unpack_from(data)
    if magic != MAGIC or version != VERSION:
        raise DamagedFile("the file is not a recording of this version")
    sections, at = [], HEADER.size
    while (found := read_section(data, at)) is not None:
        section, at = found
        if section.name == "END":
            return Recording(version, firmware, sections, True)
        sections.append(section)
    return Recording(version, firmware, sections, False)


def read_section(data, at):
    """Give the section and the position after it, or None if the file stops."""
    if at + SECTION.size > len(data):
        return None
    name, word, kind, base, step, count, inputs, outputs, *prefixes, condition = (
        SECTION.unpack_from(data, at))
    first = at + SECTION.size
    middle = first + (count * inputs * WORD if kind == CASE else 0)
    end = middle + count * outputs * WORD
    if end + WORD > len(data):
        return None
    view = memoryview(data)
    if zlib.crc32(view[at:end]) != int.from_bytes(data[end:end + WORD], "little"):
        raise DamagedFile(f"the checksum at position {at} is not correct")
    title = name.rstrip(b"\0").decode("ascii", "replace")
    section = Section(
        title, word, kind, base, step, count, inputs, outputs, tuple(prefixes), condition,
        view[first:middle].cast("I"), view[middle:end].cast("I"))
    return section, end + WORD


def main(path):
    with open(path, "rb") as file:
        recording = read(file.read())
    for section in recording.sections:
        print(f"{section.name:16} {section.word:08x} {section.count:8} calculations")
    print(f"firmware {recording.firmware:08x}, {len(recording.sections)} sections")
    print("complete" if recording.is_complete else "NOT COMPLETE")
    return 0 if recording.is_complete else 1


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("usage: recording.py FILE")
    try:
        sys.exit(main(sys.argv[1]))
    except (DamagedFile, OSError) as error:
        sys.exit(f"error: {error}")
