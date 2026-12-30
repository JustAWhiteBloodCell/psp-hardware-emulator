# Runs the ROM in the simulator of psp-gdb. The devices are RAM. Breakpoints do
# the work of the graphics reset, the NAND DMA and KIRK, which copies only.
# The simulator does not emulate the caches, and it does not know "ctc0".
#
# A breakpoint is an instruction in memory. If the ROM copies code to that
# address later, the copy is damaged. Thus set each breakpoint after the copy.
set confirm off
set pagination off
set $failures = 0

# Set $correct before the call.
define check
    if $correct
        printf "ok   simulator: %s\n", $arg0
    else
        printf "FAIL simulator: %s\n", $arg0
        set $failures = $failures + 1
    end
end

define skip_write
    set $pc = $ra
    continue
end

define run_first_stage
    tbreak start_second_stage
    set $pc = $arg0
    continue
end

target sim --memory-region 0x1FC00000,0x1000 --memory-region 0x00010000,0x4000 --memory-region 0x04000000,0x200000 --memory-region 0x1FD00000,0x1000 --memory-region 0x1FF00000,0x1000 --memory-region 0x1C100000,0x1000 --memory-region 0x1D101000,0x1000 --memory-region 0x1D200000,0x1000 --memory-region 0x1D500000,0x1000 --memory-region 0x1DE00000,0x1000 --memory-region 0x1E240000,0x1000
load

# Test 1: the NMI stop
set {unsigned}0xBC100000 = 1
break stop_forever
run
set $correct = ({unsigned}0xA0013FFC == 0xB0070001)
check "an NMI entry stops with code 1"

# Test 2: a Memory Stick that never answers. It starts at the exception entry point.
set {unsigned}0xBC100000 = 0
set {unsigned}0xA0013FFC = 0
set {unsigned}0xBD101004 = 1
set {unsigned}0xBFF00904 = 0x6DC64A38
set {unsigned}0xBE240004 = 0x10
# The status has the bits for a complete packet and for no answer.
set {unsigned}0xBD200038 = 0x1100
break *0xBFC00010
commands
    silent
    set $pc = $pc + 4
    continue
end
run_first_stage 0xBFC00200

break *hw_write if $a0 == 0x1D500010
commands
    silent
    set {unsigned}0xBD500010 = 0
    skip_write
end
break *hw_write if $a0 == 0x1D101024
commands
    silent
    set $page = {unsigned}0xBD101020 >> 10
    restore build/nand.bin binary 0xBFF00000-$page*512 $page*512 $page*512+512
    set {unsigned}0xBD101024 = 0x300
    skip_write
end
break *hw_write if $a0 == 0x1DE0000C
commands
    silent
    set {unsigned}0xBDE0001C = 1
    skip_write
end
break *hw_write16 if $a0 == 0x1D20003C
commands
    silent
    set {unsigned short}0xBD20003C = 0x4000
    skip_write
end
tbreak *hw_write if $a0 == 0x00013FFC
continue
set $correct = ($sp <= 0x80013000 && $sp > 0x80012000)
check "the second stage uses the correct stack"
set $correct = ($a1 == 0xB0070002)
check "a Memory Stick that does not answer gives code 2"

# Test 3: a full start. The registers are RAM, so they keep the bits of test 2.
set {unsigned}0xBC100050 = 0
set {unsigned}0xBE240004 = 0
run_first_stage 0xBFC00000
tbreak *hw_call_ipl
continue
tbreak *0x04000000
continue
set $correct = ($pc == 0x04000000)
check "the ROM jumps to the IPL"
set $correct = ({unsigned}0x04000004 == 0 && {unsigned}0x0400000C == 0x11111111)
check "the first IPL block is in memory"
set $correct = ({unsigned}0x04000100 == 0x22222222)
check "the second IPL block is in memory"
set $correct = ({unsigned}0xA0013FFC == 0)
check "there is no error code"
set $correct = ({unsigned}0xBC100050 == 0x608E)
check "the clocks are on"
set $correct = ($sp == 0x80013FF0)
check "the IPL gets the stack of the real ROM"
set $correct = ($t9 == 0x04000000)
check "$t9 is the entry point"
set $correct = ($ra > 0x80010000 && $ra < 0x80011000)
check "$ra is in the second stage"
set $correct = ($s7 == 0x22222222)
check "$s7 is the checksum"

# Test 4: the IPL returns. The next block has zeros, so its checksum is incorrect.
# An IPL must keep only $s7.
set $s0 = 0xDEAD
set $s1 = 0xDEAD
set $s2 = 0xDEAD
set $s3 = 0xDEAD
set $sp = 0x80013F00
tbreak *hw_write if $a0 == 0x00013FFC
set $pc = $ra
continue
set $correct = ($a1 == 0xB0070006)
check "the ROM reads the next block if the IPL returns"
printf "simulator tests: %d failures\n", $failures
quit $failures != 0
