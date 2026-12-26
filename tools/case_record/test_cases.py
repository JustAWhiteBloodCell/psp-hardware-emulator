"""Tests for cases.py. All files here are invented."""

import struct
import unittest
import zlib

import cases
from cases import SCALAR, STATE_WORDS, VECTOR, DamagedFile


def group(name=b"add", kind=SCALAR, count=1):
    """The bytes of one group. Each word of its cases has a different value."""
    size = (cases.CODE_WORDS + 2 * STATE_WORDS.get(kind, 0)) * count
    body = struct.pack(f"<16sII{size}I", name, kind, count, *range(size))
    return body + struct.pack("<I", zlib.crc32(body))


def file(*groups, version=1):
    return struct.pack("<8sII", b"PSPCASE\0", version, 0x06060010) + b"".join(groups)


END = group(name=b"END", count=0)


class ReaderTest(unittest.TestCase):
    def test_a_file_has_its_groups_in_sequence(self):
        recording = cases.read(file(group(count=2), group(b"vadd.q", VECTOR), END))
        self.assertTrue(recording.is_complete)
        self.assertEqual(recording.firmware, 0x06060010)
        found = [(g.name, g.kind, len(g.cases)) for g in recording.groups]
        self.assertEqual(found, [("add", SCALAR, 2), ("vadd.q", VECTOR, 1)])

    def test_a_case_has_its_code_and_two_states(self):
        for kind, size in [(SCALAR, 20), (VECTOR, 160)]:
            [found] = cases.read(file(group(kind=kind), END)).groups[0].cases
            self.assertEqual(found.code, tuple(range(8)))
            self.assertEqual(found.before, tuple(range(8, 8 + size)))
            self.assertEqual(found.after, tuple(range(8 + size, 8 + 2 * size)))

    def test_a_file_that_stops_keeps_its_complete_groups(self):
        good = file(group(), group(b"sub"), END)
        for size in (len(good) - 1, len(good) - len(END) - 1):
            recording = cases.read(good[:size])
            self.assertFalse(recording.is_complete)
            self.assertEqual(recording.groups[0].name, "add")

    def test_a_damaged_file_is_an_error(self):
        changed = bytearray(file(group(), END))
        changed[60] ^= 1
        for data, reason in [(changed, "checksum"), (b"PSPCASE\0", "too short"),
                             (file(END, version=2), "this version"),
                             (file(group(kind=2)), "kind 2")]:
            with self.assertRaisesRegex(DamagedFile, reason):
                cases.read(bytes(data))


if __name__ == "__main__":
    unittest.main()
