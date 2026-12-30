# Boot ROM

This page describes what the boot ROM does. It contains no code, and it is sufficient to write a new boot ROM. [boot.md](boot.md) shows its position in the full boot sequence.

**For the author of the code:** use only this page and the pages that it links to in this repo. Do not open uOFW `src/preipl` or a different copy of the boot ROM. If this page is not clear, ask for a correction to the page.

## Summary

The boot ROM is a 4 KiB program in the CPU. It starts the minimum hardware, finds the IPL, decrypts it and jumps to it. The PSP-1000 version is the subject of this page.

All facts have the label `documented` from source [1], unless the text gives a different label. We did not measure them on our console.

## Memory

| Physical address | Size | Use |
|---|---|---|
| `0x1FC00000` | 4 KiB | The boot ROM. It is read-only |
| `0x00010000` | 16 KiB | Scratchpad. It holds the second stage, the variables and the stack |
| `0x1FD00000` | 4 KiB | Block buffer. KIRK decrypts each block here |
| `0x04000000` | 2 MiB | Graphics memory. The IPL goes here, so it must operate before the copy |

To get an uncached kernel address, add `0xA0000000`. To get a cached one, add `0x80000000`. Use uncached addresses for all registers and for the block buffer.

Main RAM does not operate at this time. The IPL starts it.

## Fixed locations in the ROM

| Offset | Contents |
|---|---|
| `0x000` | Entry point after a reset |
| `0x200` | Exception entry point. It does the same as offset `0x000` |
| `0xFFC` | Version word. The oldest known version has `0x20040420`, and our ROM uses this value |

Bit 31 of the version word must be 0. The 2.60 IPL reads this bit to select how it removes the ROM. `documented` [2]

## Registers

