# The boot ROM jumps here. See docs/own-ipl.md#start
    .set noreorder

    .section .start, "ax"
    .globl start
start:
    la      $t0, jump_to_second_start
    li      $t1, 0xBFD00000         # The CPU finds this memory at its reset vector.
    addiu   $t2, $t0, 16
copy_jump:
    lw      $t3, 0($t0)
    addiu   $t0, $t0, 4
    sw      $t3, 0($t1)
    bne     $t0, $t2, copy_jump
    addiu   $t1, $t1, 4
    li      $t0, 0xBC10004C
    lw      $t1, 0($t0)
    ori     $t1, $t1, 2             # The reset of this CPU.
    sw      $t1, 0($t0)
    sync
wait_for_reset:
    b       wait_for_reset
    nop

jump_to_second_start:
    lui     $t0, %hi(second_start)
    addiu   $t0, $t0, %lo(second_start)
    jr      $t0
    nop

second_start:
    li      $t0, 0x60000000         # Kernel mode, no interrupts, COP1 and COP2 on.
    mtc0    $t0, $12
    mtc0    $zero, $13
    sync
    li      $t0, 0xBC100004
    li      $t1, 0xFFFFFFFF
    sw      $t1, 0($t0)
    la      $sp, 0x80013F00
    la      $t0, bss_start
    la      $t1, bss_end
clear_bss:
    beq     $t0, $t1, run
    nop
    sw      $zero, 0($t0)
    b       clear_bss
    addiu   $t0, $t0, 4
run:
    jal     ipl_main
    nop
stop_forever:
    b       stop_forever
    nop

# uint32_t program_call(entry, size of the arguments, arguments, stack)
    .text
    .globl program_call
program_call:
    addiu   $sp, $sp, -16
    sw      $s0, 0($sp)
    sw      $ra, 4($sp)
    move    $s0, $sp
    move    $t9, $a0
    move    $a0, $a1
    move    $a1, $a2
    jalr    $t9
    move    $sp, $a3
    move    $sp, $s0
    lw      $s0, 0($sp)
    lw      $ra, 4($sp)
    jr      $ra
    addiu   $sp, $sp, 16
