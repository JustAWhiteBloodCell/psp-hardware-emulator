# VFPU recorder

This program runs on a PSP. It gives numbers to the vector unit of the CPU (the VFPU) and writes the results to a file. We use the file to calculate the tables of the special functions, such as sine and square root. It also answers questions of the [VFPU page](../../docs/hardware/vfpu.md#open-questions).

## For the owner of the console

What the program does:

- It writes two files into its own folder: `short.bin` and `vfpu.bin`. If they are there from a previous run, the program replaces them.
- It calculates. It shows text on the screen, reads the buttons, and prevents the sleep mode during the run.

What the program does not do:

- It does not write to the flash memory of the console, and it does not change the firmware or the settings. It refuses to write to a device that is not the Memory Stick or the computer.
- It runs as a usual program in user mode, with no access to the kernel.
- It does not read data that identifies you or your console. The file contains the version of the firmware, the instructions and their results.

You need 40 MB of free space. The short run makes a file of 82,572 bytes. The full run makes a file of 32,808,396 bytes, and it took 11 seconds on our PSP-1001 through PSPLINK. To a Memory Stick, we did not measure the time. The program cannot continue an interrupted run. Start it again.

### Start from the menu of the console

1. Copy the program to the Memory Stick. See [Build](#build).
2. Charge the battery, or connect the power supply.
3. Start "VFPU recorder" from the Game menu. The short run starts immediately.
4. Push the circle button to stop. Then copy `short.bin` to the computer and [examine it](#examine-the-file).
5. Start the program again. After the short run, push the cross button to start the full run.
6. Wait for the text "Complete". Do not push the power switch or remove the Memory Stick before that.
7. Push the circle button. Copy `vfpu.bin` to the computer. You can then delete the folder of the program.
8. Write down the model of the console, for example PSP-1001. The file does not contain it.

### Start through PSPLINK

The files go to the folder of the program on the computer, because this folder is on `host0:`. Start `usbhostfs_pc` in the folder of `vfpu_record.prx`, in a terminal of its own. It reads the keyboard, so a terminal stops it in the background. Then start `pspsh` in a second terminal, and use these commands there:

| Command | Function |
|---|---|
| `./vfpu_record.prx short` | The short run |
| `./vfpu_record.prx full` | The full run, with no short run before it |
| `modstun UID` | Removes the program from the memory after a run. `modlist` shows its UID |

These runs do not wait for a button. The screen shows "Complete" at the end, and PSPLINK continues to operate. Wait for this text before you use `modstun` or `reset`. A start from `host0:` without an argument also does the short run.

The program does not call `sceKernelExitGame` in these runs. PSPLINK catches this function, and it resets the console if its setting `resetonexit` is on. `documented` in [main.c](https://github.com/pspdev/psplinkusb/blob/609e014a9d271ed6ffda50b00b9cdfe423c7cabf/psplink/main.c#L119-L140) of PSPLINK. The reset breaks the connection to the computer. We did not test the new end on a console.

### If there is an error

If the screen shows "ERROR", or if the number of the part does not change for five minutes, hold the power switch up until the console goes off. Send us the number of the part. The small parts are first, so an incomplete file is also useful.

Do not put the files in git.

## Firmware that can start the program

We started the program only on our PSP-1001 through PSPLINK. The firmware has the devkit version `0x06060010`.

| Firmware | File | Evidence |
|---|---|---|
| 6.60 and 6.61 with PRO | `EBOOT.PBP` | `inferred`. The README of [Infinity](https://github.com/DaveeFTW/Infinity) says that PRO operates on 6.60 and 6.61. It does not tell which programs PRO starts. For the PRX format, see 3.x OE |
| 3.x OE | `EBOOT.PBP` | `documented`. The [manual of PSPLINK](https://github.com/pspdev/psplinkusb/blob/609e014a9d271ed6ffda50b00b9cdfe423c7cabf/psplink_manual.odt) says that 3.x OE only supports PRX files |
| 6.61 with ARK-4 | `EBOOT.PBP` | `inferred`. The [ARK-4 README](https://github.com/PSP-Archive/ARK-4) says that it supports homebrew. It does not tell the format |
| 1.50 with no changes | The two folders of `kxploit` | `guess`. [build.mak](https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/base/build.mak#L166-L180) of pspsdk makes these two folders, but it does not tell which firmware starts them |
| PSPLINK 3.2.1 | `vfpu_record.prx` | `verified`: PSP-1001, the two recordings |

Official firmware from 2.00 needs a signed program, and we do not make one. `guess`

The program uses only 12 functions of the firmware, for the screen, the buttons, the files, the threads and the sleep mode. The modules of firmware 1.50 contain the numbers of all 12. `inferred` from these modules. The C library of pspdev also needs the function `sceKernelCreateLwMutex`, and no module of 1.50 contains its number. Thus the program does not use that library.

## Build

You need pspdev in `~/pspdev`. Build in a copy of this folder or here. Git ignores the results.

For custom firmware and PSPLINK:

```bash
PSPDEV=~/pspdev PATH=$PATH:~/pspdev/bin make -C tools/vfpu_record
```

Copy `EBOOT.PBP` to the folder `PSP/GAME/VFPUREC` of the Memory Stick. The file `vfpu_record.prx` is for PSPLINK.

For firmware 1.50 with no changes:

```bash
PSPDEV=~/pspdev PATH=$PATH:~/pspdev/bin make -C tools/vfpu_record BUILD_PRX=0 clean kxploit
```

Copy the folders `vfpu_record` and `vfpu_record%` to `PSP/GAME`.

## Examine the file

This command finds a damaged or incomplete copy, and shows the list of the sections:

```bash
python3 -I tools/vfpu_record/recording.py vfpu.bin
```

## Operands

`sections.def` contains all instructions and operands. There are 217 sections, 8,121,807 calculations and 32,808,396 bytes.

| Function | One operand of each 16 | Reason for the range |
|---|---|---|
| `vrcp` | 1 to 2 | The other exponents only move the result |
| `vsqrt`, `vrsq` | 1 to 4 | Odd and even exponents can have different tables |
| `vlog2` | 0.5 to 2 | The result is near 0 on the two sides of 1 |
| `vexp2`, `vsin`, `vasin` | 0 to 1, in steps of 2^-23 | One period, or one quarter of a circle |

The table of a function has 128 segments. Each segment gets 4096 operands. A small offset, which looks random, makes sure that all low bits occur. Two parts of 65,536 operands have no gaps. They show how the hardware removes the low bits.

`vcos`, `vnrcp`, `vnsin`, `vrexp2` and `vrot` use the same tables, so they have only operands for a test.

**The operands for the test are separate.** They are the sections of the kind `RANDOM` and `CASE`. Each function with a table has 196,608 random operands and 48 special numbers. Do not use them to calculate a table. If an operand is also in a different section, remove it from the calculation.

The other sections answer these questions:

- `vlgb`, `vsbz`, `vwbn` and `vsbn` of special numbers
- `vcst` with the numbers 0 and 20 to 31, and 1 and 19 as a comparison
- The prefixes S, T and D of `vcmovt`, `vcmovf`, `vmmul`, `vmscl`, `vmmov`, `vmidt`, `vtfm4`, `vcrsp` and `vqmul`
- `vmov.p` with the lanes z and w in the prefix
- The rounding of `vadd`, `vsub`, `vmul`, `vdiv` and `vdot`

This run does not answer the questions about the registers 131 and 132, the state after a reset, `lvl.q`, and bit 1 of the offset of `lv.q` and `sv.q`. Those tests need a different program.

## Calculate the tables

This command calculates the seven tables again. It needs approximately 40 seconds:

```bash
python3 tools/vfpu_record/find_tables.py firmware/vfpu/vfpu.bin crates/psp-core/src/vfpu/functions/tables
```

[Special functions](../../docs/hardware/vfpu.md#special-functions) gives the calculation of the hardware. The program finds all integers for the table that give each recorded result of a segment. It stops if a segment does not have exactly one solution. The bits of the operand and of the result are exact, so there is no approximation. It does not use the operands for the test.

## File format

All numbers have 32 bits, with the low byte first.

| Part | Contents |
|---|---|
| Start | `VFPUREC` and a zero byte, the version of the program, the version of the firmware |
| Section | The structure `header` of `sections.h`, the operands if the kind is `CASE`, the results, a CRC-32 of all these bytes |
| End | A section with the name `END` and no results |

The file does not contain the other operands, because `recording.py` can calculate them:

| Kind | Operand with the number n |
|---|---|
| `SPREAD` | `base + n * step + (mix(n) & (step - 1))` |
| `FIXED` | The same, but the result is a fraction with 23 bits. The operand is its floating-point number |
| `RANDOM` | `base \| (mix(n + 1) & step)` |
| `CASE` | It is in the file |

`mix` is the last step of [MurmurHash3](https://github.com/aappleby/smhasher/blob/07bb4de10a63e8cc2e1724865454eba635742383/src/MurmurHash3.cpp#L68-L77), which is in the public domain.

Before each calculation, the operands go to the registers M000 and M100. The operands that a section does not use are 0. Each column of M200 gets 100, 200, 300 and 400. A lane that an instruction does not write thus keeps this number.

## Tests

`test_find_tables.py` tests the calculation of the tables. `test_recording.py` tests the reader. It also builds `record.c` and `output.c` for the computer. It makes sure that the program and the reader use the same operands, and that the output goes only to the folder of the program.
