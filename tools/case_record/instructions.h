/* Makes instruction words. test_instructions.py compares them with the disassembler of pspdev. */
#ifndef INSTRUCTIONS_H
#define INSTRUCTIONS_H

/* The CPU: numbers of registers, and offsets of branches in words */
#define SPECIAL(function, rd, rs, rt, shift) \
    ((rs) << 21 | (rt) << 16 | (rd) << 11 | (shift) << 6 | (function))
#define SPECIAL3(function, rt, rs, rd, shift) (0x7C000000 | SPECIAL(function, rd, rs, rt, shift))
#define IMMEDIATE(opcode, rt, rs, value) \
    ((opcode##u) << 26 | (rs) << 21 | (rt) << 16 | ((value) & 0xFFFF))
#define NOP 0
#define ORI(rt, rs, value) IMMEDIATE(0x0D, rt, rs, value)
#define ADDIU(rt, rs, value) IMMEDIATE(0x09, rt, rs, value)
/* A branch that compares one register with 0 */
#define COMPARE_ZERO(code, rs, offset) IMMEDIATE(0x01, code, rs, offset)

#endif
