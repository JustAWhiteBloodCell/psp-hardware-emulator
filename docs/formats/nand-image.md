# NAND image

This page gives the data that is necessary to make a NAND image for the PSP-1001. There is no full image builder yet. One tool makes an [image with only the IPL](#image-with-only-the-ipl).

The emulator can also use a dump from a real console. Then a builder is not necessary.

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

These are the possible sources of an IPL for 1.00:

- A dump of a console with firmware 1.00.
- The IPL of 1.50 with the files of 1.00. We do not know if this combination operates. A test in the emulator can answer this.

### Image with only the IPL

This image is for the first start of the IPL in the emulator. It has no ID storage and no flash file system.

```bash
python3 -I tools/ipl_image.py IPL_BLOCKS firmware/nand/NAME.bin
```

`IPL_BLOCKS` is a file with the encrypted blocks of 4 KiB. The tool writes only into `firmware/nand`, and it does not write over a file.

| Blocks | Contents |
|---|---|
| 4 | The block table, in the first page |
| From 5 | The IPL blocks, four in each NAND block |
| All others | `0xFF` in all bytes, also in the spare data |

- Table entries after the last block are `0xFFFF`. This block is not in the chip, so a read there is a visible error. The value in a real chip is unknown.
- The page ECC of all pages is `0xFF`, because its algorithm is unknown. See [ECC](#ecc).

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

These are the sizes in a real console. We read them only in the search summary of a wiki [3], because the page refuses automated access. Compare them with a dump.

| Contents | First logical block | Size | Evidence |
|---|---|---|---|
| MBR | `0x000` | | `documented` [3] |
| Extended boot record | `0x002` | | `documented` [3] |
| `flash0`, FAT12 | `0x003` | 24 MiB | `documented` [3] |
| `flash1`, FAT12 | `0x603` | 4 MiB | `documented` [3] |
| `flash2` and `flash3` | Unknown | The remaining space is approximately 1.95 MiB | `inferred` from the rows above |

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

`vshmain.prx` contains a function that formats `flash1`. It starts the format module with `lflash0:0,1`, and then it makes the folders `dic`, `registry`, `registry/system`, `vsh` and `vsh/theme`. We do not know what starts this function. `inferred` from `vshmain.prx` 1.50

### ECC

- **Page data.** The IPL and `emc_sm.prx` do not calculate the ECC. They set bit 16 of the NAND control register and examine the DMA status after each page. If the status is not zero, the read has an error. `inferred` from the 1.50 IPL, and from the register accesses of `emc_sm.prx`
- **Spare data.** The IPL calculates the ECC of 12 bits and compares it. An error that it cannot correct stops the read. `inferred` from the 1.50 IPL

Thus the algorithm of the page ECC is in the hardware, and the firmware does not show it. The emulated controller decides the DMA status. If it does not examine the page ECC, the builder does not need the algorithm. The builder must write a correct spare ECC. Its algorithm is known.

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
- **Registry.** `registry.prx` keeps the system settings in `flash1`. We do not know if it makes a new registry when `flash1` is empty.

## Open questions

- Which modules stop the start sequence if the ID storage is empty? Start 1.50 in the emulator, and log each leaf number and result.
- Does the firmware make a new registry and format `flash1` if it is empty? The same test answers this.
- What are the sizes of `flash2` and `flash3`, and the types of all partitions? A dump answers this.
- What is the algorithm of the page ECC? A dump with spare data can answer this. We need it only if the emulated controller examines the ECC.

## Sources

1. uOFW, [`src/kd/idstorage/idstorage.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/idstorage/idstorage.c)
2. iplsdk, [`src/lflash/lflash.c`](https://github.com/DaveeFTW/iplsdk/blob/ca02f07c4e068fff84d3336d63d2db7b220e4bd5/src/lflash/lflash.c)
3. PSP Developer wiki, [NAND Flash Memory](https://psdevwiki.com/psp/NAND_Flash_Memory)
