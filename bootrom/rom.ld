/* See docs/hardware/boot-rom.md#memory */
ENTRY(reset_entry)

MEMORY {
    rom        (rx)  : ORIGIN = 0xBFC00000, LENGTH = 4K
    scratchpad (rwx) : ORIGIN = 0x80010000, LENGTH = 16K
}

/* The last 4 KiB are for the stack of the IPL and the error code. */
stack_start = ORIGIN(scratchpad) + LENGTH(scratchpad) - 4K;

SECTIONS {
    .first_stage ORIGIN(rom) : {
        KEEP(*(.reset))
        . = 0x200;
        KEEP(*(.exception))
    } >rom

    .second_stage : ALIGN(4) {
        second_stage_start = .;
        *(.text .text.* .rodata .rodata.* .data .data.*)
        . = ALIGN(4);
        second_stage_end = .;
    } >scratchpad AT>rom

    second_stage_rom_start = LOADADDR(.second_stage);
    second_stage_uncached_start = second_stage_start + 0x20000000;
    second_stage_uncached_end = second_stage_end + 0x20000000;

    .version ORIGIN(rom) + 0xFFC : { KEEP(*(.version)) } >rom

    .bss : { *(.sbss .sbss.* .bss .bss.* COMMON) } >scratchpad
    ASSERT(SIZEOF(.bss) == 0, "The first stage does not clear .bss")

    /DISCARD/ : { *(.pdr .comment .gnu.attributes .reginfo .MIPS.abiflags .eh_frame .note*) }
}
