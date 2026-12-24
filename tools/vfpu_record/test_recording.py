"""Tests for recording.py. All files here are invented."""

import struct
import subprocess
import tempfile
import unittest
import zlib
from pathlib import Path

import recording
from recording import DamagedFile

SPREAD, FIXED, RANDOM, CASE = range(4)


def section(name=b"vsqrt.s", kind=SPREAD, base=0, step=1, results=(7,), **fields):
    """The bytes of one section, as the console program writes them."""
    outputs = fields.get("outputs", 1)
    words = [
        fields.get("word", 0xD0160002), kind, base, step,
        len(results) // outputs, fields.get("inputs", 1), outputs,
        0xE4, 0xE4, 0, 0,
    ]
    body = struct.pack("<16s11I", name, *words)
    cases = fields.get("cases", ())
    body += struct.pack(f"<{len(cases)}I", *cases)
    body += struct.pack(f"<{len(results)}I", *results)
    return body + struct.pack("<I", zlib.crc32(body))


def file(*sections, version=1):
    header = struct.pack("<8sII", b"VFPUREC\0", version, 0x01050001)
    return header + b"".join(sections)


END = section(name=b"END", results=())


def operands(**fields):
    count = fields.pop("count", 4) * fields.get("outputs", 1)
    data = file(section(results=[0] * count, **fields), END)
    [first] = recording.read(data).sections
    return [first.operands(index) for index in range(first.count)]


class OperandTest(unittest.TestCase):
    def test_mix_gives_the_values_of_murmurhash3(self):
        self.assertEqual(recording.mix(0), 0)
        self.assertEqual(recording.mix(1), 0x514E28B7)
        self.assertEqual(recording.mix(2), 0x30F4C306)

    def test_a_dense_section_uses_each_operand(self):
        result = operands(base=0x3F800000, step=1)
        self.assertEqual(result, [[0x3F800000 + i] for i in range(4)])

    def test_a_spread_section_has_one_operand_in_each_step(self):
        result = operands(base=0x3F800000, step=16)
        expected = [0x3F800000, 0x3F800010 + 0x7, 0x3F800020 + 0x6]
        self.assertEqual([x for [x] in result[:3]], expected)

    def test_a_fixed_section_counts_in_parts_of_2_to_the_23(self):
        result = operands(kind=FIXED, base=1 << 22, step=1, count=2)
        self.assertEqual(result, [[0x3F000000], [0x3F000002]])
        self.assertEqual(operands(kind=FIXED, base=0, step=1, count=2)[0], [0])

    def test_a_random_section_changes_only_the_bits_of_the_mask(self):
        result = operands(kind=RANDOM, base=0x3F800000, step=0xFF, inputs=2, count=1)
        self.assertEqual(result, [[0x3F8000B7, 0x3F800006]])


    def test_a_section_of_cases_contains_its_operands(self):
        data = file(section(kind=CASE, inputs=2, cases=(5, 6, 7, 8), results=(1, 2)), END)
        [first] = recording.read(data).sections
        self.assertEqual([first.operands(0), first.operands(1)], [[5, 6], [7, 8]])
        self.assertEqual([first.results(0), first.results(1)], [(1,), (2,)])


class FileTest(unittest.TestCase):
    def test_the_header_gives_the_versions(self):
        found = recording.read(file(END))
        self.assertEqual(found.version, 1)
        self.assertEqual(found.firmware, 0x01050001)

    def test_a_section_has_a_name_and_results(self):
        data = file(section(results=(1, 2, 3, 4), outputs=2), END)
        [first] = recording.read(data).sections
        self.assertEqual(first.name, "vsqrt.s")
        self.assertEqual([first.results(0), first.results(1)], [(1, 2), (3, 4)])

    def test_a_changed_byte_is_an_error(self):
        data = bytearray(file(section(results=range(8)), END))
        data[90] ^= 1
        with self.assertRaisesRegex(DamagedFile, "checksum"):
            recording.read(bytes(data))

    def test_a_file_without_the_end_is_not_complete(self):
        data = file(section())
        self.assertFalse(recording.read(data).is_complete)
        self.assertTrue(recording.read(data + END).is_complete)

    def test_a_section_that_is_too_short_is_not_complete(self):
        data = file(section(), section(results=range(8)))
        found = recording.read(data[:-4])
        self.assertEqual(len(found.sections), 1)
        self.assertFalse(found.is_complete)

    def test_an_unknown_file_or_version_is_an_error(self):
        for data in [b"", b"\x7fELF" * 8, file(END, version=2)]:
            with self.assertRaises(DamagedFile):
                recording.read(data)


class ProgramTest(unittest.TestCase):
    """The program on this computer. Each result is a copy of an operand."""

    @classmethod
    def setUpClass(cls):
        here = Path(__file__).resolve().parent
        with tempfile.TemporaryDirectory() as folder:
            program = Path(folder, "copy_operands")
            sources = [here / "test_copy_operands.c", here / "record.c"]
            subprocess.run(["cc", "-O2", "-Wall", "-Werror", "-o", program, *sources], check=True)
            cls.data = subprocess.run([program], check=True, capture_output=True).stdout
        cls.recording = recording.read(cls.data)

    def test_the_file_is_complete(self):
        self.assertTrue(self.recording.is_complete)
        self.assertEqual(self.recording.firmware, 0x01050001)

    def test_the_program_and_the_reader_use_the_same_operands(self):
        for section in self.recording.sections:
            used = min(section.inputs, section.outputs)
            for index in range(0, section.count, max(1, section.count // 500)):
                expected = tuple(section.operands(index)[:used])
                self.assertEqual(section.results(index)[:used], expected, section.name)

    def test_the_file_is_smaller_than_the_limit_of_the_page(self):
        self.assertLess(len(self.data), 33_000_000)


if __name__ == "__main__":
    unittest.main()
