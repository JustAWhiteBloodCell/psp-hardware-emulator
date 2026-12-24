# See docs/hardware/boot-rom.md#caches. The macros change $t0 to $t3.
#define CP0_CONFIG $16
#define CP0_TAG_LO $28
#define CP0_TAG_HI $29
#define CACHE_LINE_SIZE 64
#define CACHED_BASE 0x80000000

#define CONFIG_DATA_SIZE_BIT 6
#define CONFIG_INSTRUCTION_SIZE_BIT 9
#define CONFIG_SIZE_MASK 7

#define INVALIDATE_INSTRUCTION_WAY_0 0x01
#define INVALIDATE_INSTRUCTION_WAY_1 0x03
#define INVALIDATE_DATA_WAY_0 0x11
#define INVALIDATE_DATA_WAY_1 0x13
#define WRITE_BACK_INVALIDATE_DATA 0x14

# Applies two cache operations to each line in (base_size << size field) bytes.
.macro for_each_cache_line first, second, size_bit, base_size
    mfc0    $t0, CP0_CONFIG
    nop
    srl     $t0, $t0, \size_bit
    andi    $t0, $t0, CONFIG_SIZE_MASK
    li      $t1, \base_size
    sllv    $t1, $t1, $t0
    lui     $t2, CACHED_BASE >> 16
    addu    $t3, $t2, $t1
1:  cache   \first, 0($t2)
    cache   \second, 0($t2)
    addiu   $t2, $t2, CACHE_LINE_SIZE
    bne     $t2, $t3, 1b
    nop
.endm

.macro clear_cache_tags
    mtc0    $zero, CP0_TAG_LO
    mtc0    $zero, CP0_TAG_HI
    nop
.endm

.macro invalidate_instruction_cache
    clear_cache_tags
    for_each_cache_line INVALIDATE_INSTRUCTION_WAY_0, INVALIDATE_INSTRUCTION_WAY_1, CONFIG_INSTRUCTION_SIZE_BIT, 4096
.endm

.macro invalidate_data_cache
    clear_cache_tags
    for_each_cache_line INVALIDATE_DATA_WAY_0, INVALIDATE_DATA_WAY_1, CONFIG_DATA_SIZE_BIT, 4096
.endm

.macro write_back_data_cache
    for_each_cache_line WRITE_BACK_INVALIDATE_DATA, WRITE_BACK_INVALIDATE_DATA, CONFIG_DATA_SIZE_BIT, 2048
    sync
.endm
