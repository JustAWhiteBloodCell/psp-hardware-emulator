# Boot ROM of a PSP-1001

## Summary

This page tells what the real boot ROM of one PSP-1001 does. We read a [dump](boot-rom-dump.md) that the owner made from their own console. The page has no code and no bytes of the dump. [Boot ROM](boot-rom.md) describes the version that we write ourselves.

**Our version does the same work for a start from the NAND.** The largest differences are the NMI entry, which our version does not have, and the values that stay in the registers and in the scratchpad.

All facts here are `inferred` from the boot ROM of this PSP-1001, if they have no other label. We measured no behavior on the console.

## Contents of the ROM

| Part | Function |
|---|---|
| First stage | Starts the CPU and copies the second stage |
| Second stage | Starts the hardware, finds the IPL and starts it. It runs in the scratchpad |
| Two lists | Register operations: one for all starts, and one for the Memory Stick |
| A short text | No code reads it |
| Version word | At offset `0xFFC`. Bit 31 is 0. **The value is not the `0x20040420` of the oldest known version** |

The other bytes are 0. There is no key and no data of one console.

## Start sequence

### First stage

1. It keeps `$v0` in COP0 control register 4, because an NMI handler can need it.
2. It reads the NMI state at `0x1C100000`. If the value is not 0, it goes to the [NMI entry](#nmi-entry).
3. It writes 0 to COP0 control register 9, so there is no NMI handler.
4. It invalidates the data cache and then the instruction cache.
5. It copies the second stage to the scratchpad at `0x00010000`, through an uncached address.
6. It sets `$sp` to `0x80013FF0` and jumps to `0x80010000`.

Offset `0x200` is the entry for exceptions. It goes to the reset entry.

### NMI entry

If control register 9 is not 0, the ROM jumps to the address in it. If it is 0, the ROM gives `$v0` its old value, clears BEV (bit 22 of Status) and jumps to the address in EBase.

### Hardware

The second stage does these operations in this sequence. The reasons are our conclusions from the functions of the bits.

| Step | Register | Operation | Reason |
|---|---|---|---|
| 1 | `0x1C100058` | Set `0x00800000` | Clock of GPIO |
| 2 | `0x1C100050` | Set `0x0000608E` | Bus clocks of the graphics, KIRK, the NAND and the peripheral bus |
| 3 | `0x1C100050` | Clear `0x0000008E` | The clocks of the graphics and KIRK stop before the end of their reset |
| 4 | `0x1C10004C` | Clear `0x00000408` | Ends the reset of the graphics and KIRK |
| 5 | `0x1C100050` | Set `0x0000008E` | The two clocks start again |
| 6 | `0x1C100078` | Set `0x00000002` | Pins of the NAND |
| 7 | `0x1E240000` | Clear `0x00000010` | GPIO pin 4 is not an output |
| 8 | `0x1E240040` | Set `0x00000010` | GPIO pin 4 is an input |
| 9 | `0x1C100040` | Read 2048 times | Only a delay. The ROM does not use the value |
| 10 | None | A short loop of 96 cycles | Delay |
| 11 | `0x1D500010` | Write 1, and wait until bit 0 is 0 | Reset of the graphics memory |
| 12 | `0x1D500040` | Write 1 | Enables the graphics memory |

The ROM does not start the main RAM, the interrupts or the second CPU.

## Selection of the source

1. The ROM reads `0x1C100068`. If the upper 16 bits are 0, it sets bit 4 of `0x1C10007C`. If not, it sets bit 11 of `0x1C100078`.
2. It waits for 960 loop cycles.
3. It reads GPIO pin 4 one time. 0 selects the NAND, and 1 selects the Memory Stick.

**The ROM never talks to syscon.** Thus only pin 4 tells it that the console is in the service mode. The ROM also does not try the second source after an error of the first one.

## IPL from the NAND

### Table of the blocks

1. The ROM sends the reset command `0xFF`, waits until the NAND is ready, and writes 1 to `0x1D101014`.
2. It reads page 128. If the read has an error or the ID is incorrect, it tries the page 32 positions later. There is no limit.
3. The first correct page is the table. The ROM keeps it in the scratchpad. It does not look for a second copy if a block has an error later.

### Read of a page

The ROM writes the page number, moved left by 10 bits, to `0x1D101020`, and `0x301` to `0x1D101024`. It waits until bit 0 of this register is 0.

- **ECC.** The ROM calculates no ECC. It only examines `0x1D101028`: each value that is not 0 is an error. The controller thus does all the work.
- **Spare area.** The ROM copies three words from `0x1FF00900`, but it uses only the second one. This word must be `0x6DC64A38`.

### Position of a block

An IPL block has 8 pages, and the 16-bit values of the table are the numbers of the NAND blocks. Each NAND block has four IPL blocks. All 8 pages go to `0x1FD00000`.

## IPL from the Memory Stick

The ROM needs no file system. IPL block N starts at sector `16 + 8 * N` of the stick, and there is no table and no ID.

1. The ROM starts the controller with the system registers:

| Step | Register | Operation |
|---|---|---|
| 1 | `0x1C100054` | Set `0x00000100` |
| 2 | `0x1C100050` | Set `0x00000400` |
| 3 | `0x1C100050` | Clear `0x00000400` |
| 4 | `0x1C100054` | Clear `0x00000100` |
| 5 | `0x1C10004C` | Clear `0x00000100` |
| 6 | `0x1C100054` | Set `0x00000100` |
| 7 | `0x1C100050` | Set `0x00000400` |
| 8 | `0x1C100078` | Set `0x00000010` |

2. It writes `0x8000` to `0x1D20003C` and waits until bit 15 is 0. It does not change the mode after this, so the stick stays in serial mode.
3. It selects the registers `0x00` to `0x07` for reads and `0x10` to `0x15` for writes. If this packet has no error, it reads the 8 registers and examines bits 0, 2 and 4 of the register `0x02`. It ignores the result.
4. It sends GET_INT until the stick gives CED (`0x80`). There is no limit.
5. For each sector, it sends EX_SET_CMD with the command READ_DATA (`0x20`), the count 1 and the sector. It waits for bit 13 of the status and sends GET_INT until BREQ (`0x20`).
6. It reads 512 bytes with READ_LONG_DATA. Then it waits for bit 13 again, and sends GET_INT until CED.

#### Access to the controller

- The ROM uses the four registers from `0x1D200030` to `0x1D20003C` only with 32 bits. The 1.50 driver uses 16 bits for three of them.
- It does not examine the status before it starts a packet.
- It writes the two words of a packet to the stick without a wait for bit 14.
- For a sector and for the 8 registers, it waits for bit 14 before each word. For GET_INT, it waits one time and then reads two words.

#### Errors of a sector

| Time | Event | Behavior |
|---|---|---|
| Command | Bit 8 or 9 of the status, after bit 12 | The ROM starts again with the command of the same sector |
| Wait for bit 13 | Any error | The ROM does not examine it. It waits with no limit |
| GET_INT, before the data | No answer (bit 8) | It starts again with the command |
| GET_INT, before the data | BREQ and ERR (`0x40`) together | It does not read the data. It starts again with the command |
| GET_INT, before the data | CMDNAK, ERR or CED, without BREQ | It sends GET_INT again, with no limit. It does not send a new command |
| Data | Bit 8 before a word, or bit 8 or 9 after the last word | It starts again with the command |
| GET_INT, after the data | No answer, CMDNAK or ERR | It sends only GET_INT again, until CED. It keeps the data |

GET_INT never examines the CRC error in bit 9.

The ROM does not switch on the power of the stick. See [Results for other pages](#results-for-other-pages).

## Check of a block

The two sources use the same steps.

1. KIRK command 1 decrypts the block. The source and the destination are `0x1FD00000`. There is no `sync` before the start.
2. The ROM waits for bit 0 or bit 4 of `0x1DE0001C`, and writes the value to `0x1DE00028`. **It reads the result at `0x1DE00014` after this write.** If bit 4 is 1, it starts phase 2, waits for bit 1, and gives an error.
3. The word at `0x0C` of the block must be the checksum of the block before it. For the first block, this is 0.
4. If the load address is not 0, the ROM copies the data to it as full words, a minimum of one. The new checksum is the sum of these words. The ROM does not examine the address or the size.
5. If the load address is 0, the checksum does not change.
6. If the entry point is not 0, the ROM starts the IPL. If not, it continues with the next block. There is no maximum number of blocks.

## Errors

| Error | Behavior |
|---|---|
| No table in the NAND | The search continues with no limit |
| A page of the IPL has a DMA error or an incorrect ID | Endless loop |
| A sector of the stick has an error | Usually, the ROM reads the same sector again, with no limit. See [Errors of a sector](#errors-of-a-sector) |
| KIRK error, or an incorrect checksum | Endless loop |

The ROM shows nothing and writes no error code. It does not try a block again after a KIRK error.

## State at the start of the IPL

| Part | State |
|---|---|
| Caches | The data cache is written back and invalid. Then the instruction cache is invalid |
| `$t9` | The entry point |
| `$ra` | An address in the second stage. If the IPL returns, the ROM continues with the next block |
| `$s7` | The present checksum. An IPL that returns must keep this register |
| `$sp` | `0x80013FF0` |
| Other registers | Old values of the ROM. We see no value that is a parameter for the IPL |
| Status | The ROM does not change it for a usual start, so BEV is still 1 |
| Shared RAM at `0x1FD00000` | The last block, decrypted, with its header |
| Scratchpad | The second stage, its variables and the table of the blocks |
| GPIO, clocks and resets | As the operations above give them |

**The ROM hides nothing.** It is still in the memory map, KIRK and the NAND stay on, and no register is locked. The IPL does all of this itself with its [CPU reset](sysreg.md#cpu-reset).

## Differences from our boot ROM

"Visible" tells if a program of the guest can see the difference.

| Subject | This PSP-1001 | Our version | Visible |
|---|---|---|---|
| Bytes of the ROM | The bytes of the dump | Our own code | **Yes.** Firmware from 2.60 [uses them](boot.md#why-the-boot-rom-is-important) |
| Version word | A different value, bit 31 is 0 | `0x20040420`, bit 31 is 0 | Yes, for a read of the full word. The IPLs that we examined use bit 31 |
| Errors of the Memory Stick | See [Errors of a sector](#errors-of-a-sector). It shows nothing | It reads the sector again after CMDNAK or ERR without BREQ, and after an error of the last GET_INT. It accepts the data if BREQ and ERR come together. It writes an error code | Only after an error |
| Waits of the Memory Stick | None before a packet, and none before the words of a packet to the stick | It waits for bit 12 and then for bit 14 | Only if a console does not set these bits |
| Second wait for bit 13 | After the data of a sector | None | No |
| Access to the stick controller | 32 bits | 16 bits, but 32 bits for the FIFO | Not for the guest. The emulator stops at an access with 32 bits |
| Free part of the scratchpad during the load | From `0x80010B30` to the end | Its code is larger, and its stack is below `0x80013000` | **Yes,** for an IPL that loads data there, or that uses these parts and then returns |
| `$sp` after the return of an IPL | Not used, because the ROM has no data on a stack | Its own old value | No |
| Data size with bit 31 | The ROM copies one word | It copies until a fault | Yes, for a block with an incorrect size |
| NMI entry | It goes to a handler | It stops with an error code | Not now, because the emulator has no NMI |
| Control register 4 | `$v0` at the reset | Not written | Only for a program that reads it |
| Delays | 2048 reads and 96 cycles, and then 960 cycles | 2048 reads and 100 loops, and then 1000 loops | Only in the time |
| Stack of the ROM | `0x80013FF0`, the same as for the IPL | `0x80013000`. The IPL gets `0x80013FF0` | Yes, for a program that reads the old contents |
| `$ra` | An address in the second stage | The same, but a different address | Yes, but we know no IPL that reads it |
| Scratchpad | The variables and the table are at fixed positions | Other positions | Yes, for a program that reads the old contents |
| `sync` before KIRK | None | One | No |
| No table | An endless search | It stops after page 65535 | No, the start fails in the two cases |
| Number of blocks | No limit | 1024 for the NAND, because the table has no more. No limit for the Memory Stick | Yes, for an IPL in the NAND with more blocks |
| Error code at `0x00013FFC` | None | Written before a stop | Only after a failed start |

`$s0` is `0xBFD00000`, the uncached address of the decrypted block, at the start of each IPL. Our version has a different value there.

The other steps of [Boot ROM](boot-rom.md#behavior) for the NAND, the table, KIRK and the checksum agree.

## Results for other pages

The pages now have these results. The second column is their text before the change.

| Page | Text before | Result |
|---|---|---|
| [boot-rom.md](boot-rom.md#4-nand-page-read) | The second spare word is the ID, and the checksum is a sum | Confirmed |
| [boot-rom.md](boot-rom.md#open-questions) | Which version is in our console? | It is not the oldest known one. It has no `sync` before KIRK and no check of a signature, so it is not the third version that the page describes |
| [boot-rom.md](boot-rom.md#2-hardware-initialization) | Steps 1 to 9 | Three steps were absent: the clocks stop, they start again, and the reads of `0x1C100040`. The page now has 12 steps |
| [memory-stick.md](memory-stick.md#emulation) | At the start of the machine the stick has no power, `guess` | Probably incorrect in the service mode. The ROM uses the stick, but it does not ask syscon for power. Thus something else starts the power, probably syscon |
| [memory-stick.md](memory-stick.md#status) | The driver waits for bit 5 before a packet | The ROM does not wait for it |
| [memory-stick.md](memory-stick.md#packets) | Bit 14 is for 8 bytes | The ROM reads sectors with one examination for each word. Bit 14 must thus stay 1 for the second word |
| [memory-stick.md](memory-stick.md#registers) | The registers have 16 bits | An access with 32 bits must also operate, for `0x1D200030`, `0x1D200038` and `0x1D20003C`. The emulator does not have this, so a dump of this ROM stops there |
| [memory-stick.md](memory-stick.md#start) | The interface needs a reset | Confirmed. Bits 0 to 2 and 13 of `0x1D20003C` are not necessary for serial mode |
| [kirk.md](kirk.md#phase-2) | State 3 sets bit 4, `guess` | Not answered. The ROM agrees with the sequence of phase 2 |
| [kirk.md](kirk.md#command-sequence) | Read the result, then write the end register | The opposite sequence must also operate. The result stays after the write |
| [sysreg.md](sysreg.md#values-after-a-power-on-reset) | The graphics and KIRK are possibly in reset after power-on, `guess` | Supported, but not confirmed. The ROM ends these two resets, and also the reset of the Memory Stick |
| [sysreg.md](sysreg.md#open-questions) | What do the upper 16 bits of `0x1C100068` mean? | Not answered. They select one of two operations |
| [cpu.md](cpu.md#registers) | A cache line has two ways | Supported for the data cache. The ROM writes back each line position two times |

## What we do not know

- **Does the ROM of a different PSP-1001 have the same version?** Compare the version words. We have one console.
- **What starts the power of the stick in the service mode?** Read the switches of syscon in a program that starts from the stick, before it sends a command to syscon.
- **What do bit 4 of `0x1C10007C` and bit 11 of `0x1C100078` do at this time?** Read `0x1C100068` in the first code after the ROM.
- **Does an IPL use the values that the ROM leaves?** Record the reads of registers and scratchpad words that the IPL did not write.

## Sources

There are no outside sources. All facts about the real ROM come from the dump of one PSP-1001. The author did not use a different disassembly for this page. The comparison uses [Boot ROM](boot-rom.md), which has its own sources.
