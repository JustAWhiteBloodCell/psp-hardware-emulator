# NAND image

This page gives the data that is necessary to make a NAND image for the PSP-1001. One tool makes an [image with only the IPL](#image-with-only-the-ipl). A second tool makes a [full image](#full-image) with `flash0`.

The emulator can also use a dump from a real console. Then a builder is not necessary.

The emulator does not write to the image. A separate file can keep the [changes](nand-changes.md).

## Parts

| Part | Blocks | Source | Status |
|---|---|---|---|
| IPL and block table | From 4 | The updater program | We have the IPL of 1.50 only |
| ID storage | From 48 | The console | Not in an updater |
| `flash0` | In the area from 64 | `DATA.PSAR` | We have it for 1.00 and 1.50 |
| `flash1`, `flash2` and `flash3` | In the area from 64 | The console | Not in an updater |

The block numbers come from the drivers in uOFW and iplsdk. `documented` [1] [2]

## IPL

The updater program of 1.50 contains seven `~PSP` modules. The module `IplUpdater` contains the IPL. `inferred` from the 1.50 updater

- The IPL has 55 blocks of 4 KiB. Each one is the input of KIRK command 1, with CMAC and without ECDSA.
- We decrypted all blocks. The CMAC values and the checksum chain are correct.
- The load address and the entry point are `0x040F0000`. The data has 213,488 bytes.
- The blocks are ready for the NAND. A builder adds the block table and the spare ID `0x6DC64A38`.
- The IPL reads one word of the boot ROM: the version word at `0xBFC00FFC`. It uses the sign of this word to select how it removes the ROM. We found no other read of the ROM in its first part.

The IPL has three parts:

| Part | Function |
|---|---|
| 1 | Removes the boot ROM and decompresses part 2 |
| 2 | Starts the main memory and other devices. It reads the ID storage. Then it decrypts part 3 with KIRK command 1 |
| 3 | Reads the start list and the modules from `flash0` |

The updater program of 1.00 contains only the modules `scePSAR_Driver` and `sceLflashFatfmt`. We looked for blocks with a correct header CMAC in this program, in its modules and in all files of the archive. There are none. Thus the 1.00 updater cannot give a full NAND image.

The only known source of an IPL for 1.00 is a dump of a console with that firmware. [The IPL of 1.50 refuses the files of 1.00](#the-ipl-of-150-refuses-the-files-of-100).

This tool gets the encrypted blocks:

```bash
python3 -I tools/updater_ipl.py firmware/updaters/NAME.PBP firmware/IPL_BLOCKS
```

It looks for the first correct block in the module `IplUpdater`, and stops after the block with an entry point. It refuses an IPL with a block that is not correct. It has the same limits for its output as the tool for the [modules](psp-module.md#tool). We used it with the updaters of 1.50, 1.51 and 1.52. From 2.00, the IPL is not in this module. It is the file `ipl/psp_ipl.bin` that the tool for the [archive](psar.md#tool) writes.

### The IPL of 1.50 refuses the files of 1.00

All facts here are `inferred` from the 1.50 IPL, and from runs in the emulator.

- Part 3 of the IPL has a list of eight modules that it refuses. Each entry has two values of 16 bytes. The IPL compares them with the bytes at `0xD4` and `0x140` of the header of a `~PSP` module.
- The eight modules are all from our 1.00 updater: `sysmem`, `loadcore`, `loadcorei`, `modulemgr`, `reboot`, `rebooti`, `sysreg` and `threadman`. No module of 1.50 is in the list.
- With the files of 1.00, the IPL refuses the first module, `sysmem.prx`. It does not relocate the module, but it jumps to its entry point `0x90EC`. There is no memory at this address, so the emulator stops.
- The IPL of 1.51 is equal to the IPL of 1.50. The IPL of 1.52 is different, but it stops at the same address. We did not examine its list.

Thus this combination does not operate, and a change of the list is a patch of the firmware. Do not do this.

### Image with only the IPL

This image is for the first start of the IPL in the emulator. It has no ID storage and no flash file system.

```bash
python3 -I tools/ipl_image.py IPL_BLOCKS firmware/nand/NAME.bin
```

`IPL_BLOCKS` is a file with the encrypted blocks of 4 KiB. The tool writes only into `firmware/nand` or `firmware/consoles/NAME`, and it does not write over a file.

| Blocks | Contents |
|---|---|
| 4 | The block table, in the first page |
| From 5 | The IPL blocks, four in each NAND block |
| All others | `0xFF` in all bytes, also in the spare data |

- Table entries after the last block are `0xFFFF`. This block is not in the chip, so a read there is a visible error. A [dump of a PSP-1001 with 6.61](../hardware/nand.md#test-with-a-dump-of-a-psp-1001) has the value 0 there.
- The pages of the table and of the IPL have a correct [page ECC](../hardware/nand.md#ecc). See [ECC](#ecc).

## Full image

This image has the IPL, the partition table and the files of `flash0`. `flash1` is formatted, but it has no files. The ID storage is also empty, but you can [add one](#id-storage-input).

```bash
python3 -I tools/nand_image.py IPL_BLOCKS FLASH0_FOLDER firmware/nand/NAME.bin
```

`FLASH0_FOLDER` is the folder `flash0` from `tools/psar.py extract`. The tool reads the new file again and compares the IPL and each file. It has the same limits for its output as the tool for the IPL.

From version 2.00, the tool also puts the [layer of the console](psp-module.md#layer-of-the-console) on the [modules that need it](psp-module.md#modules-that-need-the-layer). It uses the invented key of the emulated console. The tool reads the version from `vsh/etc/version.txt`, which the updater supplies. Up to 2.71, it reads the lists of the firmware. From 2.80, all encrypted modules get the layer, but not those of a custom firmware. Thus these modules in the image are different from those in the updater.

**An older image of 6.61.** An image from before this rule has the layer on only 73 files. It stays correct for a start with ARK-4, so you can keep that console. A start without a custom firmware needs a new image.

From version 3.00, the tool also [scrambles the pages](../hardware/nand.md#scramble-of-the-page-data) of `flash0`, `flash2` and `flash3`. The seed is different between versions, and the tool refuses a version with an unknown seed, for example 5.03.

The option `--flash1 FOLDER` puts the empty folders of `FOLDER` into `flash1`. The updaters of 2.00, 2.01, 2.50 and 6.61 give these folders, and those of 1.50 to 1.52 do not. A file there is an error. With them, these four versions start immediately with their first question. Without them, they show "Setting information is corrupted". `inferred` from [runs with and without the folders](../setup.md#folders-of-flash1) in the emulator. In one run of 6.61 without the folders, the picture stayed black after a press of the circle button. See [Repair with 6.61](#repair-with-661).

| Contents | First logical block | Blocks |
|---|---|---|
| MBR | `0x000` | 1 |
| Extended boot record of `flash0` | `0x002` | 1 |
| `flash0`, FAT12 | `0x003` | `0x5FF` |
| Extended boot record of `flash1` | `0x602` | 1 |
| `flash1`, FAT12 with no files | `0x603` | `0xFF` |

From version 3.00, the image has two more partitions:

| Contents | First logical block | Blocks |
|---|---|---|
| Extended boot record of `flash2` | `0x702` | 1 |
| `flash2`, FAT12 with no files | `0x703` | `0x3F` |
| Extended boot record of `flash3` | `0x742` | 1 |
| `flash3`, FAT12 with no files | `0x743` | `0x3D` |

We selected these values before we had a dump. [Differences from a console](#differences-from-a-console) tells which ones are not equal:

- The first blocks agree with the [partition table](#partition-table) of a console. The sizes leave one block for each extended boot record. This is a `guess`. With a third record at `0x702`, 125 blocks remain. That is 1.95 MiB, which agrees with the space for `flash2` and `flash3`.
- `flash2` with its record has 1 MiB. This is `verified` with the dump. `flash3` has the remaining blocks.
- An image before version 3.00 has no `flash2` and no `flash3`. A console probably has them with each version, because the updater does not write the table. The versions that we tried start without them.
- 6.61 needs `flash2`. A thread of `lfatfs.prx` opens `lflash0:0,2` and asks for its volume data. If the partition is absent, the open function of the driver ignores the error, and the driver then reads the address 4. `inferred` from `lfatfs.prx` 6.61 and from a run
- `flash1` has the same [FAT parameters](#fat-parameters) as `flash0`. The updater does not format `flash1`, so a new console probably has a formatted one. This is a `guess`. The firmware [cannot repair](#repair-of-flash1) a `flash1` with no format.
- Both partitions have type 1. This is `verified` with the same dump.
- All 1920 logical blocks have a number in the spare data, also the empty ones. If a number is absent, the IPL [writes a block](#start-of-the-flash-driver).
- Each page has a correct [page ECC](../hardware/nand.md#ecc). Spare bytes 8 to 11 of the logical blocks are 0.
- An older image has `0xFF` in the page ECC and in spare bytes 8 to 11. It still starts, and a new image is not necessary.
- All files have the date 1980-01-01, so equal files always give an equal image.

### Differences from a console

We compared our image of 6.61 with the [dump of a PSP-1001 with 6.61](../hardware/nand.md#test-with-a-dump-of-a-psp-1001) on 2026-12-29. These facts are `verified` for this console:

| Subject | Console | Our image |
|---|---|---|
| First blocks and types of the four partitions | | Equal |
| Sizes of `flash0`, `flash1` and `flash2` | | Equal |
| Size of `flash3` | `0x3B` blocks. The last two logical blocks are in no partition | `0x3D` blocks |
| Pages of `flash3` | Plain. See the [open question](#open-questions) | Scrambled |
| Page ECC, spare bytes 0 to 3 | The correct ECC, and then 0 | The same rule |
| Spare bytes 4 to 15 of the logical blocks | | Equal |
| Block tables of the IPL | 8, in the blocks 4 to 11 | 1, in block 4 |
| Blocks of the IPL | 16 to 23 | 5 to 12 |
| Table entries after the last block | 0 | `0xFFFF` |

## Flash file system

The area has a table of partitions and FAT partitions. The names `lflash0:0,0` to `lflash0:0,3` are the partitions for `flash0` to `flash3`.

- The PSP-1000 has 4 segments. Each one has 496 physical blocks and 480 logical blocks of 16 KiB. This gives 30 MiB for data. `documented` [2]
- The spare data of each block contains its logical block number. `documented` [2]
- The files for `flash0` need a maximum of 15.2 MiB, with clusters of 16 KiB.

### Partition table

The driver `lfatfs.prx` reads the table from the NAND. It contains no fixed sizes, so a builder can select them. All facts in this list are `inferred` from `lfatfs.prx` 1.50.

- Logical sector 0 contains an MBR with four entries. The mark `0xAA55` is at offset `0x1FE`.
- The driver ignores the types 0, 5 and `0xF` as partitions. Types 5 and `0xF` start a chain of extended partitions.
- The start of a partition in the chain is relative to its extended boot record. The next record is relative to the first one.
- The driver reads a maximum of 16 partitions.
- If the mark is absent, or if sector 0 is a FAT boot sector, the driver uses the full area as one partition.

The updater does not write this table. It formats only `flash0`, so the other partitions keep their contents. `inferred` from the 1.50 updater

These are the sizes in a real console. We read them only in the search summary of a wiki [3], because the page refuses automated access. The [dump of a PSP-1001 with 6.61](../hardware/nand.md#test-with-a-dump-of-a-psp-1001) agrees with the first blocks. It also has `flash2` at `0x703` with `0x3F` blocks and `flash3` at `0x743` with `0x3B` blocks.

| Contents | First logical block | Size | Evidence |
|---|---|---|---|
| MBR | `0x000` | | `documented` [3] |
| Extended boot record | `0x002` | | `documented` [3] |
| `flash0`, FAT12 | `0x003` | 24 MiB | `documented` [3] |
| `flash1`, FAT12 | `0x603` | 4 MiB | `documented` [3] |
| `flash2` and `flash3` | Unknown | The remaining space is approximately 1.95 MiB | `inferred` from the rows above |

### Start of the flash driver

Part 3 of the IPL contains a flash driver. It examines all blocks of the area at each start. All facts in this section are `inferred` from the 1.50 IPL.

1. It ignores a block if spare byte 5 is not `0xFF`, or if bit 7 of spare byte 14 is 0.
2. It stops in an endless loop if bits 5 and 6 of spare byte 14 are not 1.
3. It reads the logical block number. If the number is not in the range of the segment, it **erases the block** and adds it to a list of free blocks. An empty block has the number `0xFFFF`.
4. If two blocks have the same number, it erases one of them. Bit 4 of spare byte 14 is 0 in a block that has a newer copy.
5. If a segment then has no free block, it stops in an endless loop.
6. It writes a new block for each logical number that is absent.

A segment has 496 physical blocks and 480 logical blocks. Thus an image with all logical blocks has 16 free blocks in each segment, and the IPL erases 64 blocks at each start. An erase that gives an error does not add the block to the list. **The emulated NAND must accept the erase commands, or the IPL stops at step 5.** If all logical numbers are in the image, step 6 does not write.

The driver does not examine spare byte 4 in these steps.

### FAT parameters

The updater formats `flash0` with no options, so these values are the defaults of `sceLflashFatfmt`. All of them are `inferred` from this module in the 1.50 updater.

| Parameter | Value |
|---|---|
| Sector | 512 bytes |
| Cluster | 32 sectors, which is one NAND block |
| Reserved sectors | 32. The default is 1, and the module rounds it up to a cluster |
| Number of FATs | 2 |
| Size of each FAT | Rounded up to a cluster. It is 32 sectors for `flash0` |
| Entries in the root folder | 512 |
| Media byte | `0xF8` |
| Sectors in a track, and heads | 32 and 64 |
| Volume number | 0 |
| Volume label | `NO NAME` |
| OEM name | `FATFMT-0` |
| Type | FAT12 for fewer than 4085 clusters. If not, FAT16 |
| Hidden sectors | The driver supplies this value. The module uses 0 if the driver gives an error |

Thus the data of `flash0` starts at sector 128 of the partition.

### File names

The FAT code in the IPL finds a file in two steps. `inferred` from the 1.50 IPL

1. It compares the name with the long names (VFAT). Upper and lower case must be the same. The checksum of the short name must be correct.
2. If this finds nothing, it changes the name to upper case and compares it with the short names. This step operates only for names that fit in 8 and 3 characters.

Thus `interruptman.prx` needs a long name. The tool writes a long name for each name that is not an upper-case short name.

`vshmain.prx` contains a function that formats `flash1`. It starts the format module with `lflash0:0,1`, and then it makes the folders `dic`, `registry`, `vsh` and `vsh/theme`. The next section tells what starts it. `inferred` from `vshmain.prx` 1.50

### Repair of flash1

If `vshmain.prx` cannot read the registry, it shows the message "Setting information is corrupted". The circle button sets a parameter and starts the system again. `vshmain.prx` then repairs `flash1`, and starts the system one more time. It also does the repair if START, SELECT, TRIANGLE and SQUARE are pressed at its start. All facts of this section are `inferred` from `vshmain.prx` 1.50 and from runs of the emulator.

1. It removes the registry in `flash1:/registry/system`.
2. It removes `flash1:/dic/atokl0.dat`. The error `0x80010002` (no file) is permitted. Each other error stops the repair.
3. It removes the assignment of `flash0:` and `flash1:`, and starts the format module from `flash0:`.
4. It assigns the two names again, and makes the folders.

If `flash1` has no format, step 2 gives the error `0x80020321` (no device). The repair then stops and writes nothing, and the message comes again after each start.

In our run with a formatted `flash1`, step 3 did not format it. The load of the module gave `0x80020321`, because `flash0:` had no assignment. `vshmain.prx` ignores this error, and step 4 was successful. We do not know if a console does the same.

After the repair, `vshmain.prx` makes a new registry and shows "Initial Setup".

### Table of the blocks

The flash driver of 6.61 is in `lfatfs.prx`. It has a table with the place of each logical block. All facts in this section are `inferred` from the code of this module.

- The table has one number of 16 bits for each of the 1920 logical blocks, thus 3840 bytes. The number is the physical block, counted from block 64. `0xFFFF` means that the logical block is absent.
- For an absent block, a write gives the error `0x80270001`, and the driver writes nothing.
- To change a block, the driver takes a free block, writes it, and then erases the old one. **The free block is in the segment of the old physical number. The driver does not use the logical number for this.**
- At its start, the driver asks a function of the kernel for data from the program before it. This data has the address of a complete table. If the data is not correct, the driver reads the spare data of all blocks and makes the table itself.
- The check of this data is a sum. For the table, it adds the first number again and again, and it never reads the other numbers. Thus the driver accepts a table with damage after its first number.

### Repair with 6.61

Do not start this repair with 6.61 and ARK-4 in the emulator. It destroys the partition table. This is the sequence, `inferred` from the code of the modules, from the log of one run, and from its saved states:

1. The circle button starts the system again. Before this, `lfatfs.prx` writes its table to the start of the scratchpad, at `0x00010000`.
2. The new `lfatfs.prx` copies this table. All its numbers are correct at this time.
3. Near the end of the start, `init.prx` fills the 16 KiB of the scratchpad with 0. `modulemgr.prx` keeps the address of the data.
4. `vshmain.prx` closes the partitions and starts the format of `flash1`, and then that of `flash2`. The flash driver starts again and reads the empty table.
5. The driver accepts this table. In our image, logical block 0 is in physical block 64, so the first number was 0 before, and the sum does not change.
6. Each logical block now has the old number 0, which is block 64 in segment 0. Thus the driver writes to free blocks of segment 0, and not of segment 3. In the log, the logical blocks `0x603` to `0x606` of `flash1` went to the physical blocks 544 to 547. Then the driver started again and read the empty table one more time. It erased these four blocks, and wrote `0x703` to `0x706` of `flash2` there.
7. The log has eight erases of block 64, one for each of these writes. It is the old block for the driver. The first erase removes logical block 0 with the partition table.
8. The system starts a second time. Its restart code cannot read `flash0`, with the error `0x80010005`, and stops with `break`. The emulator then stops with an error, because the CPU runs out of the RAM.

The window stays open after this stop. This is probably the black picture. `guess`

These are the limits of this result:

- **ARK-4 is active in this system.** At that time, the official 6.61 did not start alone in the emulator, so there is no direct comparison. The logged writes and erases came only through modules of Sony. In the memory, the code of `lfatfs.prx`, `init.prx`, `lowio.prx` and the format module was equal to that in the files of the updater. ARK-4 changed `vshmain.prx` and `modulemgr.prx`, but we found no change in the functions of this sequence. We could not compare its changed restart code with the original one. Thus an indirect effect of ARK-4 is possible.
- **We do not know if a console has the same fault.** If its first number is not 0, the check fails, and the driver makes a correct table from the NAND. `inferred` from the code, but we did not run it. If the first number is 0, a console can have this fault. `guess` The test is this repair on a console with the first number 0 and no folders in `flash1`. It can destroy the partition table of that console. The place of logical block 0 in a real console is also not known.
- **We did not start the console again with the damaged data.** It probably does not get to the menu. `guess`

### ECC

- **Page data.** The IPL and `emc_sm.prx` do not calculate the ECC. They set bit 16 of the NAND control register and examine the DMA status after each page. If the status is not zero, the read has an error. `inferred` from the 1.50 IPL, and from the register accesses of `emc_sm.prx`
- **Spare data.** The IPL calculates the ECC of 12 bits and compares it. An error that it cannot correct stops the read. `inferred` from the 1.50 IPL

Thus the algorithm of the page ECC is in the hardware, and the firmware does not show it. A dump gave us the [algorithm](../hardware/nand.md#ecc). The emulated controller decides the DMA status. It does not examine the page ECC, so an image with an incorrect one also starts. The builder writes the two codes.

## ID storage

The ID storage is a set of leaves. A leaf is a page of 512 bytes with a number of 16 bits. An index of two pages gives the number of each page. `documented` [1]

- On the PSP-1000, the pages are not scrambled. `documented` [1]
- The IPL examines the spare data of the first page of each block, from page 1536 to page 2047. `inferred` from the 1.50 IPL

These are the spare bytes that the IPL needs for the index. All are `inferred` from the 1.50 IPL.

| Byte | Value |
|---|---|
| 5 | `0xFF`, a good block |
| 6 | `0x73` |
| 7 | Not zero |
| 8 | 0 or 1 |
| 9 | 0 or 1. A larger value makes the storage read-only |
| 12 and 13 | A correct spare ECC |

### Index

These facts are `documented` [1].

- The storage has 16 blocks from block 48. The index is in the first two pages of one block.
- The index has 512 values of 16 bits. Value N is the leaf number in page N of the storage.
- `0xFFFF` is a free page, `0xFFF5` is a page of the index block, and `0xFFF0` is a page of a bad block. The largest leaf number is `0xFFEF`.
- The spare bytes 6 to 9 of the index pages are `73 01 01 01`.

### ID storage input

The tool for the [full image](#full-image) can add the ID storage of a console:

```bash
python3 -I tools/nand_image.py IPL_BLOCKS FLASH0_FOLDER firmware/nand/NAME.bin --id-storage FILE
```

`FILE` is `idStorage.bin` from the program Universal-Flash-Dumper. It has 320 sectors of 512 bytes. Sector N is for leaf N.

**The image then identifies a console. Do not share it.** The tool does not show the data.

- **Absent leaves.** The dumper does not examine the result of a read, and it uses one buffer for all leaves. Thus an absent leaf repeats the sector before it. `inferred` from `flash_dumper.c`, function `dump_idStorage`. The tool ignores each sector that is equal to the sector before it. It also ignores sectors of zeros at the start of the file.
- **A limit of this rule.** If a console has two leaves in sequence with equal data, the tool ignores the second one. The file cannot show the difference.
- **Other leaves.** The file does not contain leaves above `0x13F`.
- **Position.** The index is in block 48 and the leaves start in block 49. A real console can have a different sequence. The index gives the page, so this is not important.
- **Spare data of a leaf.** Bytes 4 to 11 are `0xFF`, with a correct ECC. This is a `guess`.

### Region table

The UMD driver needs a region table, or it does not start a [disc](../hardware/umd.md#disc). The table starts at offset `0x8C` of leaf `0x102` and continues in the next leaves. The other parts of these leaves are different in each console. All facts of this section are `inferred` from `umdman.prx` and `chkreg.prx` of 1.50.

| Offset in the table | Size | Contents |
|---|---|---|
| 0 | 4 | A number N. The table has P = 5 x N / 6 pairs |
| 4 | 32 | Unknown. The two modules do not read these bytes |
| 36 | 8 x P | The pairs: region code and flags. `umdman` ignores the first pair |
| 36 + 8 x P | 16 x P | A value of 16 bytes for each pair. The UMD controller uses it |
| 36 + 24 x P | 16 | Unknown |

- `umdman` reads as many leaves as the table needs. The formula for its size is 52 + 20 x N, so N is a multiple of 6.
- `chkreg` always reads the leaves `0x102` to `0x106`. If one is absent, it reads the backup, which has a number that is larger by `0x20`. The pair with code 1 and flags 0 ends its search.

The tool for the [full image](#full-image) can make this table with no dump of a console:

```bash
python3 -I tools/nand_image.py IPL_BLOCKS FLASH0_FOLDER firmware/nand/NAME.bin --invented-regions
```

The table then has all [region codes](../hardware/umd.md#region-codes). Write one or more codes after the option to select them, for example `--invented-regions 0x0F`. All other bytes of the leaves are 0, so there is no certificate and no value of a console. The emulator does not use the values of 16 bytes.

### Invented certificate

Leaf `0x100` has a [certificate](../hardware/kirk.md#effects-of-command-18-in-150) at the offset `0x38`, and leaf `0x120` is its backup. `chkreg` takes the code of the console from it. All numbers have the high byte first.

| Offset in the certificate | Contents | Our value | Evidence |
|---|---|---|---|
| 2 | Company | 1 | `documented` [4] |
| 4 | Product. `update_plugin` subtracts 3 and gets the region: 0 is Japan, and 1 is North America | 4 | The position is `inferred` from `chkreg.prx` 1.50, and the regions are `documented` [4] |
| 6 | Mainboard. 1 is TA-079 or TA-081 | 1 | The position is `inferred` from `chkreg.prx` 1.50, and the value is `documented` [4] |
| 8 | Factory, in bits 2 to 7 | 0 | `inferred` from `chkreg.prx` 1.50. The value is a `guess` |

The option `--invented-certificate` writes this code, together with `--invented-regions`. All other bytes are 0: there is no serial number, no key and no signature. No console accepts this certificate, so the emulator needs its option `--accept-certificates`.

### Leaves that the IPL reads

The IPL reads leaves 4, 5 and 6, with 512 bytes each. We found no use of the ID storage in part 3. `inferred` from the 1.50 IPL

| Leaf | First word | If the first word is incorrect |
|---|---|---|
| 4 | `0x4272796E` | The IPL does not send the data |
| 5 | `0x436C6B67` | The IPL does not send the data |
| 6 | `0x4D446472` | The IPL uses fixed values for the main memory |

The IPL first clears its buffers. It does not examine the result of the three reads. If the index is absent, it calls its function for the message "ID storage is unformated" and continues. Thus an empty ID storage does not stop part 2. We did not run it. `inferred` from the 1.50 IPL

**A partial leaf is a risk.** If the first word of leaf 4 or 5 is correct, the IPL sends the data to other devices. If this gives an error, the IPL stops in an endless loop. Thus an empty storage is the best first test. `inferred` from the 1.50 IPL

### Leaves that the modules read

We found these numbers in calls with a fixed number. The search is static, so it can miss some. All rows are `inferred` from the modules of 1.00 and 1.50.

| Module | Leaves |
|---|---|
| `power` | 4 |
| `mgr` | `0x40` and others |
| `usb` | `0x41` and others |
| `usbstor` | `0x43` |
| `wlan` | `0x44` and `0x45` |
| `memab` | `0x100` and others |
| `openpsid` | `0x101`, `0x102` and others |
| `umdman` | `0x102` and others |
| `chkreg` 1.50 | `0x100` and `0x120` |
| `chkreg` 1.00 and `vshbridge` | Unknown |

This data is different in each console. Examples are the MAC address, the region and the certificates. A builder must use invented values, or the user must supply a dump. Certificates have signatures, so an invented one is not correct. We do not know which modules then stop the start sequence.

## Other data of the console

- **Fuse ID.** The driver of the ID storage reads it. The PSP-1000 driver then does not use it for the pages.
- **Registry.** `registry.prx` keeps the system settings in `flash1`. `vshmain.prx` makes a new one after the [repair](#repair-of-flash1).

## Open questions

- **Must `flash3` have plain pages and `0x3B` blocks?** The reason for its [plain pages](../hardware/nand.md#test-with-a-dump-of-a-psp-1001) on one console is a `guess`, and the driver of 6.61 has a seed for `flash3`. On 2026-12-29 we started 6.61 two times with an image of this form. All 55 pictures were equal to those of our usual image, and the firmware wrote nothing to `flash3`. Thus the trial shows no difference, and the tool keeps its form. Find a program of the firmware that uses the files of `flash3`, and compare its results with the two forms.
- Which modules stop the start sequence if the ID storage is empty? Start 1.50 in the emulator, and log each leaf number and result.
- Does a console format `flash1` during the repair? Put an unknown file in `flash1`, start the repair and look for the file.

## Sources

1. uOFW, [`src/kd/idstorage/idstorage.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/idstorage/idstorage.c)
2. iplsdk, [`src/lflash/lflash.c`](https://github.com/DaveeFTW/iplsdk/blob/ca02f07c4e068fff84d3336d63d2db7b220e4bd5/src/lflash/lflash.c)
3. PSP Developer wiki, [NAND Flash Memory](https://psdevwiki.com/psp/NAND_Flash_Memory)
4. uOFW, [`include/chkreg.h`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/include/chkreg.h) and [`include/openpsid_kernel.h`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/include/openpsid_kernel.h)
