# Hardware that the 1.50 IPL uses

## Summary

This page lists each hardware access of the 1.50 IPL, in the sequence of use. It is for part 1 after the boot ROM, all of part 2, and the start of part 3. [boot.md](boot.md) shows the position of the IPL in the boot sequence. [ipl-handover.md](ipl-handover.md) tells what the IPL leaves for the kernel.

All facts about the accesses are `inferred` from the 1.50 IPL. We ran the IPL in a small test interpreter that records each access. The interpreter is not in this repo.

**Limits of this list.** It shows one path:

- a cold start of a PSP-1000, with chip version `0x14` in `0x1C100040`
- an empty ID storage
- invented answers of syscon and of the clock chip.

A different answer can start a different path. For example, a resume from sleep and a development console use more registers. The interpreter ends each operation immediately, so it does not show the time.

## What stops the start in our emulator

We sent the recorded accesses to the devices on `main` at `1b5762d`. These are the first missing parts, in sequence.

| Number | Missing part | First access | Use |
|---|---|---|---|
| 1 | GPIO interrupt registers | Write to `0x1E24001C` | [Step 2](#2-gpio) |
| 2 | NAND register `0x200` | Write to `0x1D101200` | [Step 3](#3-nand) |
| 3 | SPI port of syscon | Write to `0x1E580000` | [Step 4](#4-syscon-port) |
| 4 | Syscon | The first command | [Step 5](#5-syscon-commands) |
| 5 | Main memory controller | Read of `0x1D000030` | [Step 7](#7-main-memory-controller) |
| 6 | I2C port and the clock chip | Write to `0x1E20001C` | [Step 8](#8-clock-chip) |
| 7 | Fuse configuration | Read of `0x1C100098` | [Step 11](#11-core-voltage) |
| 8 | Debug UART. Part 3 uses it, not part 2 | Write to `0x1E4C0024` | [Part 3](#start-of-part-3) |

KIRK command 1, the reset register, the clocks and the I/O enable registers have no missing part on this path. We did not send the KIRK accesses to our device.

## Part 1

| Address | Access | Value | Wait |
|---|---|---|---|
| `0x1C100050` | R, W | Sets bits 12 to 14 | |
| `0x1C100078` | R, W | Sets bit 1 | |
| `0x1FC00FFC` | R | If bit 31 is 0, the IPL removes the boot ROM | |
| `0x1FD00000` to `0x1FD0000C` | W | A jump to the second entry | |
| `0x1C10004C` | R, W | Sets bit 1, the CPU reset | An endless loop until the reset |
| `0x1C100004` | W | `0xFFFFFFFF`, after the reset | |

Part 1 then decompresses part 2 to `0x04000000` and jumps to it.

## Part 2

"Sets" means that the IPL reads the register, sets the bits and writes the result.

### 1. Clocks

| Address | Access | Value |
|---|---|---|
| `0x1C100050` | R, W | Sets bit 14 |
| `0x1C100058` | R, W | Sets bit 23, GPIO |

### 2. GPIO

| Address | Access | Value | In our emulator |
|---|---|---|---|
| `0x1E240000`, `0x1E240040` | R | The result has no effect on this path | Yes |
| `0x1E24001C` | W | 0 | **No** |
| `0x1E240000`, `0x1E240040` | R, W | Makes pin 0 an output | Yes |
| `0x1C10007C` | R, W | Sets bit 0 | Yes |
| `0x1E24000C` | W | `0x1` | Yes |
| `0x1E240000`, `0x1E240040` | R, W | Makes pin 2 an output | Yes |
| `0x1C10007C` | R, W | Sets bit 2 | Yes |
| `0x1E240008` | W | `0x4` | Yes |

### 3. NAND

| Address | Access | Value | Wait | In our emulator |
|---|---|---|---|---|
| `0x1C100050` | R, W | Sets bit 13 | | Yes |
| `0x1C100078` | R, W | Sets bit 1 | | Yes |
| `0x1D101038` | W | `0x303` | | Yes |
| `0x1D101200` | W | `0x0B040205` | | **No** |
| `0x1D101004` | R, W | Clears bit 7 | Bit 0 is 1 | Yes |
| `0x1D101038` | R, W | Clears bit 0 | | Yes |
| `0x1D101008` | W | `0xFF` | `0x1D101004` bit 0 is 1 | Yes |
| `0x1D101008`, `0x1D101300` | W, R | `0x70`, one read | | Yes |
| `0x1D101014` | W | 1 | | Yes |
| `0x1D101008`, `0x1D10100C`, `0x1D101300` | W, W, R | `0x90`, address 0, two reads | | Yes |
| `0x1D101014` | W | 1 | | Yes |

### 4. Syscon port

| Address | Access | Value | In our emulator |
|---|---|---|---|
| `0x1C100064` | R, W | Sets bit 0 | Yes |
| `0x1C100058` | R, W | Sets bit 0, SPI 0 | Yes |
| `0x1C100078` | R, W | Sets bit 24 | Yes |
| `0x1E580000` | W | `0xCF` | **No** |
| `0x1E580004` | W | `0x4` | **No** |
| `0x1E580014` | W | 0 | **No** |
| `0x1E580024` | W | 0 | **No** |
| `0x1E24000C` | W | `0x8` | Yes |
| `0x1E240000`, `0x1E240040` | R, W | Makes pin 3 an output and pin 4 an input | Yes |
| `0x1C10007C` | R, W | Sets bits 3 and 4 | Yes |
| `0x1E240048` | R | The result has no effect on this path | **No** |
| `0x1E240010`, `0x1E240014` | R, W | Clears bit 4 | **No** |
| `0x1E240018` | R, W | Sets bit 4 | **No** |
| `0x1E240024` | W | `0x10` | **No** |
| `0x1E24001C` | W | `0x10` | **No** |

### 5. Syscon commands

Each command uses this sequence of accesses.

| Address | Access | Value | Wait |
|---|---|---|---|
| `0x1E240004` | R | Not used | |
| `0x1E24000C` | W | `0x8` | |
| `0x1E58000C` | R | If bit 2 is 1, it reads old data from `0x1E580008` | |
| `0x1E580020` | W | 3 | |
| `0x1E58000C`, `0x1E580008` | R, W | One word of 16 bits for each two bytes. The first byte is in bits 8 to 15 | It does not examine the status |
| `0x1E580004` | W | 6 | |
| `0x1E240008` | W | `0x8` | |
| `0x1E240020` | R | | **Bit 4 is 1. There is no time limit** |
| `0x1E240024` | W | `0x10` | |
| `0x1E58000C` | R | Bit 2 must be 1, and bit 0 must be 1 | |
| `0x1E580018` | R | Bit 0 must be 0 | |
| `0x1E580008` | R | Reads a maximum of 8 words | Until bit 2 of `0x1E58000C` is 0 |
| `0x1E580004` | W | 4 | |
| `0x1E24000C` | W | `0x8` | |

The IPL sends these commands. The first four are in this step. The table gives the step of the others.

| Command | Data bytes | Name | Step |
|---|---|---|---|
| `0x01` | None | Read the syscon version | 5 |
| `0x11` | None | Read the time mark | 5 |
| `0x46` | None | Read the power status | 5 |
| `0x01` | None | Read the syscon version again. If bits 0 to 7 are not 0, the IPL uses the path for a development console | 5 |
| `0x07` | None | Read the buttons | 9 |
| `0x0E` | None | Read the reason for the start. If bit 7 is 1, the IPL uses the path for a resume | 9 |
| `0x42` | `01 00` and the voltage | Change a voltage | 11 |

The names are `documented` in uOFW [1].

### 6. ID storage

| Address | Access | Value | Wait |
|---|---|---|---|
| `0x1D101004` | R | | Bit 0 is 1 |
| `0x1D101008` | W | `0x50` | |
| `0x1D10100C` | W | The first page of each block, from page 1536 to page 2016 | |
| `0x1D101300` | R | Four words of spare data | |
| `0x1D101014` | W | 1 | |

The IPL does this 16 times if there is no index. Our devices have all these registers.

### 7. Main memory controller

Our emulator has none of the registers from `0x1D000000`.

| Address | Access | Value |
|---|---|---|
| `0x1C100050` | R, W | Sets bit 12 |
| `0x1D000030` | R, W | Clears bits 0, 4 and 5, and then sets bit 4 |
| `0x1D000038` | W | 0 |
| `0x1D000030` | R, W | Keeps only bits 0, 4 and 5, and then sets `0x11110400`. The result is `0x11110410` |
| `0x1D000044` | W | 0 |
| `0x1D000034` | W | 7 |
| `0x1D000040` | W, R | `0x1A`, and then a read |
| `0x1D000040` | W, R | `0x18`, and then a read |
| `0x1D000040` | W | `0x20` |
| `0x1D00002C` | W | `0x80000004` |

The IPL does not wait here, and it does not use the results of the reads of `0x1D000040`. The rest of the start of this controller is in step 10.

### 8. Clock chip

The IPL reads a chip on the I2C port, with the write address `0xD2`. This is probably the clock generator. This is a `guess`, but leaf 5 of the ID storage has the settings for this step. Our emulator has none of the registers from `0x1E200000`.

| Address | Access | Value | Wait |
|---|---|---|---|
| `0x1C100058` | R, W | Sets bit 21, I2C | |
| `0x1C100078` | R, W | Sets bit 9 | |
| `0x1E20001C` | W | 1 | Bit 15 is 0 |
| `0x1E20002C` | W | 1 | |
| `0x1E200010` | R, W | Writes 4 | Bit 15 is 0 |
| `0x1E200014` | R, W | Writes 4 | Bit 15 is 0 |
| `0x1E200008` | W | 1, the number of bytes after the address byte | Bit 15 is 0 |
| `0x1E20000C` | W | `0xD2`, and then 0 | |
| `0x1E200004` | W | `0x85`, which starts a write | Bit 15 is 0 |
| `0x1E200028` | R | | **Bit 0 is 1. There is no time limit** |
| `0x1E200028` | W | 1 | Bit 15 is 0 |
| `0x1E200000` | R | Bit 5 must be 0. If it is 1, the operation has an error | |
| `0x1E200008` | W | 0 | Bit 15 is 0 |
| `0x1E20000C` | W | `0xD3` | |
| `0x1E200004` | W | `0x85` | The same waits as for the first start |
| `0x1E200008` | W | `0xF` | Bit 15 is 0 |
| `0x1E200004` | W | `0x8A`, which starts a read | The same waits |
| `0x1E20000C` | R | 16 bytes | |
| `0x1E20001C` | W | 0 | Bit 15 is 0 |

Byte 0 of the answer is the number of bytes that follow. The IPL keeps a maximum of three. On this path, it does not examine the result of this step.

### 9. Buttons and start reason

This step has only the two syscon commands `0x07` and `0x0E` of [step 5](#5-syscon-commands).

### 10. Main memory commands

The IPL sends five commands to the memory chip. For each one, it uses this sequence:

1. Wait until bit 16 of `0x1D000020` is 0.
2. Write the parameter to `0x1D000024`.
3. Write the command to `0x1D000020`.
4. Wait until bit 16 of `0x1D000020` is 0. There is no time limit.

| Number | Write to `0x1D000024` | Write to `0x1D000020` |
|---|---|---|
| 1 | `0x400` | `0x8025` |
| 2 | 0 | `0x8022` |
| 3 | 0 | `0x8022` |
| 4 | `0x31` | `0x8020` |
| 5 | `0x20020` | `0x8020` |

iplsdk uses the same commands. `documented` [2]

### 11. Core voltage

| Address | Access | Value | In our emulator |
|---|---|---|---|
| `0x1C100040` | R | The version is in bits 24 to 31 | Yes |
| `0x1C100098` | R | Only if the version is `0x14` or more. Bits 11 to 13 select the voltage | **No** |

The IPL then sends syscon command `0x42`. If the version is less than `0x14`, it does not send it, because the voltage stays at its usual value.

iplsdk uses bits 8 to 10 of `0x1C100098` for a voltage of the memory. `documented` [2] Thus the two programs use different fields.

### 12. KIRK and part 3

| Address | Access | Value | Wait |
|---|---|---|---|
| `0x1C10004C` | R, W | Sets bit 10 and later clears it, the KIRK reset | |
| `0x1C100050` | R, W | Sets bit 7, clears it, and sets it again after the reset | |
| `0x1DE00010` | W | 1 | |
| `0x1DE0002C`, `0x1DE00030` | W | `0x08400000` in each one | |
| `0x1DE0000C` | W | 1 | `0x1DE0001C` has bit 0 or bit 4 equal to 1. **There is no time limit** |
| `0x1DE00028` | W | The status | |
| `0x1DE00014` | R | Must be 0 | |

Before this step, the IPL copies 1 MiB from `0x04100000` to `0x08400000`. Thus the main memory must operate before KIRK does.

Part 2 then copies a small program to the scratchpad at `0x00010000` and jumps to it. The program starts part 3 in the main memory.

## Start of part 3

We recorded only the first accesses.

| Address | Access | Value | In our emulator |
|---|---|---|---|
| `0x1C100050`, `0x1C100058`, `0x1C100078` | R, W | Sets bit 14, bit 9 and bit 19 | Yes |
| `0x1E4C0024`, `0x1E4C0028` | W | `0x9C`, `0x30` | **No** |
| `0x1E4C002C` | W | `0x60`, and then `0x70` | **No** |
| `0x1E4C0030`, `0x1E4C0034`, `0x1E4C0044` | W | `0x301`, 0, `0x7FF` | **No** |

These registers are the UART for debug text. Part 3 then starts the NAND with the sequence of [step 3](#3-nand), and reads page 2048 with DMA. This is the first page of the flash file system. The recording stops there, because the interpreter does not make the event for the end of a transfer.

## Open questions

- **Which registers does a real console use here?** This path has invented answers. Run the IPL in the emulator with a NAND dump and compare the list.
- **What is the chip at address `0xD2`?** Read its registers on a console, and compare them with the documents of clock generators.
- **Which answers does syscon give?** Record the commands of the IPL on a console.

## Sources

1. uOFW, [`include/syscon.h`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/include/syscon.h)
2. iplsdk, [`src/emcddr`](https://github.com/DaveeFTW/iplsdk/tree/ca02f07c4e068fff84d3336d63d2db7b220e4bd5/src/emcddr)
