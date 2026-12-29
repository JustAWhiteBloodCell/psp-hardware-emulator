# A loader that resets the CPU before it starts the program. See docs/rom-dump.md#tests
    .set noreorder
    .globl start
start:
    la      $t0, after_reset
    li      $t1, 0xBFD00000         # The CPU finds this memory at its reset vector.
    addiu   $t2, $t0, 16
copy:
    lw      $t3, 0($t0)
    addiu   $t0, $t0, 4
    sw      $t3, 0($t1)
    bne     $t0, $t2, copy
    addiu   $t1, $t1, 4
    li      $t0, 0xBC10004C
    lw      $t1, 0($t0)
    ori     $t1, $t1, 2
    sw      $t1, 0($t0)
    sync
wait:
    b       wait
    nop
after_reset:
    lui     $t0, 0x840E
    jr      $t0
    nop
    nop
