# Case recorder

A case is a short program for the CPU, the FPU or the VFPU, with the registers and the memory before it and after it. A console runs the cases, and we compare the results with our CPU. The [VFPU recorder](../vfpu_record/README.md) is different: it runs one instruction with many operands.

The program for the PSP is not complete yet. This folder has the file format and its reader.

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

## Cases with a risk

The recorder does not have these cases. Each one can stop the program or the console, and then the console needs a restart. The owner of the console decides about each line. No line writes to the flash memory.

| Case | Possible problem | Tests that keep their present values |
|---|---|---|
| A jump or branch in the delay slot of a different one | MIPS does not define the result. The program can continue at an address that is not correct | `cpu/delay_slots.rs`, all 7 |
| `jr` and `jalr` to an address with low bits that are not 0 | MIPS gives an address error, which stops a program in user mode | `cpu/branches.rs`, `a_register_jump_ignores_the_two_low_bits` |
| Shifts, `wsbh` and similar instructions with a value in a free field | A reserved instruction gives an exception | `cpu/bits.rs`, the 3 tests about free fields and `rs` |
| The function `0x18` with the operation 2 | The same | `cpu/bits.rs`, `function_18_does_nothing` |
| `ext` and `ins` with a field after bit 31 | MIPS does not define the result | None. Our machine stops |
| A write to FCR31 that sets a cause bit and its enable bit, or bit 17 | An FPU exception stops the program. Bit 17 stops a console, as the authors of pspautotests write | `fpu_control.rs`, the tests with an enable bit |
| Other bits of FCR31 than those that exist | The same, if a bit has a function that we do not know | `fpu_control.rs`, `status_register_keeps_only_the_bits_that_exist` |
| FCR25 to FCR28 | A control register that does not exist can give an exception | `fpu_control.rs`, `control_register_values` |
| `mfvc` and `mtvc` with a number that has no known function | The effect is not known | `vfpu_control.rs`, `other_control_registers_read_as_0_and_a_write_stops` |
| VFPU instructions with an overlap that the assembler refuses | The result is not known | None. Our machine stops |

`eret` is also not in the recorder, because it needs kernel mode. The MIPS32 manual gives its three cases.
