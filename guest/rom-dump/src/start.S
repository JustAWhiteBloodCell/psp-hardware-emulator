# The loader jumps here. This part runs at each address. See docs/rom-dump.md#start
    .set noreorder

    .section .start, "ax"
    .globl start
start:
    mfc0    $t0, $12
    srl     $t0, $t0, 1             # No interrupts.
    sll     $t0, $t0, 1
    mtc0    $t0, $12
    li      $t0, 0x80000000
    li      $t1, 0x80004000
empty_caches:
    cache   0x14, 0($t0)
    cache   0x04, 0($t0)
    addiu   $t0, $t0, 64
    bne     $t0, $t1, empty_caches
    nop
    sync
    bal     find_address
    nop
find_address:
    addiu   $t0, $ra, start - find_address
    la      $t1, start
    li      $t2, 0x1FFFFFFF
    and     $t0, $t0, $t2
    and     $t1, $t1, $t2
    beq     $t0, $t1, clear
    li      $t2, 0xA0000000
    or      $t0, $t0, $t2           # Without the cache.
    or      $t1, $t1, $t2
    la      $t3, program_size
    addu    $t3, $t3, $t1
copy:
    lw      $t4, 0($t0)
    addiu   $t0, $t0, 4
    sw      $t4, 0($t1)
    addiu   $t1, $t1, 4
    bne     $t1, $t3, copy
    nop
    sync
clear:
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
    la      $t9, dump_main
    jr      $t9
    nop
