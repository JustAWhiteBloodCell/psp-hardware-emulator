# Runs from the ROM. See docs/hardware/boot-rom.md#1-start
#include "cache.inc"
#include "errors.h"
#include "registers.h"

#define VERSION_WORD 0x20040420

    .set noreorder

    .section .reset, "ax"
    .globl reset_entry
reset_entry:
    li      $t0, UNCACHED + NMI_ENABLE
    lw      $t1, 0($t0)
    bnez    $t1, stop_after_nmi
    nop
    ctc0    $zero, $9
    invalidate_instruction_cache
    invalidate_data_cache

    la      $t0, second_stage_rom_start
    la      $t1, second_stage_uncached_start
    la      $t2, second_stage_uncached_end
copy_second_stage:
    lw      $t3, 0($t0)
    sw      $t3, 0($t1)
    addiu   $t1, $t1, 4
    bne     $t1, $t2, copy_second_stage
    addiu   $t0, $t0, 4
    sync

start_second_stage:
    la      $sp, stack_start
    la      $t0, second_stage
    jr      $t0
    nop

stop_after_nmi:
    li      $t0, UNCACHED + ERROR_CODE_ADDRESS
    li      $t1, ERROR_NMI_ENTRY
    sw      $t1, 0($t0)
    sync
stop_forever:
    b       stop_forever
    nop

    .section .exception, "ax"
    b       reset_entry
    nop

    .section .version, "a"
    .word   VERSION_WORD
