# Dump program for the boot ROM

This page tells how our dump program operates. The program copies the [boot ROM](hardware/boot-rom.md) of a PSP-1001 to one file on a Memory Stick. It is in `guest/rom-dump/`, and we wrote it.

**To make a dump, read [Dump your boot ROM](dump-your-boot-rom.md).** That guide has all steps and corrections.

On 2026-12-29, the program made two equal dumps on a real PSP-1001. The loader was the Time Machine that Despertar del Cementerio 8 (DC8) uses. The official 6.61 and 3.52 [start](targets.md) with this dump, and 2.71 starts too. 6.61 uses [all 4,096 bytes](hardware/cfw-start.md#hash-of-the-boot-rom). Thus the bytes are correct.

- The program writes only to its own file `TM/ROMDUMP/dump.bin`. It has no code that writes the NAND, the battery or the IDStorage.
- It uses only the graphics memory, the scratchpad and, for a short time, two words of the shared RAM. It does not use the main memory.

## Parts on the stick

`tools/rom_dump_stick.py add` puts these parts on the stick, and all other files stay:

| Part | Contents |
|---|---|
| `TM/ROMDUMP/ipl.bin` | The program |
| `TM/ROMDUMP/dump.bin` | An empty file for the dump, with a mark in each sector |
| `TM/ROMDUMP/config.old` | A copy of the old `TM/config.txt` |
| A new last line in `TM/config.txt` | `R = "/TM/ROMDUMP/ipl.bin";` |

The tool does not write to a sector or a device directly, and it does not need `sudo`. `--key` selects a different button. The tool stops if a line for this button is already there, or a line with `NOTHING`, because the loader would use that line first.

## LEDs

**Do not use the LEDs as a sign.** The program controls the LED of the Memory Stick and the LED of the WLAN, but they did not operate on the PSP-1001 of the owner. The program made two complete dumps in the same runs. `read` of the PC tool gives the result.

The program tries to show these signals:

| Signal | Number in the file | Cause |
|---|---|---|
| Only the stick LED is on | | The program works |
| The two LEDs stay on | 0 | The dump is complete |
| 1 flash, then a pause | 1 | The two reads of the ROM are different. The file has no dump |
| 2 flashes | None | No stick answers. Possibly the loader left the stick in parallel mode, and only a stop of its power changes this. This cause is a `guess`. The program must then switch the stick off and on |
| 3 flashes | None | `dump.bin` is absent, or a sector has an incorrect mark, position or sum. The program wrote nothing |
| 4 flashes | 4, but not always | The stick refused a read or a write |
| 5 flashes | 5 | A read after a write gave different data |
| 6 flashes, or only the WLAN LED stays on | 6 | The [boot ROM is not visible](#is-the-boot-rom-visible). The loader possibly reset the CPU |

### Why did the LEDs not operate?

We do not know the cause. On 2026-12-29 we compared our steps on paper with `led.prx`, `gpio.prx` and `syscon.prx` of 1.50, and with the LED code of PSP_IPL_SDK [1]. We found no incorrect step:

| Step | Our program | Firmware 1.50 |
|---|---|---|
| Command to syscon | `0x47` with `0x50` and with `0x90` | The same |
| Clock of GPIO | Sets bit 23 of `0x1C100058` | On before `led.prx` starts. The boot ROM also sets it |
| Pins | 6 and 7 are outputs | The same. The firmware also clears the two bits of the input enable register |
| Connection of the pins | Sets bits 6 and 7 of `0x1C10007C` | The same |
| Value | 1 for on | The same |

These causes are possible. Each one is a `guess`:

- **Syscon did not obey our commands.** The program ignores an absent or incorrect answer, because the loader already switched the stick on. Thus a fault in our syscon code has no effect on the dump, but the LEDs do not get their permission. We tested this code only in the emulator. This is the most probable cause.
- The loader left the two pins as inputs, and an input has priority over an output.

**The test.** The program writes to its report if syscon answered the three commands, and what the GPIO registers contain. The present program does not do this, and it stays as it is because its dumps are correct. This needs a change of the program and a new run on the console.

## How it operates

### Start

1. The first instructions of the program run at each address. They switch off the interrupts, empty the caches, and copy the program to `0x040E0000` if it is not there.
2. The program reads the 4,096 bytes at `0xBFC00000` two times. It never resets the CPU, because the [reset removes the boot ROM](hardware/boot.md#why-the-boot-rom-is-important).
3. It switches the power of the stick on through [syscon](hardware/syscon.md#switches). An absent answer of syscon is not an error, because the loader possibly switched the power on.
4. It starts the [controller](hardware/memory-stick.md) of the stick, finds its file, and examines each sector of it.
5. It writes a report with error 6 to the file.
6. It compares the two reads, and examines if the boot ROM is visible. If the console stops here, error 6 stays in the file.
7. It writes a report with no error, the two copies, and then the complete report. After an error, it writes only a report with the number. It reads each sector again after the write.
8. It tries to show the result with the [LEDs](#leds), and writes it as text to the [debug port](hardware/uart.md).

### Is the boot ROM visible?

After a CPU reset, the shared RAM is at the address of the boot ROM, and nothing is at `0x1FD00000`. The [memory map](hardware/memory.md) has the evidence. A dump from this time has 4,096 bytes, but they are not the boot ROM.

Thus the program changes two words at `0x1FD00000`, reads them, and restores them. The boot ROM is visible only if all these conditions are correct:

- The two words have their new values. Then the shared RAM is at its first address.
- The first word of the boot ROM did not change.
- The words of the boot ROM are not all equal.

This table shows the tested cases. Only the first one gives a complete dump:

| Case | Result |
|---|---|
| The boot ROM is visible | Complete |
| The shared RAM is in place of it, and nothing is at `0x1FD00000` | Error 6 |
| The shared RAM is at the two addresses | Error 6 |
| All words are equal | Error 6 |
| The two reads are different | Error 1 |

A console possibly stops at an access to an empty address. This is a `guess`. For this reason, the program selects only the LED of the WLAN during this test.

### Memory

| Address | Contents |
|---|---|
| `0x040E0000` | The program and its variables, with less than 16 KB |
| `0x00013F00` | The start of the stack, which grows down. This is in the scratchpad |

### Form of the program

`ipl.bin` has the same form as `TM/DC8/ipl.bin` of our stick. We know this form from the size of that file and from the source of the newer TimeMachine, which can start old files. `inferred` from [2]

| Offset | Contents |
|---|---|
| `0` | The program for the address `0x040E0000`, and then zeros |
| `0x3000` | A jump to `0x040E0000`, and a `nop` |
| `0x3008` | The end. The file has exactly 12,296 bytes |

The file has no header and no encryption. The newer TimeMachine reads the first `0x3000` bytes to `0x040E0000` and the other bytes to `0x040F0000`. Then it jumps to `0x040F0000`. We do not know if the older version does the same, but it starts our program correctly. Thus the program operates for each of these entries:

- offset 0, at each address in the graphics memory
- offset `0x3000`, immediately after the program
- offset `0x3000`, at `0x040F0000`

The file is in git, so the computer with the console does not need a compiler. A test compares it with the result of the compiler.

### List of the loader

These facts are from the source of the newer TimeMachine, so for the older version they are `inferred`: [2]

- A line has one or more buttons with `+` between them, `=`, the path in quotation marks, and `;`.
- The loader uses the first line whose buttons are all held. Thus L and R together start the line for L.
- If no line agrees, the loader starts the console from the NAND.
- The loader reads a maximum of 1,024 bytes.

### The file

The program finds `/TM/ROMDUMP/dump.bin` in the first partition. It reads the partition table, the first sector of the FAT32 volume, the folders and the FAT. It never changes them. The parts of the file can be at different places.

We use a file in place of sectors before the partition for these reasons:

- The stick has only 63 sectors there, and the loader uses them.
- The computer writes no sector directly, so an error in the name of a device cannot erase a disk.
- To read the dump is to copy a file.

**Sticks larger than 4 GB.** The commands of the Memory Stick PRO always have the number of a sector and not of a byte. Thus 32 bits are sufficient for 2 TB. [Memory Stick media](hardware/memory-stick-media.md#packets) has the evidence. An adapter for a different card does this conversion itself, which is a `guess`.

### Form of the dump

The file has 33 sectors. The first one is the report, and the others have 256 bytes of the dump each. First come the 16 sectors of copy 1, and then those of copy 2.

| Offset | Contents |
|---|---|
| `0x00` | `PSP ROM DUMP 2` and two bytes of 0 |
| `0x10` | The position of the sector in the file |
| `0x14` | The number of the run |
| `0x18` | In the report, 1 if the dump is complete. In other sectors, 0 |
| `0x1C` | In the report, the number of the [error](#leds), or 0. In other sectors, 0 |
| `0x20` | 256 bytes of the boot ROM. In the report, 0 |
| `0x1FC` | The sum of the 127 words before it |

All numbers have 32 bits with the low byte first.

**The program writes nothing if one sector of the file has an incorrect mark, position or sum.** It examines all 33 sectors before the first write of each run. Thus an error in the search cannot damage other files.

Before the program writes the copies, it writes a report that is not complete. Thus the PC tool never uses an old dump after a failure.

## A stick with no loader

Use this selection if the stick has no Time Machine, or if its loader hides the boot ROM. A public loader must then go to the sectors before the partition. **We have no tool for this step, and we did not try it.** The guide tells [how people get a loader](dump-your-boot-rom.md#get-a-loader). We read the source of two loaders, and we took no code from them.

| | `tm_msipl_legacy.bin` of TimeMachine [2] | `MS_MULTI_LOADER` [1] |
|---|---|---|
| Can it start our program? | Yes, the same `ipl.bin` | Yes, but it needs a header of 16 bytes that our tool does not make |
| File | The path in `TM/config.txt` | `ipl/ipl.bin` |
| Button | From `TM/config.txt` | L |
| Is the boot ROM still visible? | Yes. The legacy file runs in the shared RAM and has no reset of the CPU | Yes. It has no reset of the CPU |
| Does it write to the stick? | Yes, the name of the file in sector 1 at each start | No, its driver only reads |
| Place | From sector `0x10` to `0x3E` | From sector `0x10` |
| To build it | pspdev, CMake, and the Python packages `pycryptodome`, `heatshrink2` and `ecdsa` | Only pspdev |
| Key | **Its tool contains KIRK keys,** so we do not build it in this project | None. It uses the public block of the Pandora battery |

All facts of the table are `documented` in the source, but nobody of us started the loaders. The usual file `tm_msipl.bin` resets the CPU, so it is not correct for a dump.

Before a write to these sectors, save them. This command only reads the stick. Replace `sdX` with its name:

```bash
sudo dd if=/dev/sdX of=firmware/console/stick-start.bin bs=512 count=63
```

If the first partition does not start at sector 63, use its number for `count`. `sudo fdisk -l /dev/sdX` shows it.

## Tests

```bash
guest/rom-dump/test.sh target/debug/psp
```

- `tests/test_dump.py` runs the parts for the stick on the computer, with an invented ROM and an invented stick. It examines each error, a file in many parts, a high sector number, and the number of each sector that the program writes.
- `tests/run.py` starts the program in the emulator from a NAND image with an [invented key](build-ipl.md#select-a-key). The stick has FAT32 and starts its partition at sector 63. The dump must be equal to `bootrom/build/bootrom.bin` for each [entry](#form-of-the-program).
- The same file tries no stick, no file, a file with other data, and a reset of the CPU before the start.
- `tools/test_rom_dump_stick.py` tests the PC tool and the size and the jump of `ipl.bin`.

If you change the program, copy the new file `build/ipl.bin` to `guest/rom-dump/ipl.bin`.

**These tests do not examine:**

- The loader. Our boot ROM does not start from a stick. The run on the console shows that the old Time Machine accepts the second line, and that the boot ROM is still visible after it. We do not know which entry it uses.
- The LEDs. The emulator does not show them, and they [did not operate](#why-did-the-leds-not-operate) on the console.
- The speed of a real stick.

## What we tried

On 2026-12-29, all tests of this page passed on Debian 13. On the same day, the program made two equal dumps on one PSP-1001. No run on a console gave an error, and we tried no other model or loader.

## Sources

1. PSP_IPL_SDK, [`MS_MULTI_LOADER/iplboot.c`](https://github.com/mathieulh/PSP_IPL_SDK/blob/cf7fe15ca121d872bf99e24cbc0d17b93f384440/MS_MULTI_LOADER/iplboot.c), [`fatload.c`](https://github.com/mathieulh/PSP_IPL_SDK/blob/cf7fe15ca121d872bf99e24cbc0d17b93f384440/MS_MULTI_LOADER/fatload.c), [`crt0_ms.S`](https://github.com/mathieulh/PSP_IPL_SDK/blob/cf7fe15ca121d872bf99e24cbc0d17b93f384440/IPL_SDK/crt0_ms.S) and [`memstkro.c`](https://github.com/mathieulh/PSP_IPL_SDK/blob/cf7fe15ca121d872bf99e24cbc0d17b93f384440/IPL_SDK/memstkro.c): the start, the buttons, the format of the file and the LEDs
2. TimeMachine, [`tm_msipl/loader`](https://github.com/draanPSP/timemachine/tree/a238eb0c170c32386365f29d1e2e4851dd176e73/tm_msipl/loader), [`tm_msipl/payload/main.cpp`](https://github.com/draanPSP/timemachine/blob/a238eb0c170c32386365f29d1e2e4851dd176e73/tm_msipl/payload/main.cpp), [`performMsBoot.cpp`](https://github.com/draanPSP/timemachine/blob/a238eb0c170c32386365f29d1e2e4851dd176e73/tm_msipl/payload/performMsBoot.cpp), [`tm_common.h`](https://github.com/draanPSP/timemachine/blob/a238eb0c170c32386365f29d1e2e4851dd176e73/tm_common/include/tm_common.h) and [`make_ms_ipl.py`](https://github.com/draanPSP/timemachine/blob/a238eb0c170c32386365f29d1e2e4851dd176e73/tools/psptools/make_ms_ipl.py): the start, the configuration, sector 1 and the encryption
