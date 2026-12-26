"""Tests for cases.py. All files here are invented."""

import struct
import subprocess
import tempfile
import unittest
import zlib
from pathlib import Path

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


def run_program():
    """The file of the program on this computer, with an invented CPU."""
    here = Path(__file__).resolve().parent
    with tempfile.TemporaryDirectory() as folder:
        program = Path(folder, "program")
        sources = [here / name for name in ("test_program.c", "record.c", "cases.c",
                                            "../vfpu_record/stream.c")]
        subprocess.run(["cc", "-O2", "-Wall", "-Wextra", "-Werror", "-o", program, *sources],
                       check=True)
        return subprocess.run([program], capture_output=True, check=True).stdout


class ProgramTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.recording = cases.read(run_program())

    def all_cases(self):
        return [(group, case) for group in self.recording.groups for case in group.cases]

    def test_the_file_is_complete(self):
        self.assertTrue(self.recording.is_complete)
        self.assertEqual(self.recording.firmware, 0x01050001)
        names = [group.name for group in self.recording.groups]
        self.assertEqual(len(names), len(set(names)), "each group has its own name")

    def test_the_state_after_a_case_has_only_the_changes_of_the_cpu(self):
        for group, case in self.all_cases():
            expected = list(case.before)
            expected[0] = (expected[0] + 1) % 2**32
            expected[13] = (expected[13] + 1) % 2**32
            if group.kind == VECTOR:
                expected[25] = 7
            self.assertEqual(list(case.after), expected, group.name)

    def test_the_first_state_has_different_registers_and_no_prefix(self):
        [group] = [group for group in self.recording.groups if group.name == "vfpu"]
        before = group.cases[0].before
        unchanged = before[20:36] + before[40:148]
        self.assertEqual(len(set(unchanged)), len(unchanged))
        self.assertEqual(before[36:40], (0x3F800000, 0x40000000, 0x40400000, 0x40800000))
        self.assertEqual(before[148:152], (0xE4, 0xE4, 0, 0))

    def test_the_groups_with_open_questions_are_the_last_ones(self):
        is_open = [group.name.startswith("open-") for group in self.recording.groups]
        self.assertTrue(is_open[-1])
        self.assertEqual(is_open, sorted(is_open))

    def test_no_case_starts_with_a_link_or_an_enabled_exception(self):
        for group, case in self.all_cases():
            self.assertEqual(case.before[6], 0, group.name)
            self.assertEqual(case.before[11] & 0x20F80, 0, group.name)


if __name__ == "__main__":
    unittest.main()
