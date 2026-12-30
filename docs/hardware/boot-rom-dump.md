# Dump of the boot ROM

## Summary

Firmware from 2.60 needs the exact bytes of the [boot ROM](boot-rom.md). [Boot sequence](boot.md#why-the-boot-rom-is-important) tells why. This page compares the methods to get them from your own PSP-1001 with custom firmware (CFW) for 6.60.

**We did method A on 2026-12-29.** Our [dump program](../rom-dump.md) made two equal dumps on one PSP-1001, and the official 6.61 starts with them. [Dump your boot ROM](../dump-your-boot-rom.md) has the steps. We did not do the methods B, C and D. The facts about them come from public pages.

- A program that runs in the CFW cannot read the boot ROM.
- A different IPL can read it, before the CPU reset that removes it.
- The method with the smallest risk for the NAND starts this IPL from a Memory Stick. It needs a service battery, or a PC that acts as one.

## Why a usual program is not sufficient

- The boot ROM is at `0x1FC00000` only until the first CPU reset. The IPL of 1.50 does this reset at its start. `documented` [1]
- After the reset, the same address shows the shared RAM. Thus a program can read 4 KiB there, but these are not the boot ROM. `inferred` from [1]
- We know no register that shows the boot ROM again. It is a `guess` that there is none.
- The new cIPL of ARK-4 also starts after the ROM is gone. `documented` [2] A different project tells the same: its IPL for all models has no access to the boot ROM. `documented` [3]

Thus the IPL must be of the classic type. The boot ROM of the PSP-1000 accepts it. `documented` [2]

## Methods

| Method | What it changes | Risk for the console |
|---|---|---|
| A. An IPL from the Memory Stick, with a service battery | The battery and the Memory Stick | Low for the NAND, if the IPL does not write it |
| B. As A, but a PC acts as the battery | The Memory Stick | As A, and also a risk from incorrect wires |
| C. An IPL in the NAND | The IPL area of the NAND | **High.** After an error, the console does not start |
| D. A file from a different person | Nothing | None for the console, but do not use it |

The risk values are `inferred` from what each method changes.

### A. Service battery

1. The boot ROM reads GPIO pin 4. If it is high, the ROM loads the IPL from the Memory Stick and not from the NAND. `documented` [1]
2. A service battery causes this. People also call it a Pandora battery or JigKick battery. `documented` [4]
3. The IPL copies the 4 KiB from `0xBFC00000` to a file on the Memory Stick.

One project has the source code for such an IPL: `ML_BIOS_DUMPER` in PSP_IPL_SDK, from 2007, with the license GPL-2.0. It reads `0x1000` bytes and writes one file with a FAT driver. Its main file has no write to the NAND. `documented` [4] We did not examine all of its code, and we did not run it.

These facts are important:

- With a changed battery, the console cannot start in the usual way. Thus use a second battery. `documented` [4]
- A program on a PSP changes the battery. `documented` [4] It probably changes the serial number to `0xFFFFFFFF`. This is a `guess` from search results.
- Some batteries do not accept the change. This is also a `guess` from search results.
- The IPL is in the boot sectors of the Memory Stick, before the file system. A stick can have insufficient space there, and a new format is then necessary. `documented` [5] **A new format erases all files.** Use an empty stick.
- One old guide does not support small sticks such as 32 MB, and needs less than 4 GB. `documented` [4]

#### Loader on the Memory Stick

- **Place.** A loader of PSP_IPL_SDK is in the absolute sectors `0x10` to `0x19` of the stick. `documented` [8] Its size gives the last sector, and a different loader can be larger.
- **`ML_BIOS_DUMPER` needs the loader `MS_MULTI_LOADER`.** The loader reads a file from the folder `ipl` of the stick. The file has 16 bytes before the program: load address, size, entry point and a checksum. `documented` [9]
- **Memory.** Only `0x04000000` to `0x041DFFFF` is free for the program, because the main memory does not operate yet. `documented` [9]
- **A newer loader.** TimeMachine has `tm_msipl_legacy.bin` for the oldest models. Its description tells that the other file, `tm_msipl.bin`, has no access to the boot ROM. `documented` [3] Its source agrees: the legacy file does not reset the CPU. [A stick with no loader](../rom-dump.md#a-stick-with-no-loader) compares the two loaders.

### B. PC as the battery

BaryonSweeper, with the program pysweeper, acts as a service battery. It uses the serial port of a PC and some parts at the battery contacts. It operates with all consumer models. `documented` [6]

- No battery changes. `inferred` from [6]
- The serial adapter cannot supply the console with power. Use the charger of the console or an external battery. `documented` [6]
- We found no text about damage. But the battery contacts have power, so an incorrect wire can damage the console or the PC. `inferred`

### C. IPL in the NAND

The first public sample writes a changed IPL of 1.50 to the NAND. It copies the boot ROM to main RAM at `0x883E0000`, and a different program saves this memory later. A kernel of 3.XX writes over this copy, so the save must be early. `documented` [1]

- An error in the IPL or in the write stops the console at its start.
- The repair then needs a service battery and a prepared Memory Stick. `documented` [7] So this method needs the parts of method A when it fails.
- The sample is for 1.50, and the console of the owner has 6.60.

Do not use this method only to get a dump.

### D. File from a different person

The boot ROM is code from Sony. Do not get a copy from a different person, and do not give yours to one. We also cannot know if such a file is correct, or from which model it comes.

## Steps with a risk

| Step | What can go wrong | How to decrease the risk |
|---|---|---|
| Change a battery | It does not start the console in the usual way after that | Use a second battery. Save its old data first |
| Prepare the Memory Stick | The files on it are lost | Use an empty stick |
| Select a menu item of a repair program | Some items erase the flash or write a NAND dump. `documented` [5] | Do not start a repair program. Use only an IPL that makes the dump |
| Write the NAND | The console does not start. The data of this console can be lost | Do not do it. Before all work, save the NAND to a PC |
| Connect wires | Damage to the console or the PC | Examine the polarity and the voltage before you connect them |

A NAND dump is only for its own console. In a different one, it can damage the IDStorage. `documented` [5]

## How to examine a dump

- The file has 4,096 bytes.
- The word at offset `0xFFC` is the version. [Boot ROM](boot-rom.md#fixed-locations-in-the-rom) has the value of the oldest known version. Different versions exist, so a different value is not an error.
- Make the dump two times. The files must be the same.
- Start a firmware from 2.60 in the emulator with the file. If its IPL decrypts the second stage, the bytes that it uses are correct. Use 6.61 for this test, because it [uses all bytes](cfw-start.md#hash-of-the-boot-rom).
- The ROM is a mask ROM, so it probably has no data of one console. `inferred`

Keep the file in `firmware/`, which Git ignores. Do not commit it, and do not put its bytes in a message.

## Results on a console

The dump on our PSP-1001 answers these questions. `verified` with the [dump program](../rom-dump.md), on 2026-12-29:

- The console accepts an IPL of the classic type from the Memory Stick.
- The old Time Machine, which Despertar del Cementerio 8 uses, does not hide the boot ROM from the program that it starts.

## Open questions

- **Does an IPL from the Memory Stick change the NAND?** We found no page that tells it. Compare a NAND dump from before the test with one from after it.

## Sources

Some sites did not permit us to read their pages. These are the PSP Developer wiki and ConsoleMods. A person can read them in a browser.

1. moonlight, [custom IPL sample](https://forums.ps2dev.org/viewtopic.php?t=8850), 2007
2. ARK-4, [cIPL](https://github.com/PSP-Archive/ARK-4/wiki/cIPL)
3. draanPSP, [timemachine](https://github.com/draanPSP/timemachine). The license is GPL-3.0
4. PSP_IPL_SDK, [project page](https://github.com/mathieulh/PSP_IPL_SDK), [`ML_BIOS_DUMPER`](https://github.com/mathieulh/PSP_IPL_SDK/blob/cf7fe15ca121d872bf99e24cbc0d17b93f384440/ML_BIOS_DUMPER/main.c#L38-L57) and [`PANDORA`](https://github.com/mathieulh/PSP_IPL_SDK/blob/cf7fe15ca121d872bf99e24cbc0d17b93f384440/PANDORA/readme.txt#L15-L61). The license is GPL-2.0, but the `PANDORA` part has its own
5. wololo.net, [new cIPL and Despertar del Cementerio 10](https://wololo.net/2024/04/20/release-new-cipl-and-despertar-del-cementerio-v10-for-every-psp/), 2024
6. [pysweeper](https://github.com/khubik2/pysweeper)
7. ARK-4, [Recovery](https://github.com/PSP-Archive/ARK-4/wiki/Recovery)
8. PSP_IPL_SDK, [`MS_NORMAL/readme.txt`](https://github.com/mathieulh/PSP_IPL_SDK/blob/cf7fe15ca121d872bf99e24cbc0d17b93f384440/MS_NORMAL/readme.txt)
9. PSP_IPL_SDK, [`MS_MULTI_LOADER/readme.txt`](https://github.com/mathieulh/PSP_IPL_SDK/blob/cf7fe15ca121d872bf99e24cbc0d17b93f384440/MS_MULTI_LOADER/readme.txt)
