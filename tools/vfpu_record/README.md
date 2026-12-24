# VFPU recorder

This program runs on a PSP. It gives numbers to the vector unit of the CPU (the VFPU) and writes the results to a file. We use the file to calculate the tables of the special functions, such as sine and square root. It also answers questions of the [VFPU page](../../docs/hardware/vfpu.md#open-questions).

## For the owner of the console

What the program does:

- It makes the folder `VFPUREC` on the Memory Stick and writes the file `vfpu.bin` in it. If this file is there from a previous run, the program replaces it.
- It calculates. It shows text on the screen, and it reads the buttons at the end.

What the program does not do:

- It does not write to the flash memory of the console, and it does not change the firmware or the settings.
- It runs as a usual program in user mode, with no access to the kernel.
- It does not read data that identifies you or your console. The file contains the version of the firmware, the instructions and their results.

You need a console that can start homebrew programs, and 40 MB of free space on the Memory Stick. We estimate a time of less than two minutes. We did not measure it on a console.

1. Copy the program to the Memory Stick. See [Build](#build).
2. Charge the battery, or connect the power supply.
3. Start "VFPU recorder" from the Game menu. The screen shows the number of the part.
4. Wait for the text "Complete". Do not remove the Memory Stick before that.
5. Push the cross button. The console goes back to its menu.
6. Copy `VFPUREC/vfpu.bin` to your computer. You can then delete the folder and the program.
7. Write down the model of the console, for example PSP-1001. The file does not contain it.

If the screen shows "ERROR", or if the program stops for more than five minutes, hold the power switch up until the console goes off. Send us the number of the part. The small parts are first, so an incomplete file is also useful.

Do not put the file in git.

## Build

You need pspdev in `~/pspdev`. Build in a copy of this folder or here. Git ignores the results.

```bash
PSPDEV=~/pspdev PATH=$PATH:~/pspdev/bin make -C tools/vfpu_record
```

Copy `EBOOT.PBP` to the folder `PSP/GAME/VFPUREC` of the Memory Stick. This is for custom firmware.

Firmware 1.50 without changes needs two folders. Add the word `kxploit` to the command. Copy the folders `vfpu_record` and `vfpu_record%` to `PSP/GAME`.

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

The table of a function probably has 128 segments, each with a polynomial of degree 2. The [PPSSPP project](https://github.com/hrydgard/ppsspp/issues/16946) gives this form. It is `documented`, but we did not measure it. Each segment gets 4096 operands. A small offset, which looks random, makes sure that all low bits occur. Two parts of 65,536 operands have no gaps. They show how the hardware removes the low bits.

`vcos`, `vnrcp`, `vnsin`, `vrexp2` and `vrot` probably use the same tables, so they have only operands for a test.

**The operands for the test are separate.** They are the sections of the kind `RANDOM` and `CASE`. Each function with a table has 196,608 random operands and 48 special numbers. Do not use them to calculate a table. If an operand is also in a different section, remove it from the calculation.

The other sections answer these questions:

- `vlgb`, `vsbz`, `vwbn` and `vsbn` of special numbers
- `vcst` with the numbers 0 and 20 to 31, and 1 and 19 as a comparison
- The prefixes S, T and D of `vcmovt`, `vcmovf`, `vmmul`, `vmscl`, `vmmov`, `vmidt`, `vtfm4`, `vcrsp` and `vqmul`
- `vmov.p` with the lanes z and w in the prefix
- The rounding of `vadd`, `vsub`, `vmul`, `vdiv` and `vdot`

This run does not answer the questions about the registers 131 and 132, the state after a reset, `lvl.q`, and bit 1 of the offset of `lv.q` and `sv.q`. Those tests need a different program.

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

`mix` is the last step of [MurmurHash3](https://github.com/aappleby/smhasher/blob/master/src/MurmurHash3.cpp), which is in the public domain.

Before each calculation, the operands go to the registers M000 and M100. The operands that a section does not use are 0. Each column of M200 gets 100, 200, 300 and 400. A lane that an instruction does not write thus keeps this number.

## Tests

`test_recording.py` tests the reader. It also builds `record.c` for the computer, and makes sure that the program and the reader use the same operands.
