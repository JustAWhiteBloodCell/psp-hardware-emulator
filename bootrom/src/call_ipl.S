# void hw_call_ipl(uint32_t entry_point)
# The IPL returns directly to the caller, because $ra does not change.
# See docs/hardware/boot-rom.md#8-jump-to-the-ipl
#include "cache.inc"

    .set noreorder
    .text
    .globl hw_call_ipl
hw_call_ipl:
    write_back_data_cache
    invalidate_instruction_cache
    jr      $a0
    nop
