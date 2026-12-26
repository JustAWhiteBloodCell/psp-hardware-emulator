# The boot ROM jumps here. See docs/own-ipl.md#memory
    .set noreorder

    .section .start, "ax"
    .globl start
start:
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
