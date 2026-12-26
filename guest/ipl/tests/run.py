#!/usr/bin/env python3
"""Start our own IPL in the emulator, with our boot ROM and invented keys, modules and files.

See docs/own-ipl.md#tests.
"""
import struct
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
BUILD = HERE.parent / "build"
sys.path.insert(0, str(REPO / "tools"))
import ipl_blocks
import ipl_image
import nand_image
import test_decrypt_psp as invented

# The invented kernel needs 6 million steps. A test fails if its last line is absent.
STEPS = 8_000_000
# A frame has 3.7 million steps. The kernel sleeps before frame 4.
SLEEP_STEPS, WAKE_UP = 26_000_000, ("--press", "power", "4", "5")
LOAD = 0x84000000
CONFIG, SYSMEM, LOADCORE = "kd/pspbtcnf.txt", "kd/sysmem.prx", "kd/loadcore.prx"
THIRD, USER = "kd/third.prx", "vsh/module/a_user_module.prx"
TEXT = (b"# a comment\r\n\n/kd/sysmem.prx\n/kd/loadcore.prx \n  /kd/third.prx\t# more\n"
        b"%/vsh/module/a_user_module.prx\n%%/vsh/module/last.prx")
PROGRAMS = {THIRD: bytes((at * 13 + at // 256) % 256 for at in range(20_005)),
            USER: b"user" * 11, "vsh/module/last.prx": b"last"}
KINDS = {THIRD: 0, USER: 1, "vsh/module/last.prx": 3}


def sum_of(data):
    total = 0
    for byte in data:
        total = (total * 31 + byte) & 0xFFFFFFFF
    return total


def start(image, steps=STEPS, *options):
    """Give the lines of the debug text."""
    with tempfile.TemporaryDirectory(dir=BUILD) as folder:
        nand, keys = Path(folder) / "nand.bin", Path(folder) / "keys.txt"
        keys.write_text(ipl_blocks.key_file() + f"kirk7-21 = {invented.SLOT.hex()}\n")
        nand.write_bytes(image)
        command = [PROGRAM, "--boot", REPO / "bootrom/build/bootrom.bin", nand,
                   keys, str(steps), *options]
        result = subprocess.run(command, capture_output=True, text=True, check=False)
    if result.returncode:
        raise AssertionError(result.stdout + result.stderr)
    return result.stdout.splitlines()


def make_files():
    """An invented flash0. sysmem and loadcore are the programs in tests/kernel."""
    programs = {SYSMEM: (BUILD / "sysmem.prx").read_bytes(),
                LOADCORE: (BUILD / "loadcore.prx").read_bytes(), **PROGRAMS}
    return {CONFIG: TEXT} | {name: invented.make_module(data) for name, data in programs.items()}


def start_files(files, has_table=True, *options):
    tables = ipl_blocks.make_tables(invented.KEYS, [invented.TAG]) if has_table else b""
    blocks = ipl_blocks.make_blocks((BUILD / "ipl.bin").read_bytes(), LOAD, LOAD, tables)
    return start(nand_image.make_image(blocks, files), *options)


def describe(name, base):
    """The numbers of the module for the line of loadcore, from the ELF file."""
    elf = (BUILD / name).read_bytes()
    entry, segments, sections = struct.unpack_from("<3I", elf, 0x18)
    count, _, section_count = struct.unpack_from("<3H", elf, 0x2C)
    sizes = [0, 0, 0]
    for at in range(sections, sections + 40 * section_count, 40):
        kind, flags, _, _, size = struct.unpack_from("<5I", elf, at + 4)
        if flags & 2:
            sizes[2 if kind == 8 else flags & 1] += size
    parts = [struct.unpack_from("<5I", elf, segments + 32 * at) for at in range(count)]
    places = [base + part[2] for part in parts] + [0]
    in_file = [part[4] for part in parts] + [0]
    return [base, base + entry, *sizes, 0x1007, count, *places[:2], *in_file[:2]]


def words(*numbers):
    return " ".join(f"{number:08x}" for number in numbers)


class StartTest(unittest.TestCase):
    def test_the_ipl_starts_the_hardware(self):
        lines = start(ipl_image.make_image((BUILD / "ipl.blocks").read_bytes()))
        self.assertEqual(lines[0], "own IPL")
        self.assertRegex(lines[1], "^syscon: version (?!0{8})[0-9a-f]{8}$")
        self.assertEqual(lines[2:4], ["core voltage: NOT SET, see docs/own-ipl.md#power",
                                      "main memory: ok"])
        self.assertEqual(lines[4:6], ["logical blocks: 00000000", "flash0: ERROR"])

    def test_an_absent_file_is_visible(self):
        files = make_files()
        del files[THIRD]
        self.assertIn(f"{THIRD}: ERROR, cannot read this file", start_files(files))

    def test_an_unknown_line_is_visible(self):
        lines = start_files(make_files() | {CONFIG: b"/kd/sysmem.prx\n!k 4\n"})
        self.assertIn(f"{CONFIG}: ERROR, unknown line or too many files", lines)

    def test_a_list_with_more_than_1_mb_is_an_error(self):
        lines = start_files(make_files() | {CONFIG: TEXT + b"\n#" + b"x" * (1 << 20)})
        self.assertIn(f"{CONFIG}: ERROR, cannot read this file", lines)


class ModuleTest(unittest.TestCase):
    def test_an_absent_table_is_a_clear_error(self):
        lines = start_files(make_files(), has_table=False)
        self.assertIn(f"{SYSMEM}: NO TABLE for this tag. See docs/own-ipl.md#tables", lines)

    def test_a_change_of_the_module_is_an_error(self):
        for place, error in ((0x10, "in the header"), (-1, "in the data")):
            module = bytearray(make_files()[SYSMEM])
            module[place] ^= 1
            lines = start_files(make_files() | {SYSMEM: bytes(module)})
            self.assertIn(f"{SYSMEM}: ERROR {error}", lines)

    def test_a_program_with_an_unknown_form_is_an_error(self):
        lines = start_files(make_files() | {SYSMEM: invented.make_module(b"no ELF" * 40)})
        self.assertIn(f"{SYSMEM}: ERROR, this program has an unknown form", lines)


class KernelTest(unittest.TestCase):
    """See docs/hardware/ipl-handover.md."""

    @classmethod
    def setUpClass(cls):
        cls.files = make_files()
        cls.lines = start_files(cls.files)

    def test_sysmem_gets_the_memory_areas(self):
        self.assertIn("sysmem: size 00000004, data 5a5a1234, zero ok", self.lines)
        size = len(self.files[LOADCORE])
        self.assertIn("memory: " + words(
            0x88000000, 0x02000000, 0x88000000, 0x300000, 0x88300000, 0x100000, 0x08400000,
            0x400000, 0x08800000, 0x01800000, 0, 0, 3, 6, 0, 0, 0, 0, size), self.lines)
        self.assertIn("P", self.lines)

    def test_loadcore_gets_the_descriptions(self):
        self.assertIn("loadcore: size 00000008, stack 88300000, imports ok", self.lines)
        first, second = describe("sysmem.prx", 0x88000000), describe("loadcore.prx", 0x88012300)
        self.assertIn("first: invented_sysmem " + words(*first), self.lines)
        self.assertIn("second: invented_loadcore " + words(*second), self.lines)

    def test_loadcore_gets_the_list_of_the_files(self):
        everything, unknown = [0] * 7, 0xFFFFFFFF
        self.assertIn("setup: " + words(0x88000000, 0x02000000, 2, 5, 0, 0, 0, 0, unknown,
                                        unknown, *everything[:5]), self.lines)
        for name in PROGRAMS:
            data = self.files[name]
            self.assertIn(f"file: {name} kind {KINDS[name]:08x} size {len(data):08x}"
                          f" sum {sum_of(data):08x}", self.lines)

    def test_loadcore_can_decrypt_the_files(self):
        for name, data in PROGRAMS.items():
            self.assertIn(f"program: {name} kind {KINDS[name]:08x} size {len(data):08x}"
                          f" sum {sum_of(data):08x}", self.lines)
        self.assertIn("loadcore: end", self.lines)

    def test_the_configuration_file_can_be_a_module(self):
        lines = start_files(self.files | {CONFIG: invented.make_module(TEXT)})
        self.assertEqual(lines[:-1], self.lines[:-1])


class SleepTest(unittest.TestCase):
    """See docs/hardware/wake-up-1.50.md. An invented kernel sleeps, and the power switch ends it."""

    def lines(self, kernel):
        files = make_files() | {SYSMEM: invented.make_module((BUILD / kernel).read_bytes())}
        lines = start_files(files, True, SLEEP_STEPS, *WAKE_UP)
        self.assertIn("kernel: sleep", lines)
        self.assertEqual(lines.count("own IPL"), 2, lines)
        # The second start must not continue as a cold start.
        self.assertEqual(lines.count("main memory: ok"), 1, lines)
        return lines

    def test_the_kernel_continues_after_a_sleep(self):
        lines = self.lines("sleeper.prx")
        self.assertIn("kernel: awake, return 89123460, memory ok", lines)
        values = next(line for line in lines if line.startswith("values:")).split()[1:]
        self.assertEqual([values[0], values[1], values[2]], ["00000054", "00000080", "000000ff"])
        self.assertEqual(lines[lines.index("PLL index: 00000003") + 1], "kernel: end")

    def test_a_wrong_hidden_address_stops(self):
        lines = self.lines("sleeper_wrong.prx")
        self.assertIn("wake-up: ERROR, the data of the sleep is not correct", lines)
        self.assertFalse([line for line in lines if line.startswith("kernel: awake")])


if __name__ == "__main__":
    PROGRAM = Path(sys.argv.pop(1)).resolve()
    unittest.main()
