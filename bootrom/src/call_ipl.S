# uint32_t hw_call_ipl(uint32_t entry_point, uint32_t checksum)
# If the IPL returns, only $s7 must have its old value. Thus the function
# keeps the registers of the caller on its own stack.
# See docs/hardware/boot-rom.md#8-jump-to-the-ipl
#include "cache.inc"

#define IPL_STACK 0x80013FF0
#define FRAME_SIZE 48

.macro for_each_kept_register instruction
    \instruction    $s0, 0($sp)
    \instruction    $s1, 4($sp)
    \instruction    $s2, 8($sp)
    \instruction    $s3, 12($sp)
    \instruction    $s4, 16($sp)
    \instruction    $s5, 20($sp)
    \instruction    $s6, 24($sp)
    \instruction    $s7, 28($sp)
    \instruction    $fp, 32($sp)
    \instruction    $ra, 36($sp)
.endm

    .set noreorder
    .text
    .globl hw_call_ipl
hw_call_ipl:
    addiu   $sp, $sp, -FRAME_SIZE
    for_each_kept_register sw
    la      $t0, kept_stack
    sw      $sp, 0($t0)
    move    $t9, $a0
    move    $s7, $a1
    write_back_data_cache
    invalidate_instruction_cache
    li      $sp, IPL_STACK
    jalr    $t9
    nop

    la      $t0, kept_stack
    lw      $sp, 0($t0)
    move    $v0, $s7
    for_each_kept_register lw
    jr      $ra
    addiu   $sp, $sp, FRAME_SIZE

kept_stack:
    .word   0
