/* See docs/rom-dump.md#memory */
ENTRY(start)

MEMORY {
    graphics (rwx) : ORIGIN = 0x840E0000, LENGTH = 128K
}

SECTIONS {
    .text : {
        KEEP(*(.start))
        *(.text .text.* .rodata .rodata.* .data .data.* .sdata .sdata.*)
        . = ALIGN(4);
    } >graphics
    program_size = SIZEOF(.text);
    .bss : {
        bss_start = .;
        *(.sbss .sbss.* .bss .bss.* .scommon COMMON)
        . = ALIGN(4);
        bss_end = .;
    } >graphics
    /DISCARD/ : { *(.pdr .comment .gnu.attributes .reginfo .MIPS.abiflags .eh_frame .note*) }
}