| Address | Name | Use in the boot ROM |
|---|---|---|
| `0x1C100000` | NMI enable | Zero after a power-on reset |
| `0x1C100040` | Memory size and version | The value is not used. The reads are a delay |
| `0x1C10004C` | Device reset | 1 keeps a device in reset. Bit 3 is graphics, bit 8 is the Memory Stick and bit 10 is KIRK |
| `0x1C100050` | Bus clock enable | Bits 1 to 3 are graphics, bit 7 is KIRK, bit 10 is the Memory Stick, bit 13 is NAND and bit 14 is the peripheral bus |
| `0x1C100054` | Device clock enable 1 | Bit 8 is the Memory Stick |
| `0x1C100058` | Device clock enable | Bit 23 is GPIO |
| `0x1C100068` | Clock frequency | Only the upper 16 bits are used here |
| `0x1C100078` | I/O enable | Bit 1 is NAND, bit 4 is the Memory Stick and bit 11 is the audio clock output |
| `0x1C10007C` | GPIO pin enable | One bit for each pin |
| `0x1D101004` | NAND status | Bit 0 is 1 when the NAND is ready |
| `0x1D101008` | NAND command | `0xFF` is reset |
| `0x1D101014` | NAND controller reset | Write 1 |
| `0x1D101020` | NAND DMA address | The page number, moved left by 10 bits |
| `0x1D101024` | NAND DMA control | Bit 0 starts the transfer and stays 1 until its end. Bit 8 selects page data. Bit 9 selects spare data |
| `0x1D101028` | NAND DMA status | Zero means no error |
| `0x1FF00000` | NAND page buffer | 512 bytes. Read it as words |
| `0x1FF00900` | NAND spare buffer | The ID is the second word, at `0x1FF00904` |
| `0x1D200030` | Stick packet | 16 bits. See [memory-stick.md](memory-stick.md#registers) for this and the next three registers |
| `0x1D200034` | Stick FIFO | 32 bits |
| `0x1D200038` | Stick status | 16 bits |
| `0x1D20003C` | Stick control | 16 bits. Bit 15 is the reset |
| `0x1D500010` | Graphics memory reset | Write 1. Bit 0 becomes 0 at the end |
| `0x1D500040` | Graphics memory enable | Write 1 |
| `0x1DE0000C` | KIRK start | 1 starts phase 1. 2 starts phase 2 |
| `0x1DE00010` | KIRK command | 1 decrypts an IPL block |
| `0x1DE00014` | KIRK result | Zero means no error |
| `0x1DE0001C` | KIRK status | Bit 0: phase 1 is complete. Bit 1: phase 2 is complete. Bit 4: phase 2 is necessary |
| `0x1DE00028` | KIRK command end | Write the status here to complete a command |
| `0x1DE0002C` | KIRK source | Physical address |
| `0x1DE00030` | KIRK destination | Physical address |
| `0x1E240000` | GPIO output enable | One bit for each pin |
| `0x1E240004` | GPIO input value | One bit for each pin |
| `0x1E240040` | GPIO input enable | One bit for each pin |

## Behavior

### 1. Start

1. If the NMI enable register is not zero, an NMI caused this entry. See [What we do not recreate](#what-we-do-not-recreate).
2. Set COP0 control register 9 to zero.
3. Invalidate the data cache and then the instruction cache. See [Caches](#caches).
4. Copy the second stage to the scratchpad through an uncached address.
5. Set the stack of the ROM to `0x80013000`. See [Changes that we make](#changes-that-we-make). Jump to the second stage through a cached address.

The copy is necessary because the ROM cannot hold variables.

### 2. Hardware initialization

Do these steps in sequence. "Set" and "clear" change only the bits in the table.

| Step | Register | Action |
|---|---|---|
| 1 | `0x1C100058` | Set `0x00800000` |
| 2 | `0x1C100050` | Set `0x0000608E` |
| 3 | `0x1C100050` | Clear `0x0000008E` |
| 4 | `0x1C10004C` | Clear `0x00000408` |
| 5 | `0x1C100050` | Set `0x0000008E` |
| 6 | `0x1C100078` | Set `0x00000002` |
| 7 | `0x1E240000` | Clear `0x00000010` |
| 8 | `0x1E240040` | Set `0x00000010` |
| 9 | `0x1C100040` | Read 2048 times and ignore the value |
| 10 | None | Wait for approximately 100 loop cycles |
| 11 | `0x1D500010` | Write 1. Then wait until bit 0 is 0 |
| 12 | `0x1D500040` | Write 1 |

The steps 3, 5 and 9 are `inferred` from the boot ROM of a [PSP-1001](boot-rom-psp-1001.md#hardware).

### 3. Boot source

1. Read `0x1C100068`. If the upper 16 bits are zero, set bit 4 of `0x1C10007C`. If not, set bit 11 of `0x1C100078`.
2. Wait for approximately 1000 loop cycles.
3. Read GPIO pin 4. If it is 0, use the NAND. If it is 1, use the [Memory Stick](#9-memory-stick).

### 4. NAND page read

1. Wait until the NAND is ready.
2. Write the page number, moved left by 10 bits, to the DMA address.
3. Write `0x301` to the DMA control. Wait until bit 0 is 0.
4. If the DMA status is not zero, the read has an error.
5. Read the page from the page buffer. Read the ID from the spare buffer. The real ROM reads three spare words, but it uses only the ID.

A page is an IPL page if the word at `0x1FF00904` is `0x6DC64A38`. A comment in source [1] says that the ID is the third spare word, but its code compares the second word. The boot ROM of a [PSP-1001](boot-rom-psp-1001.md#read-of-a-page) also compares the second word. `inferred` from this ROM

### 5. Block table

1. Send the NAND reset command. Wait until the NAND is ready. Then write 1 to the controller reset.
2. Read page 128. If it has an error or is not an IPL page, add 32 to the page number and try again.
3. The first correct page is the block table. It contains 256 values of 16 bits. Each value is a NAND block number.

### 6. IPL blocks

An IPL block has 4 KiB, which is 8 pages. One NAND block of 32 pages holds four IPL blocks.

For IPL block `n`, the first page is `table[n / 4] * 32 + (n % 4) * 8`. The division gives an integer.

Start with `n = 0` and a checksum of 0. Then do these steps for each block:

1. Read the 8 pages in sequence to the block buffer. Each page must be an IPL page and have no error. If not, stop.
2. Decrypt the block. See [KIRK](#7-kirk). The source and the destination are the same address.
3. Read the four words at the start of the buffer:

| Offset | Meaning |
|---|---|
| `0x0` | Load address |
| `0x4` | Data size in bytes |
| `0x8` | Entry point, or zero if this is not the last block |
| `0xC` | Checksum of the previous block |

4. If the word at `0xC` is not equal to the checksum, stop.
5. If the load address is not zero, copy the data from offset `0x10` of the buffer to the load address. Copy full words until the number of copied bytes is equal to or more than the size. Always copy a minimum of one word. The new checksum is the 32-bit sum of these words. Ignore overflow. A comment in source [1] says XOR, but its code adds. The boot ROM of a [PSP-1001](boot-rom-psp-1001.md#check-of-a-block) also adds. `inferred` from this ROM
6. If the load address is zero, do not copy. The checksum does not change.
7. If the entry point is zero, continue with the next block. If not, go to [Jump to the IPL](#8-jump-to-the-ipl).

### 7. KIRK

1. Write 1 to the command register.
2. Write `0x1FD00000` to the source and to the destination.
3. Write 1 to the start register. See [Changes that we make](#changes-that-we-make) for the `sync` instruction before it.
4. Read the status until bit 0 or bit 4 is 1. Write the value of these two bits to the command end register.
5. If bit 4 is 1, write 2 to the start register. Wait until bit 1 of the status is 1, and write that value to the command end register. This is an error.
6. If the result register is not zero, this is an error.

If there is an error, stop.

### 8. Jump to the IPL

1. Write the data cache back to memory and invalidate it.
2. Invalidate the instruction cache.
3. Set these registers. The values are `inferred` from the boot ROM of a [PSP-1001](boot-rom-psp-1001.md#state-at-the-start-of-the-ipl).

| Register | Value |
|---|---|
| `$sp` | `0x80013FF0` |
| `$t9` | The entry point, without a change |
| `$ra` | An address in the second stage |
| `$s7` | The present checksum |

4. Jump to the entry point with a call. If the IPL returns, continue with the next block. The value that `$s7` then has is the checksum. The IPL can change all other registers.

We know of no IPL that reads these values.

### 9. Memory Stick

The facts of this part are `inferred` from the boot ROM of a [PSP-1001](boot-rom-psp-1001.md#ipl-from-the-memory-stick).

IPL block N is in the 8 sectors from sector `16 + 8 * N`. There is no table and no ID. The [check of the block](#7-kirk), the copy and the jump are the same as for the NAND.

1. Start the controller with the [eight register operations](boot-rom-psp-1001.md#ipl-from-the-memory-stick) of the real ROM. Then write `0x8000` to the control register, and wait until bit 15 is 0. The stick stays in serial mode.
2. Select the registers `0x00` to `0x07` for reads and `0x10` to `0x15` for writes. Read the 8 registers and ignore them.
3. Send GET_INT until the stick gives CED.
4. For each sector, send EX_SET_CMD with READ_DATA, the count 1 and the sector. Wait for bit 13 of the status, and send GET_INT until BREQ. Read 512 bytes with READ_LONG_DATA. Then send GET_INT until CED.
5. If a sector has an error, read the same sector again. There is no limit.

[memory-stick.md](memory-stick.md#packets) tells how to send a packet, and [memory-stick-media.md](memory-stick-media.md#packets) has the codes.

### Caches

The COP0 `Config` register gives the cache sizes. Bits 9 to 11 are for the instruction cache, and bits 6 to 8 are for the data cache. Each line has 64 bytes.

| Operation | `cache` codes for each line | Range in bytes |
|---|---|---|
| Invalidate the instruction cache | `0x01` and `0x03` | 4096, moved left by the size field |
| Invalidate the data cache | `0x11` and `0x13` | 4096, moved left by the size field |
| Write back and invalidate the data cache | `0x14`, two times | 2048, moved left by the size field |

Set `TagLo` and `TagHi` to zero before the first two operations. Use `sync` after the last one.

### Stop

The boot ROM shows no error message. It stays in an endless loop.

## Differences between models

Later boot ROM versions have more initialization steps. The third version also examines a signature and uses more keys. The PSP-1001 does not need these. The ROM of our console is [not the third version](boot-rom-psp-1001.md#results-for-other-pages): it has no `sync` before KIRK and no check of a signature. `inferred` from this ROM

## What we do not recreate

- **The exact bytes.** Firmware from 2.60 needs them. See [boot.md](boot.md#why-the-boot-rom-is-important).
- **The NMI entry.** The real ROM saves one CPU register in COP0 control register 4. Then it jumps to a handler that the firmware installed, or to the exception base if there is no handler. If the NMI enable register is not zero, stop.
- **The copyright text of Sony.**

## Changes that we make

These changes do not have an effect on a correct NAND:

- **A `sync` instruction before KIRK starts.** It makes sure that all writes are complete. The first two ROM versions do not have it. The third version does.
- **An error code.** Before each stop, write a code to physical address `0x00013FFC`. The table gives the codes. A debugger or a test can then read the cause. Write it through an uncached address. A cached stack must not use the same 64-byte cache line.
- **A separate stack.** The real ROM and the IPL use the same stack, which starts at `0x80013FF0`. The stack of our ROM starts at `0x80013000`. Thus the IPL cannot change the variables of the ROM with its stack, and the error code stays correct.
- **An error code for the Memory Stick.** The real ROM tries again with no limit, and it shows nothing. Our ROM also has no limit, so it can start a stick that the user inserts later. After the first error, it writes a code. After a good read, it writes 0.
- **A last page.** The real ROM looks for the block table with no limit. Stop after page 65535.
- **A block limit for the NAND.** The table has space for 1024 IPL blocks. The real ROM has no limit, and it then uses the words after the table, which our ROM does not have. Stop if block 1023 has no entry point. An IPL of the Memory Stick has no table, so it has no limit. It ends at the first block with a KIRK error or an incorrect checksum.

There is no limit for the data size, as in the real ROM. If the size is more than `0xFF0`, the copy continues with the memory after the block buffer. In the emulator, a copy that goes after the end of the shared RAM is a fault, so it is visible.

| Code | Cause |
|---|---|
| `0xB0070001` | NMI entry |
| `0xB0070002` | The Memory Stick does not answer or gives an error. The ROM continues to try |
| `0xB0070003` | No block table |
| `0xB0070004` | An IPL page has an error or an incorrect ID |
| `0xB0070005` | KIRK error |
| `0xB0070006` | Incorrect checksum |
| `0xB0070008` | No entry point in the 1024 blocks of the NAND |

## Open questions

- Is the ROM of our PSP-1001 the second known version? It is not the oldest one, because its version word is different. No source gives the word of the second version.
- What does the upper half of `0x1C100068` mean? A test on a console can show its value.
- Do the IPLs of 1.00 and 1.50 read the boot ROM or its version word? Decrypt them to answer this.

## Sources

1. uOFW, `src/preipl/loader.S` and `src/preipl/payload.S`. The author of our code must not open them.
2. uOFW, [`src/ipl/ipl.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/ipl/ipl.c#L16-L58)
