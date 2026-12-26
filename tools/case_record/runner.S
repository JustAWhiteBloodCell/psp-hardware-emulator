/* Puts a state into the registers, runs the code, and reads the state. See record.h.
 * A case can change $2 to $5, $31, HI, LO, $f0 to $f3 and the VFPU. All others stay. */
#include "state.h"

#define AT(place, from) ((place) * 4)(from)
#define COLUMN(matrix, column) (VECTORS + (matrix) * 16 + (column) * 4)

#define BEFORE $16
#define AFTER $17
#define CASE $18
#define KIND $19

    .set noreorder
    .set noat

    .macro one_column access, state, matrix, column
    \access C\matrix\column\()0, (COLUMN(\matrix, \column) * 4)(\state)
    .endm

    .macro each_column access, state
    .irp matrix, 0, 1, 2, 3, 4, 5, 6, 7
    .irp column, 0, 1, 2, 3
    one_column \access, \state, \matrix, \column
    .endr
    .endr
    .endm

    /* The place of the control register in the state, and its number */
    .macro each_prefix macro
    \macro 0, 128
    \macro 1, 129
    \macro 2, 130
    .endm

    .macro each_other_control macro
    \macro 3, 131
    \macro 4, 136
    \macro 5, 137
    \macro 6, 138
    \macro 7, 139
    \macro 8, 140
    \macro 9, 141
    \macro 10, 142
    \macro 11, 143
    .endm

    .macro load_control place, number
    lw $8, AT(CONTROLS + \place, BEFORE)
    mtvc $8, $\number
    .endm

    .macro store_control place, number
    mfvc $8, $\number
    nop
    sw $8, AT(CONTROLS + \place, AFTER)
    .endm

    /* The VFPU needs some time before a different instruction can read its registers. This is not
     * vnop, because an instruction of the VFPU could remove a prefix. */
    .macro pause
    .rept 8
    nop
    .endr
    .endm

    .text
    .globl run_case
    .ent run_case
run_case:
    addiu $sp, $sp, -32
    sw $31, 0($sp)
    sw BEFORE, 4($sp)
    sw AFTER, 8($sp)
    sw CASE, 12($sp)
    sw KIND, 16($sp)
    move BEFORE, $4
    move AFTER, $5
    move CASE, $6
    move KIND, $7

    beqz KIND, load_scalars
    move $6, $8
    each_column lv.q, BEFORE
    each_other_control load_control
    pause

load_scalars:
    lwc1 $f0, AT(FLOATS, BEFORE)
    lwc1 $f1, AT(FLOATS + 1, BEFORE)
    lwc1 $f2, AT(FLOATS + 2, BEFORE)
    lwc1 $f3, AT(FLOATS + 3, BEFORE)
    lw $8, AT(FPU_STATUS, BEFORE)
    ctc1 $8, $31
    lw $8, AT(HI, BEFORE)
    mthi $8
    lw $8, AT(LO, BEFORE)
    mtlo $8
    lw $8, AT(LINK, BEFORE)
    addu $31, CASE, $8
    lw $2, AT(GENERAL, BEFORE)
    lw $3, AT(GENERAL + 1, BEFORE)
    lw $4, AT(GENERAL + 2, BEFORE)
    lw $5, AT(GENERAL + 3, BEFORE)

    /* The prefixes are last: no VFPU instruction is between them and the case. */
    beqz KIND, start_case
    nop
    each_prefix load_control
    pause

start_case:
    lui $24, %hi(end_of_case)
    addiu $24, $24, %lo(end_of_case)
    jr CASE
    nop

end_of_case:
    /* The prefixes are first, before all other VFPU instructions. */
    beqz KIND, store_scalars
    nop
    pause
    each_prefix store_control

store_scalars:
    sw $2, AT(GENERAL, AFTER)
    sw $3, AT(GENERAL + 1, AFTER)
    sw $4, AT(GENERAL + 2, AFTER)
    sw $5, AT(GENERAL + 3, AFTER)
    subu $31, $31, CASE
    sw $31, AT(LINK, AFTER)
    mfhi $8
    sw $8, AT(HI, AFTER)
    mflo $8
    sw $8, AT(LO, AFTER)
    cfc1 $8, $31
    nop
    sw $8, AT(FPU_STATUS, AFTER)
    swc1 $f0, AT(FLOATS, AFTER)
    swc1 $f1, AT(FLOATS + 1, AFTER)
    swc1 $f2, AT(FLOATS + 2, AFTER)
    swc1 $f3, AT(FLOATS + 3, AFTER)
    /* The compiler needs the usual rounding mode. */
    ctc1 $0, $31

    beqz KIND, end_of_state
    nop
    each_other_control store_control
    each_column sv.q, AFTER
    vsync

end_of_state:
    lw $31, 0($sp)
    lw BEFORE, 4($sp)
    lw AFTER, 8($sp)
    lw CASE, 12($sp)
    lw KIND, 16($sp)
    jr $31
    addiu $sp, $sp, 32
    .end run_case
