# Case recorder

A case is a short program for the CPU, the FPU or the VFPU, with the registers and the memory before it and after it. A console runs the cases, and we compare the results with our CPU. The [VFPU recorder](../vfpu_record/README.md) is different: it runs one instruction with many operands.

**We did not start the program on a console.** Do not start it before the owner of the console decides about the [cases with a risk](#cases-with-a-risk).

What the program does:

- It writes one file into its own folder: `cases.bin`. If it is there from a previous run, the program replaces it.
- It writes short programs into its own memory and runs them in user mode, with no access to the kernel.

What the program does not do:

- It does not write to the flash memory of the console, and it does not change the firmware or the settings. It refuses to write to a device that is not the Memory Stick or the computer.
- It does not read data that identifies you or your console.

If a case stops the program, the screen shows the name of its group. Hold the power switch up until the console goes off. The program closes the file after each group, so the file has all groups before this one. Keep it: the results are good, and the readers accept it as a file that is not complete.

## Build

You need pspdev in `~/pspdev`. Git ignores the results.

```bash
PSPDEV=~/pspdev PATH=$PATH:~/pspdev/bin make -C tools/case_record
```

`case_record.prx` is for PSPLINK, and `EBOOT.PBP` is for the Memory Stick. The starts are the same as those of the [VFPU recorder](../vfpu_record/README.md#for-the-owner-of-the-console), but there is only one run.

## Groups

| File in `groups/` | Contents |
|---|---|
| `recorder.def` | One case for each unit, and the prefixes. These cases examine the recorder itself |
| `cpu.def` | Shifts, bits, comparisons, products, divisions, branches and `jalr` |
| `fpu.def` | Calculations with the four rounding modes and the flush bit, conversions, comparisons, branches and FCR31 |

All operands are our own. The groups are not complete yet.

## Add a case

`cases.def` includes the groups, and `instructions.h` makes the instruction words. A case has up to 8 instruction words and up to 12 words that are different from the usual first state. `make_usual_state` in `record.c` gives this state: each register has its own value, the prefixes have no effect, and FCR31 is 0.

`runner.S` puts the state into the registers, runs the code and reads the state. A case can change only the registers of the [state](#state) and the 8 words at `$6`. It must not use `$24`, which has the address for the return.

## File format

All numbers have 32 bits, with the low byte first.

| Part | Contents |
|---|---|
| Start | `PSPCASE` and a zero byte, the version 1 of the format, the version of the firmware |
| Group | A name of 16 bytes, the kind, the number of cases, the cases, a CRC-32 of all these bytes |
| End | A group with the name `END` and no cases |

Each case has 8 instruction words, the state before and the state after. A short program has zeros at its end, and a zero is `nop`. The file contains all operands, so a reader does not calculate them.

## State

A group of the kind 0 has the first 20 words. A group of the kind 1 has all 160 words.

| Words | Contents |
|---|---|
| 0 to 3 | The registers `$2` to `$5` |
| 4, 5 | HI and LO |
| 6 | `$31` minus the address of the first instruction. It is 0 before the case |
| 7 to 10 | `$f0` to `$f3` |
| 11 | The status register of the FPU, FCR31 |
| 12 to 19 | The memory of the case. `$6` has its address, which is a multiple of 64 |
| 20 to 147 | The VFPU registers: S000, S001, S002, S003, S010 and so on, to S733 |
| 148 to 151 | The prefixes S, T and D, and the condition bits: the control registers 128 to 131 |
| 152 to 159 | The state of the random numbers: the control registers 136 to 143 |

A case can end only at the word after its 8 instructions. No other register is in the file. The address in `$6` is not in the file, because it is different on each computer.

## Examine the file

This command finds a damaged or incomplete copy, and shows the list of the groups:

```bash
python3 -I tools/case_record/cases.py cases.bin
```

[Recording of cases](../../docs/testing.md#recording-of-cases) tells how to compare the file with our CPU.

## Tests

`test_cases.py` tests the reader. It also builds `record.c` and `cases.c` for the computer, with an invented CPU, and reads the file of this program. It does not test `runner.S`.

`test_instructions.py` needs pspdev. It examines the name of each instruction, and it finds registers that the assembler refuses, because we do not know what a console does with them. `tools/check.sh` does not start it.

## Cases with a risk

The recorder does not have these cases. Each one can stop the program or the console, and then the console needs a restart. The owner of the console decides about each line. No line writes to the flash memory.

| Case | Possible problem | Tests that keep their present values |
|---|---|---|
| A jump or branch in the delay slot of a different one | MIPS does not define the result. The program can continue at an address that is not correct | `cpu/delay_slots.rs`, all 7 |
| `jr` and `jalr` to an address with low bits that are not 0 | MIPS gives an address error, which stops a program in user mode | `cpu/branches.rs`, `a_register_jump_ignores_the_two_low_bits` |
| Shifts, `wsbh` and similar instructions with a value in a free field | A reserved instruction gives an exception | `cpu/bits.rs`, the 3 tests about free fields and `rs` |
| The function `0x18` with the operation 2 | The same | `cpu/bits.rs`, `function_18_does_nothing` |
| `jalr` with one register for the target and the link | MIPS does not define the result, and the assembler refuses it | `cpu/branches.rs`, `jalr_reads_the_target_before_it_links` |
| `ext` and `ins` with a field after bit 31 | MIPS does not define the result | None. Our machine stops |
| A write to FCR31 that sets a cause bit and its enable bit, or bit 17 | An FPU exception stops the program. Bit 17 stops a console, as the authors of pspautotests write | `fpu_control.rs`, the tests with an enable bit |
| Other bits of FCR31 than those that exist | The same, if a bit has a function that we do not know | `fpu_control.rs`, `status_register_keeps_only_the_bits_that_exist` |
| FCR25 to FCR28 | A control register that does not exist can give an exception | `fpu_control.rs`, `control_register_values` |
| `mfvc` and `mtvc` with a number that has no known function | The effect is not known | `vfpu_control.rs`, `other_control_registers_read_as_0_and_a_write_stops` |
| VFPU instructions with an overlap that the assembler refuses | The result is not known | None. Our machine stops |

`eret` is also not in the recorder, because it needs kernel mode. The MIPS32 manual gives its three cases.
