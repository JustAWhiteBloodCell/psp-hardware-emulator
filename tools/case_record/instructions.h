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

/* The FPU: numbers of registers. "type" is 0 to 3 for bc1f, bc1t, bc1fl and bc1tl. */
#define SINGLE_FLOAT(function, fd, fs, ft) \
    (0x46000000 | (ft) << 16 | (fs) << 11 | (fd) << 6 | (function))
#define CVT_S_W(fd, fs) (0x46800020 | (fs) << 11 | (fd) << 6)
#define FLOAT_BRANCH(type, offset) IMMEDIATE(0x11, type, 8, offset)
#define CFC1(rt, control) IMMEDIATE(0x11, rt, 2, (control) << 11)
#define CTC1(rt, control) IMMEDIATE(0x11, rt, 6, (control) << 11)

#endif
