# NAND

## Summary

The NAND is the internal flash memory of the console. It holds the IPL, the ID storage and the firmware files. The CPU does not access the chip directly. It uses a controller with registers, a page buffer and a spare buffer. Firmware calls this controller EMCSM.

This page describes the PSP-1000. We did not verify these facts on our console. The label `documented` means that a source gives the fact. The label `inferred` means that we concluded it from driver code.

## Registers

All addresses are physical. Each register has 32 bits.

| Address | Name | Access | Function | Evidence |
|---|---|---|---|---|
| `0x1D101000` | Control | R/W | See [Control bits](#control-bits) | `documented` [1] |
| `0x1D101004` | Status | R/W | See [Status bits](#status-bits) | `documented` [1] |
| `0x1D101008` | Command | W | The command byte for the chip | `documented` [1] |
| `0x1D10100C` | Address | W | The page number, moved left by 10 bits. Used with direct commands | `documented` [1] |
| `0x1D101014` | Controller reset | W | Write 1. Drivers do this after a direct read | `documented` [1] |
| `0x1D101020` | DMA address | W | The page number, moved left by 10 bits | `documented` [1] |
| `0x1D101024` | DMA control | R/W | See [DMA control bits](#dma-control-bits) | `documented` [1] |
| `0x1D101028` | DMA status | R | Zero means no error | `documented` [1] |
| `0x1D101038` | Interrupt | R/W | See [Interrupt](#interrupt) | `documented` [1] |
| `0x1D101200` | Unknown | R/W | A PSP-1000 driver writes `0x0B040205` at the start. The 1.50 driver and the 1.50 IPL do the same, but the 1.00 driver does not | `documented` [3], and `inferred` from the 1.00 and 1.50 modules |
| `0x1D101300` | Serial data | R/W | The data bytes of a direct command | `documented` [1] |
| `0x1FF00000` | Page buffer | R/W | 512 bytes of page data | `documented` [1] |
| `0x1FF00800` | Page ECC | R/W | The ECC of the page data | `documented` [1] |
| `0x1FF00900` | Spare buffer | R/W | Bytes 4 to 15 of the spare data | `inferred` from [2] and [3] |

uOFW also reserves space for the offsets `0x10`, `0x18`, `0x1C`, `0x2C`, `0x30`, `0x34` and `0x3C`. It gives them no function. `documented` [2]

The page number has 17 bits, at bits 10 to 26. `documented` [1] This is sufficient for 64 MiB.

### Control bits

| Bit | Function | Evidence |
|---|---|---|
| 16 | 1 examines the page ECC during a read | `documented` [1] |
| 17 | 1 calculates the page ECC during a write | `documented` [1] |

### Status bits

| Bit | Function | Evidence |
|---|---|---|
| 0 | 1 when the chip is ready, 0 when it is busy | `documented` [1] |
| 7 | Write protection. 1 permits writes | `documented` [3]. PSPTEK gives the opposite value |

The driver changes bit 7 with a write to this register. After it sets the bit, it waits until the bit reads as 1. `inferred` from [2], `sceNandSetWriteProtect`

### DMA control bits

| Bit | Function | Evidence |
|---|---|---|
| 0 | Write 1 to start. It stays 1 until the end of the transfer | `documented` [1] |
| 1 | Direction. 0 reads from the NAND, 1 writes to the NAND | `documented` [1] |
| 8 | 1 transfers the page data | `documented` [1] |
| 9 | 1 transfers the spare data | `documented` [1] |

Known drivers use only `0x301` for a read and `0x303` for a write. `inferred` from [2] and [3]

## Behavior

### Geometry

| Item | Value | Evidence |
|---|---|---|
| Page | 512 bytes of data and 16 bytes of spare data | `documented` [2] |
| Block | 32 pages, thus 16 KiB of data | `documented` [2] |
| PSP-1000 chip | 2048 blocks, thus 32 MiB of data | `documented` [3] |
| Dump with spare data | 34,603,008 bytes | `inferred` from the three values above |

The driver reads two ID bytes from the chip: the manufacturer and the device. It stops if they are not in its table. `inferred` from [2], `sceNandDetectChip`

These IDs in the table have 2048 blocks of 32 pages. `documented` [2]

| Manufacturer | Device |
|---|---|
| `0x98` | `0x75` |
| `0xEC` | `0x75` or `0x35` |
| `0x20` | `0x35` |
| `0xAD` | `0x35` |

### Read with DMA

1. Wait until status bit 0 is 1.
2. Set or clear control bit 16.
3. Write the page number, moved left by 10 bits, to the DMA address.
4. Write `0x301` to the DMA control.
5. Wait until bit 0 of the DMA control is 0, or wait for the interrupt.
6. Read the DMA status. If it is not zero, the page has an error.
7. Read the data from the two buffers.

This sequence is `documented` [1], but step 2 is `inferred` from [2]. The boot ROM omits step 2. `inferred` from [4] Thus the value of bit 16 after a reset is important. See [Open questions](#open-questions).

One transfer moves one page. To read a block, the driver starts 32 transfers. `inferred` from [2], `sceNandIntrHandler`

The page buffer operates through the data cache also. The kernel driver reads it at `0x9FF00000` and invalidates the cache lines first. `inferred` from [2]

### Write with DMA

1. Write the page data to the page buffer. Then write the spare data to the spare buffer.
2. Set control bit 17. The controller then makes the page ECC.
3. If the driver supplies the ECC, clear bit 17 and write the ECC to `0x1FF00800`.
4. Write the DMA address. Then write `0x303` to the DMA control.
5. Wait for the end of the transfer. If the DMA status is not zero, the write has an error.

This sequence is `inferred` from [2], [3] and the 1.50 IPL, part 3. We found the same register accesses in `emc_sm.prx` 1.50. If the driver supplies no page ECC, it writes `0xFFFFFFFF` to `0x1FF00800` and clears bit 17. For a page with no data, the driver writes `0xFFFFFFFF` to all words of the buffer. `inferred` from [2]

A write can change a bit from 1 to 0, but not from 0 to 1. Only an erase changes bits to 1. This is a `guess` from the general operation of NAND chips. To verify it, write two different values to one page of an unused block, and read the page.

### Direct commands

| Command | Function | Evidence |
|---|---|---|
| `0x50` | Read spare data. Then write the address | `documented` [3] |
| `0x60`, then `0xD0` | Erase a block. Write the address between the two commands | `documented` [1] |
| `0x70` | Read the status of the chip | `documented` [1] |
| `0x90` | Read the ID. Then write 0 to the address | `documented` [1] |
| `0xFF` | Reset the chip | `documented` [1] |
| `0x00` or `0x01` | Read a page | `documented` [1] |
| `0x80`, then `0x10` | Write a page | `documented` [1] |
| `0x00`, then `0x8A` | Copy a page in the chip | `documented` [1] |

We found no driver that uses the last three commands directly.

For `0x50`, the driver reads the serial data register four times. Each read gives four bytes, with the first byte in bits 0 to 7. `inferred` from [3] For `0x90`, it reads the register one time for each ID byte and uses only the low byte. `inferred` from [2] and [3]

### Status of the chip

The command `0x70` gives one byte. The table is `documented` for a similar chip, the K9F5608U0C [6].

| Bit | Function |
|---|---|
| 0 | 1 shows an error in the last write or erase |
| 1 to 5 | 0 |
| 6 | 1 when the chip is ready, 0 when it is busy |
| 7 | 1 when writes are possible, 0 when the chip has write protection |

After an erase, `emc_sm.prx` 1.50 and the 1.50 IPL examine two bits. If bit 7 is 0, the error is `0x80230007`. If bit 0 is 1, the error is `0x80230004`. After a reset of the chip, the driver examines only bit 0. They do not examine bit 6. `inferred` from `emc_sm.prx` 1.50 and part 3 of the 1.50 IPL

Bit 7 follows bit 7 of the status register of the controller. `lfatfs.prx` 1.50 has a function for each value. It sets the bit in the controller, sends `0x70`, and compares bit 7 of the answer. If the value is not correct after 6 reads, the function returns the error `0x80270001`. `inferred` from `lfatfs.prx` 1.50 at `0xBAC4` and `0xBB44`

### Interrupt

The controller uses interrupt 20. `documented` [1] No source gives the function of the bits in its register. This table is `inferred` from the 1.50 IPL, part 3:

| Bits | Function |
|---|---|
| 0 | 1 shows the change from busy to ready. Write 1 to clear it |
| 1 | 1 shows the end of a DMA transfer. Write 1 to clear it |
| 8 | 1 enables the interrupt for the change to ready |
| 9 | 1 enables the interrupt for the end of a DMA transfer |

These steps are the reason for the table:

- At the start, the driver writes `0x303`. `documented` [3] This clears the old events and enables the two interrupts.
- If the chip is busy before a transfer, the IPL clears bits 0, 1 and 9 of the value that it read. This keeps the events and enables only the change to ready. If the chip becomes ready before the wait, the IPL writes 1 to bits 1 and 9.
- Before a transfer, it clears bits 0, 1 and 8 of the value that it read. This enables only the end of the transfer.
- The IPL can wait without an interrupt. It then waits until the two bits of a pair are 1, for example bits 1 and 9.
- The interrupt handler writes 1 to the low bit of each pair where the two bits are 1, and writes 1 to bits 8 and 9. This clears only the events that it handles.

An earlier version of this page had the opposite `guess`: the low bits stopped the interrupts, and the high bits showed the events. With that guess, the wait of the IPL never ends.

To verify this, read the register during a transfer on a console, and then write each bit separately.

### Spare data

The table shows the 16 bytes as they are in the chip.

| Bytes | Contents | Address | Evidence |
|---|---|---|---|
| 0 to 2 | ECC of the page data | `0x1FF00800` | `documented` [2] |
| 3 | Reserved | `0x1FF00803` | `documented` [2] |
| 4 | Block format. `0xFF` for the IPL and `0x00` for the flash file system | `0x1FF00900` | `documented` [3] |
| 5 | Block status. `0xFF` is a good block | `0x1FF00901` | `documented` [3] |
| 6 and 7 | Logical block number, with the high byte first | `0x1FF00902` | `documented` [3] |
| 8 to 11 | ID of the area. The IPL uses `38 4A C6 6D`. The flash file system uses 0, which is `verified` with [the dump of a PSP-1001](#test-with-a-dump-of-a-psp-1001) | `0x1FF00904` | `documented` [2] |
| 12 and 13 | ECC of bytes 4 to 11, in the low 12 bits | `0x1FF00908` | `documented` [2] |
| 14 and 15 | Reserved | `0x1FF0090A` | `documented` [2] |

As a little-endian word, the IPL ID is `0x6DC64A38`. The ID storage uses bytes 6 to 9 for its own data. `documented` [2]

### ECC

There are two different codes.

**The page ECC** has 3 bytes for 512 bytes of data. The controller calculates it. `documented` [2] It is a Hamming code of 24 bits for the full page. `verified` with [the dump of a PSP-1001](#test-with-a-dump-of-a-psp-1001)

To calculate the page ECC, read the 512 bytes as a little-endian number of 4096 bits. The index of a data bit has 12 bits. Each ECC bit is the parity of half of the data bits:

| ECC bits | Bit of the index |
|---|---|
| 0 and 1, 2 and 3, and so on to 16 and 17 | 3, 4, and so on to 11 |
| 18 and 19 | 0 |
| 20 and 21 | 1 |
| 22 and 23 | 2 |

The first bit of each pair is for the data bits with 0 in this index bit, and the second one is for those with 1. Spare byte 0 has the ECC bits 0 to 7. Spare byte 3 is 0. A page that has `0xFF` or `0x00` in all bytes has the ECC 0.

**The spare ECC** has 12 bits for bytes 4 to 11. The driver calculates it, not the controller. `inferred` from [2], `sceNandTransferDataFromNandBuf` The algorithm is also `verified` with [the dump of a PSP-1001](#test-with-a-dump-of-a-psp-1001)

To calculate the spare ECC, read the 8 bytes as a little-endian number of 64 bits. Each ECC bit is the parity of half of those bits. `documented` [3]

| ECC bit | Data bits with this index bit equal to 1 | ECC bit | Data bits with this index bit equal to 0 |
|---|---|---|---|
| 11 | Bit 5 of the index | 5 | Bit 5 of the index |
| 10 | Bit 4 of the index | 4 | Bit 4 of the index |
| 9 | Bit 3 of the index | 3 | Bit 3 of the index |
| 8 | Bit 2 of the index | 2 | Bit 2 of the index |
| 7 | Bit 1 of the index | 1 | Bit 1 of the index |
| 6 | Bit 0 of the index | 0 | Bit 0 of the index |

When the driver writes the spare ECC, it sets all bits above bit 11 to 1. `inferred` from [2] and [3]

### Areas of the chip

| Blocks | Pages | Contents | Evidence |
|---|---|---|---|
| 0 to 3 | 0 to 127 | Unknown. The boot ROM does not read them | `inferred` from [4] |
| From 4 | From 128 | The IPL area | `documented` [4] |
| From 48 | From 1536 | The ID storage. It contains data that identifies the console | `inferred` from [5] |
| From 64 | From 2048 | The flash file system | `documented` [3] |

We do not know the last block of the IPL area. It must be before block 48 if the ID storage starts there. `inferred` from [5]

### IPL area

The area contains one or more block tables, and the blocks of the IPL.

- The spare ID of each page is `0x6DC64A38`. `documented` [4]
- A block table is the first page of a block. The boot ROM uses the first correct table from page 128, in steps of 32 pages. `documented` [4]
- The table has 256 little-endian values of 16 bits. Each value is a physical block number. `documented` [4]
- On the console of [the dump of a PSP-1001](#test-with-a-dump-of-a-psp-1001), there are 8 equal tables, in the blocks 4 to 11. The table has the 8 blocks 16 to 23, and all values after them are 0. `verified` for this console
- These 8 blocks have space for 32 IPL blocks, and the IPL of 6.61 has 31. The last 4 KiB are `0xFF`, and their pages have no IPL ID. `verified` for this console
- One NAND block holds four IPL blocks of 4 KiB. Each IPL block has 8 pages in sequence. `documented` [4]
- Each IPL block is the input of KIRK command 1. See [kirk.md](kirk.md#data-layout-of-command-1). `documented` [4]

Thus the blocks of the IPL can be in any sequence, and a bad block is not a problem. The table of this console has the value 0 after its last block. The boot ROM does not use an end mark, because it stops at the entry point of the last IPL block. [boot.md](boot.md) shows the full start sequence.

### Timing

No source gives the times for the PSP. These numbers come from the data sheet of a different chip, the Samsung K9F5608U0C. [6] One source tells that the PSP-1000 with the TA-079 board has a Samsung K5E5658HCM, which is one part with the NAND and the main RAM. The same source tells that its protocol is almost equal to that of the K9F5608U0C. `documented` [7] We found no data sheet for the K5E5658HCM. Thus each number is `documented` for the K9F5608U0C, and a `guess` for the PSP.

| Operation of the chip | Typical | Limit |
|---|---|---|
| Move a page from the cells to the register of the chip | Not given | 10 µs maximum. The later K9F5608U0D has 15 µs [8] |
| Read one byte from this register | Not given | 50 ns minimum |
| Write one byte to this register | Not given | 45 ns minimum |
| Program a page | 200 µs | 500 µs maximum |
| Erase a block | 2 ms | 3 ms maximum |
| Reset while the chip reads, programs or erases | Not given | 5, 10 or 500 µs maximum |

From these numbers, a transfer of 528 bytes has these times. They are a `guess`, because the controller can be slower than the chip:

- A read: 10 µs + 528 × 50 ns = approximately 37 µs. This is approximately 14 MB/s.
- A write: 528 × 45 ns + 200 µs = approximately 224 µs.

The `guess` for the read also controls the speed of the emulator at the start of 1.50. The firmware reads a register until the page is ready, so a longer time gives more reads. The first 29 frames have more than 5 million of these accesses. See [the measurement](../speed.md#other-slow-frames-of-the-start).

We do not know if `0x1D101200` changes these times. [Measurement of the NAND time](nand-time.md) gives a proposal for a test on a console.

### Time in the drivers

The drivers show these facts about the time:

- After the command `0x50` and the address, the 1.50 IPL and the 1.50 driver read the serial data immediately. They do not examine the ready bit. Thus the controller must hold the CPU until the data is ready. `inferred` from part 3 of the 1.50 IPL
- This command must not cause the interrupt for the change to ready. The 1.50 driver does not wait for it, and the event then stays in its event flag. The next page read ends too early, and a different thread then stops the interrupt of the transfer. `inferred` from `emc_sm.prx` 1.50 and a run in the emulator

The first start of firmware 1.52 needs a NAND that is not too fast. `inferred` from its modules and runs in the emulator:

1. `lfatfs.prx` mounts `flash0` as read-only. A thread with a low priority does this work.
2. The updater of 1.52 also installs `change_flash_attr.prx`, which runs only in the first start. It removes this mount, and mounts `flash0` again for writes.
3. If a read takes no time, step 2 comes approximately 5,200,000 CPU cycles (24 ms) before the end of step 1. The mount then does not exist, so it is not removed. All writes give the error `0x8001001E`, and the module tries again with no end.

Before the emulator had these times, a temporary copy of it had the typical times for writes and erases. With 4, 25, 37 or 60 µs for a page read, the first start ended correctly. With 0 or 2 µs, it did not end. This does not give the real time, but it shows that the time is important.

With the [times that the emulator has now](nand-time.md), an unchanged emulator completes the first start of 1.52. See [the other versions](../targets.md#other-versions-that-we-tried).

### Loss of the power

A [sleep](../design.md#sleep) or a [power-off](../design.md#power-off) removes the power of the controller and of the chip. The chip keeps its pages. If this occurs during a write or an erase, the contents of the page or the block are not known. In the emulator, this is a fault. A read stops, and gives no data and no event. This is a `guess`. A [reset by syscon](syscon.md#reset-of-the-main-chip) does the same with the controller, but the chip keeps its power. We do not know if the chip then completes the write or the erase, so the emulator has the same fault.

## Differences between models

- The PSP-2000 and the PSP-3000 have 64 MiB. `documented` [1]
- From CPU version `0x00500000`, the driver writes `0x0B060309` to `0x1D101200`. `inferred` from [2], `sceNandInit2`
- From firmware 3.00, software scrambles the page data of some areas. The controller does not do this. `documented` [2]

### Scramble of the page data

These facts are from `boot2` of 6.61 on the emulated PSP-1000. `inferred` from its code and from a run

- The scramble is also active on the PSP-1000.
- A mask selects the partitions that have a seed. The mask is `0xD`, thus the partitions 0, 2 and 3. `flash1` is partition 1, so its pages are plain. The MBR and the extended boot records are also plain.
- Each partition with a scramble has two seeds. The first one is for its first block, and the second one is for all other blocks.
- The driver changes the data when it copies a page from the page buffer or to it. The spare data stays plain. If the seed is 0, the page also stays plain.

**Seeds.** L and H are the low and the high word of the [fuse ID](sysreg.md), and n is the number of the partition. All rotations have 32 bits.

| Seed | Value | If it is 0 |
|---|---|---|
| First block | L xor (H turned left by 2n) | A constant |
| Other blocks, n is not 3 | L xor (H turned right by 3n) xor `0x556D81FE` | `0x556D81FE` turned right by n |
| Other blocks, n is 3 | `0x3C22812A` | |

**Other versions.** The seed of the first block is the same in all versions of this table. For the other blocks, the driver `lfatfs.prx` has a different constant and a different rotation of H. `inferred` from the drivers in the updaters

| Firmware | Constant | Rotation of H | Seed of partition 3 |
|---|---|---|---|
| 3.00 to 3.03 | `0xFBFC21B8` | Left by 2n | The same calculation |
| 3.10, 3.11 | `0xFE4E483D` | Left by 2n | The same calculation |
| 3.30, 3.40 | `0x9B9D2561` | Left by 2n | The same calculation |
| 3.50 to 3.52 | `0xDF6238BA` | Left by 2n | `0x3C22812A` |
| 5.50 | `0x9232CA96` | Right by 2n | `0x3C22812A` |
| 6.00, 6.10, 6.20 | `0xCCB8E98B` | Right by 3n | `0x3C22812A` |
| 6.60, 6.61 | `0x556D81FE` | Right by 3n | `0x3C22812A` |

- A dump confirms the row of 6.61, but not its seed of partition 3. See [the dump of a PSP-1001](#test-with-a-dump-of-a-psp-1001).
- In the emulator, only 3.52, 5.50 and 6.61 confirm their rows with a start. No console confirms the row of 5.50, and we did not try it with a different rule. `boot2` of 3.52 has the same calculation as its driver, at `0x8861A810`.
- With the seed of 6.61, `boot2` of 3.52 cannot load the modules of its list. It then clears the main RAM and stops.
- We did not read the drivers of all other versions from 3.70 to 6.39. Our tools cannot unpack 4.01 and 5.03, or decrypt the drivers of 6.30, 6.35 and 6.39. The image tool refuses each version that is not in the table.

**Page.** The page has 32 groups of four words. The page number is the physical number in the NAND.

1. T is the seed turned right by 21. The first sum S is (page number turned right by 17) xor (7 * T).
2. The first plain group goes to the group (page number xor T) modulo 32 of the scrambled page. The next groups follow, and go back to group 0 after group 31.
3. For the plain words a, b, c and d, the scrambled words are a + S, b + S, c + S and d + S. After each word, S changes: S + a, S xor b, S - c, and S + d + T.
4. After each group, the 32 bits of S are in the reverse sequence.

`tools/nand_image.py` scrambles `flash0`, `flash2` and `flash3` from version 3.00, with the artificial fuse ID of the emulator. That 3.00 is the first version for the PSP-1000 is from [2]. The drivers agree: 2.80 has no such calculation, and 3.00 has it. 2.50 reads plain pages. With these pages, `boot2` of 6.61 accepts the boot sector, and opens and reads `/kd/pspbtcnf.bin`.

### Test with a dump of a PSP-1001

On 2026-12-29, we examined a NAND dump with spare data from the PSP-1001 of the owner. It has the official firmware 6.61. The dump is not in the project. We found the seeds from pages that have only zeros or only `0xFF`, and compared the seeds with each other. We did not calculate the fuse ID.

| Fact | Result | Label |
|---|---|---|
| Two seeds for each partition | All 780 solved pages of `flash0` and 125 of `flash2` agree. With these seeds, `flash0` is a correct FAT volume with 312 files | `verified` for `flash0` and `flash2` |
| Constant `0x556D81FE` | The two seeds of `flash0` differ by this value | `verified` |
| Rotations for `flash2` | Left by 4 for the first block, and right by 6 for the others. No different pair of rotations that are not 0 agrees | `verified`, if the seed has the form of the table above |
| Rotations 2n and 3n as a rule for each n | The values for n = 2 agree. One value cannot separate this rule from a different one | `inferred` |
| Physical page number | All solved pages agree | `verified` |
| Boot records and the boot sector of `flash1` | Plain | `verified` |
| Page ECC | Correct in all 49,216 pages of the boot records and `flash0`, and in all 512 pages of the tables and the IPL | `verified` |
| Spare ECC | Correct in all 61,440 pages of the logical blocks | `verified` |
| Pages of `flash3` | **Plain.** Only a boot sector and two other pages are not empty | `verified` for this console |

Thus the constant `0x3C22812A` of `flash3` stays `inferred`. The reason for its plain pages is a `guess`: the partition had its format before the scramble existed, and the firmware did not write to it after that. To answer this, compare `flash3` with a console on which the firmware wrote to it.

## What we do not emulate

The module is `crates/psp-core/src/nand`. Its input is a dump of 34,603,008 bytes, where the 16 spare bytes follow the data of each page.

- **Writes.** A write or an erase changes only the copy in the emulator, not the file of the user. The changes do not stay after the end of the program. A write with write protection is a fault. On a console, it possibly gives an error in the DMA status.
- **Erase.** An erase sets all bytes of the block to `0xFF`, also the spare data. An erase with write protection, or with an address that is not the first page of a block, is a fault.
- **Page ECC.** If control bit 17 is 1, a write puts the calculated [ECC](#ecc) in spare bytes 0 to 3. The device does not examine the ECC in a read, because we do not know what the controller does after an error. The DMA status is always 0, also when control bit 16 is 1.
- **Time.** The device uses the [typical times](#timing) of a similar chip. A page read uses the maximum time for the cells, because the data sheet gives no typical time.
- **Spare read.** After the command `0x50`, the first read of the serial data must hold the CPU for 10 µs. A device in the emulator cannot do this, so this time is absent and the data comes immediately. There is a [plan for later](../design.md#wait-of-the-cpu-for-a-device). The first 330 frames of 1.50 have approximately 4,000 such reads, thus 40 ms.
- **Work while the chip is busy.** A command, an address, a transfer or a controller reset is a fault. Only the command `0x70` is permitted. On a console, the command `0xFF` stops the operation, and the block or page then has incorrect data. `documented` [6]
- **Bad blocks.** Blocks do not fail. A dump supplies its own bad blocks.
- **Other registers and commands.** They are faults. The unknown register `0x1D101200` keeps only the value `0x0B040205`, which has no effect. All other values for it are faults. The device has the commands `0x50`, `0x60`, `0x70`, `0x90`, `0xD0` and `0xFF`.

The device uses these values, which a console can disprove:

- The chip ID is `0xEC`, `0x75`. It is one of the known IDs for 2048 blocks.
- `0x1FF00800` gives the ECC from the dump, as uOFW uses it.
- The chip is busy from the start to the end of a DMA transfer. This is a `guess`. A real chip is possibly ready while the controller moves the data.
- A transfer ends after the chip programmed the page. The driver examines the DMA status for a write error immediately after the end, so this is `inferred` from `emc_sm.prx` 1.50.
- The end of a DMA transfer gives no event for the change to ready. The driver would find an old event before its next operation. `inferred` from `emc_sm.prx` 1.50
- A DMA read changes the buffers at the end of the transfer. This is a `guess`.
- Command `0x70` gives bit 0 as 0, because the chip has no errors. Bit 6 is 0 while the chip is busy, and bit 7 follows bit 7 of the status register. The byte shows the time of the command, also if the program reads it later.
- After power-on, the control register is 0, writes are not permitted and the two interrupts are not enabled. This is a `guess`.

## Open questions

- **What is the value of control bit 16 after a reset?** Read the register in the first code that runs on a console.
- **Which value of status bit 7 permits writes?** The 1.50 IPL sets the bit before an erase, so we use 1. `inferred` from the 1.50 IPL, part 3. Read the bit on a console before and after the driver enables writes.
- **Does the controller correct a page with one incorrect bit?** Write a page with an incorrect ECC to an unused block. Read it with bit 16 set, and compare the data.
- **What does `0x1FF00800` contain after a read?** It is the ECC from the chip or the calculated ECC. The same test answers this.
- **What does the controller report for an erased page?** Read an erased page with bit 16 set.
- **How does the serial data register operate after `0x90`?** Read it as bytes and as words, and compare the results.
- **What is in blocks 0 to 3?** Examine a dump from the console of the owner. Do not commit it.
- **What does `0x1D101200` do?** Change it on a console and measure the time of a transfer.
- **Is the chip ready during a DMA transfer?** Part 3 of [Measurement of the NAND time](nand-time.md) answers this.
- **How long does a page read take?** Do the test in [Measurement of the NAND time](nand-time.md).

### Where the sources disagree

| Subject | First value | Second value |
|---|---|---|
| Status bit 7 | PSPTEK: 1 is protected [1] | iplsdk: 1 permits writes [3]. The uOFW driver agrees [2] |
| Control register | PSPTEK: read-only [1] | uOFW and iplsdk write it [2] [3] |
| Status register | PSPTEK: read-only [1] | uOFW writes bit 7 [2] |
| Size of the spare buffer | PSPTEK: 16 bytes [1] | Drivers use 12 bytes [2] [3] |
| `0x1FF00800` after a read | PSPTEK and iplsdk: the calculated ECC [1] [3] | uOFW returns it as spare bytes 0 to 3 [2] |
| Spare byte 14 | uOFW: reserved [2] | iplsdk: flags of the flash file system [3] |
| Bit 7 of the chip status | iplsdk: ready [3] | The data sheet of a similar chip: write protection [6]. The different error code of the drivers agrees |

## Sources

1. [PSPTEK](https://uofw.github.io/upspd/docs/hardware/PSPTEK.htm), "PSP NAND Flash Controller" and "PSP Interrupt Management Controller"
2. uOFW, [`src/kd/lowio/nand.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/lowio/nand.c)
3. iplsdk, [`src/emcsm`](https://github.com/DaveeFTW/iplsdk/tree/ca02f07c4e068fff84d3336d63d2db7b220e4bd5/src/emcsm) and [`src/lflash/lflash.c`](https://github.com/DaveeFTW/iplsdk/blob/ca02f07c4e068fff84d3336d63d2db7b220e4bd5/src/lflash/lflash.c)
4. uOFW, `src/preipl/payload.S`. The author of our boot ROM must not open it.
5. uOFW, [`src/kd/idstorage/idstorage.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/idstorage/idstorage.c)
6. Samsung, data sheet of the [K9F5608U0C](https://dtsheet.com/model/2169496), "Read Status Register Definition", "Program/Erase Characteristics" and "AC Characteristics for Operation"
7. [yet another PlayStationPortable Documentation](https://gigawiz.github.io/yapspd/html_chapters_split/chap3.html), "TA-079"
8. Samsung, data sheet of the [K9F5608U0D](https://dtsheet.com/model/2169535), "AC Characteristics for Operation"
