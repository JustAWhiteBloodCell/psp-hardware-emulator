"""Compares the instruction words of the cases with the disassembler of pspdev."""

import os
import re
import struct
import subprocess
import tempfile
import unittest
from pathlib import Path

import cases
from test_cases import run_program

PSPDEV = Path(os.environ.get("PSPDEV", Path.home() / "pspdev"))
OBJDUMP = PSPDEV / "bin/psp-objdump"
ASSEMBLER = PSPDEV / "bin/psp-as"
# The disassembler uses these names for "ori rt, $0, value", "addiu" and an empty word.
HELPERS = {"nop", "li", "ori", "addiu"}
COMPARISONS = "f un eq ueq olt ult ole ule sf ngle seq ngl lt nge le ngt"
# Without the size at the end of the name: .s, .p, .t or .q
MNEMONICS = {
    "cpu": "addu",
    "fpu": "add",
    "vfpu": "vadd",
    "prefixes": "vpfxs vpfxt vpfxd vmov",
    "shift": "sll srl sra ror",
    "shift-register": "sllv srlv srav rorv",
    "count": "clz clo",
    "reorder": "wsbh wsbw seb seh bitrev",
    "field": "ext ins",
    "compare": "slt sltu max min movz movn",
    "multiply": "mult multu madd maddu msub msubu",
    "divide": "div divu",
    "divide-by-zero": "div divu",
    "branch-zero": "blez bgtz blezl bgtzl bltz bgez bltzl bgezl bltzal bgezal bltzall bgezall",
    "branch-equal": "beq bne beql bnel",
    "jump-register": "jalr subu",
    "add.s": "add",
    "sub.s": "sub",
    "mul.s": "mul",
    "div.s": "div",
    "sqrt.s": "sqrt",
    "sign": "abs mov neg",
    "to-integer": "round.w trunc.w ceil.w floor.w cvt.w",
    "from-integer": "cvt.s.w",
    "compare.s": " ".join(f"c.{name}" for name in COMPARISONS.split()),
    "branch-float": "c.eq bc1f bc1t bc1fl bc1tl",
    "control-float": "cfc1 ctc1 add mov c.eq",
}


def disassemble(words):
    """The text of each instruction. The numbers of the CPU registers have no names."""
    with tempfile.NamedTemporaryFile() as file:
        file.write(struct.pack(f"<{len(words)}I", *words))
        file.flush()
        options = ["-D", "-z", "-b", "binary", "-m", "mips:allegrex", "-EL"]
        command = [OBJDUMP, *options, "-M", "reg-names=numeric", file.name]
        text = subprocess.run(command, capture_output=True, check=True, text=True).stdout
    lines = [line.split("\t") for line in text.splitlines()]
    return [" ".join(parts[2:]) for parts in lines if len(parts) > 2]


def mnemonic(text):
    return re.sub(r"\.[sptq]$", "", text.split()[0])


def refused_registers(texts):
    """The lines that the assembler refuses because the result replaces an operand too early."""
    source = "\n".join([".set noreorder", ".set noat", *texts, ""])
    command = [ASSEMBLER, "-o", os.devnull, "-"]
    errors = subprocess.run(command, input=source, capture_output=True, text=True).stderr
    return [line for line in errors.splitlines() if "conflict" in line or "different" in line]


@unittest.skipUnless(OBJDUMP.exists(), f"{OBJDUMP} is absent")
class InstructionTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.groups = cases.read(run_program()).groups

    def test_each_group_has_all_its_instructions_and_no_others(self):
        for group in self.groups:
            words = [word for case in group.cases for word in case.code]
            names = [mnemonic(text) for text in disassemble(words)]
            self.assertEqual(len(names), len(words))
            expected = set(MNEMONICS.get(group.name, group.name).split())
            with self.subTest(group.name):
                self.assertEqual(set(names) - HELPERS, expected)

    def test_no_case_has_registers_that_the_assembler_refuses(self):
        words = {word for group in self.groups for case in group.cases for word in case.code}
        self.assertEqual(refused_registers(disassemble(sorted(words))), [])

    def test_the_assembler_refuses_an_overlap(self):
        # vcrsp.t C000, C000, C100 and jalr $3, $3
        texts = disassemble([0xF2848000, 0x00601809])
        self.assertEqual(len(refused_registers(texts)), 2)


if __name__ == "__main__":
    unittest.main()
