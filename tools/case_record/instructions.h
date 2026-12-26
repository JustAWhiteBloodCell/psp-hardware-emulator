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

/* The VFPU: a register number has the column in the bits 0 and 1, and the matrix in the bits 2 to
 * 4. Bit 5 selects a row or the transposed matrix, and bit 6 the second half. */
#define ONE_LANE 0x0000
#define PAIR 0x0080
#define TRIPLE 0x8000
#define QUAD 0x8080
#define ROW 0x20
#define HALF 0x40
#define VFPU(opcode, size, d, s, t) ((opcode##u) | (size) | (t) << 16 | (s) << 8 | (d))
#define VPFXS(prefix) (0xDC000000 | (prefix))
#define VPFXT(prefix) (0xDD000000 | (prefix))
#define VPFXD(prefix) (0xDE000000 | (prefix))
/* mfvc and mtvc. "control" is 128 or more. */
#define MFVC(rt, control) IMMEDIATE(0x12, rt, 3, control)
#define MTVC(rt, control) IMMEDIATE(0x12, rt, 7, control)
/* "type" is 0 to 3 for bvf, bvt, bvfl and bvtl. */
#define VFPU_BRANCH(type, condition, offset) \
    IMMEDIATE(0x12, (condition) << 2 | (type), 8, offset)
/* A move between the memory at $6 and a column. The opcode is 0x36 for lv.q, 0x3E for sv.q, 0x35
 * for lvl.q and lvr.q, and 0x3D for svl.q and svr.q. "is_right" selects the second one. */
#define VFPU_QUAD(opcode, column, offset, is_right) \
    IMMEDIATE(opcode, column, 6, (offset) | (is_right) << 1)
/* lv.s is 0x32 and sv.s is 0x3A. The number of the register has two parts. */
#define VFPU_WORD(opcode, number, offset) \
    IMMEDIATE(opcode, (number) & 31, 6, (offset) | (number) >> 5)

#endif
