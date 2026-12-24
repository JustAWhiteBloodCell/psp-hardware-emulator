# NAND image

This page gives the data that is necessary to make a NAND image for the PSP-1001. There is no image builder yet.

The emulator can also use a dump from a real console. Then a builder is not necessary.

## Parts

| Part | Blocks | Source | Status |
|---|---|---|---|
| IPL and block table | From 4 | The updater program | We have the IPL of 1.50 only |
| ID storage | From 48 | The console | Not in an updater |
| `flash0` | In the area from 64 | `DATA.PSAR` | We have it for 1.00 and 1.50 |
| `flash1`, `flash2` and `flash3` | In the area from 64 | The updater makes them empty | The contents are not known |

The block numbers come from the drivers in uOFW and iplsdk. `documented` [1] [2]

## IPL

The updater program of 1.50 contains seven `~PSP` modules. The module `IplUpdater` contains the IPL. `inferred` from the 1.50 updater

- The IPL has 55 blocks of 4 KiB. Each one is the input of KIRK command 1, with CMAC and without ECDSA.
- We decrypted all blocks. The CMAC values and the checksum chain are correct.
- The load address and the entry point are `0x040F0000`. The data has 213,488 bytes.
- The blocks are ready for the NAND. A builder adds the block table and the spare ID `0x6DC64A38`.
- The IPL reads one word of the boot ROM: the version word at `0xBFC00FFC`. It uses the sign of this word to select how it removes the ROM. We found no other read of the ROM in its first part. We did not examine all of the second part.

The updater program of 1.00 contains only the modules `scePSAR_Driver` and `sceLflashFatfmt`. We looked for blocks with a correct header CMAC in this program, in its modules and in all files of the archive. There are none. Thus the 1.00 updater cannot give a full NAND image.

These are the possible sources of an IPL for 1.00:

- A dump of a console with firmware 1.00.
- The IPL of 1.50 with the files of 1.00. We do not know if this combination operates. A test in the emulator can answer this.

## Flash file system

The area has a table of partitions and four FAT partitions. The updater makes the partitions with `sceLflashFatfmt`, which supports FAT12 and FAT16. `inferred` from the 1.50 updater

- The PSP-1000 has 4 segments. Each one has 496 physical blocks and 480 logical blocks of 16 KiB. This gives 30 MiB for data. `documented` [2]
- The spare data of each block contains its logical block number. `documented` [2]
- Logical sector 0 contains an MBR. The partitions are in it, or in a chain of extended partitions. `documented` [2]
- The files for `flash0` need a maximum of 15.2 MiB, with clusters of 16 KiB.

We do not know the size, the start and the FAT parameters of each partition. The program and the module `lfatfs.prx` can give them.

## ID storage

The ID storage is a set of pages of 512 bytes. Each page has a number of 16 bits. An index page pair gives the number of each page. `documented` [1]

- The driver looks for the index in the 512 pages from page 1536. It uses the spare data of the first page of each block. `documented` [1]
- On the PSP-1000, the pages are not scrambled. `documented` [1]
- The 1.50 IPL also reads the ID storage, because it contains messages about it. `inferred` from the 1.50 IPL

In the firmware of 1.00 and of 1.50, these modules use the ID storage driver: `chkreg`, `memab`, `mgr`, `openpsid`, `power`, `umdman`, `usb`, `usbstor`, `vshbridge` and `wlan`. `inferred` from the names in the modules

This data is different in each console. Examples are the MAC address, the region and the certificates. A builder must use invented values, or the user must supply a dump. Some pages have signatures. We do not know which of them the start sequence examines.

## Other data of the console

- **Fuse ID.** The driver of the ID storage reads it. The PSP-1000 driver then does not use it for the pages.
- **Registry.** `registry.prx` keeps the system settings in `flash1`. We do not know if it makes a new registry when `flash1` is empty.

## Open questions

- Which pages of the ID storage do the IPL and the kernel read? Log the page numbers in the emulator.
- What do the IPL and the kernel do if the ID storage has no index? Start the 1.50 IPL with an empty area.
- What are the FAT parameters of the four partitions? Examine the calls of the updater to `sceLflashFatfmt`.
- Does the driver examine the page ECC? If it does, the builder needs the algorithm.

## Sources

1. uOFW, [`src/kd/idstorage/idstorage.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/idstorage/idstorage.c)
2. iplsdk, [`src/lflash/lflash.c`](https://github.com/DaveeFTW/iplsdk/blob/ca02f07c4e068fff84d3336d63d2db7b220e4bd5/src/lflash/lflash.c)
