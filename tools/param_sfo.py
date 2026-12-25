"""Make a PARAM.SFO file. See docs/formats/invented-disc.md#paramsfo."""
import struct

HEADER = struct.Struct("<4s4I")
ENTRY = struct.Struct("<HHIII")
VERSION = 0x101
TEXT, NUMBER = 0x204, 0x404


def pad(data):
    return data + bytes(-len(data) % 4)


def encode(value):
    if isinstance(value, int):
        return NUMBER, struct.pack("<I", value)
    return TEXT, value.encode() + b"\0"


def make(values):
    entries, names, data = b"", b"", b""
    for name, value in sorted(values.items()):
        kind, raw = encode(value)
        entries += ENTRY.pack(len(names), kind, len(raw), len(pad(raw)), len(data))
        names += name.encode() + b"\0"
        data += pad(raw)
    names_at = HEADER.size + len(entries)
    data_at = names_at + len(pad(names))
    return HEADER.pack(b"\0PSF", VERSION, names_at, data_at, len(values)) + entries + pad(names) + data
