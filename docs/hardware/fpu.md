# FPU

The FPU is coprocessor 1 of the Allegrex CPU. It calculates with single-precision numbers of 32 bits. It has no double precision.

We did not measure these facts on our console. The label `documented` [1] means that other persons recorded the result on a console. They do not give the model. The vector unit is a different coprocessor and is not on this page.

## Registers

There are 32 registers of 32 bits, `$f0` to `$f31`. A register holds a number or an integer. The moves do not change the bits. `documented` [2]

The contents after a reset are a `guess`. We use 0 for all registers and for the status register. A test on a console that reads them first can give the answer.

## Control registers

| Number | Name | Value | Label |
|---|---|---|---|
| 0 | Revision | `0x00003351`. A write has no effect | `documented` [1] |
| 25 to 28 | None | They read as 0 | `documented` [1] |
| 31 | Status | See the next table | `documented` [1] |

All other numbers, and writes to 25 to 28, stop the emulator.

| Bits of the status register | Name | Function |
|---|---|---|
| 0 to 1 | Rounding mode | 0 is nearest, 1 is toward zero, 2 is up and 3 is down |
| 2 to 6 | Flags | The exceptions since the program cleared these bits |
| 7 to 11 | Enables | 1 lets the exception stop the program |
| 12 to 17 | Cause | The exceptions of the last arithmetic instruction |
| 23 | Condition | The result of the last comparison |
| 24 | Flush | See [Denormal results](#denormal-results) |

The functions come from [2]. A console keeps the bits 0 to 16, 23 and 24, and it reads all other bits that the test wrote as 0. `documented` [1]

Each group of exceptions has this sequence, from the lowest bit: inexact, underflow, overflow, division by zero, invalid. The cause has a sixth bit, "not implemented". `documented` [2]

## Exceptions

1. An arithmetic instruction writes its exceptions to the cause.
2. If an exception has its enable bit, the CPU starts exception 15. The destination and the flags do not change.
3. If not, the flags record the exceptions, and the destination gets the result.

A write to the status register also starts the exception if a cause bit and its enable bit are 1. These rules are `documented` [2]. The authors of [1] write that a set "not implemented" bit stops a console immediately.

| Case | Exceptions | Label |
|---|---|---|
| Square root of a negative number, 0 / 0 | Invalid | `documented` [1] |
| Multiplication with a NaN operand | Invalid | `documented` [1] |
| Overflow | Overflow and inexact | `documented` [1] |
| A denormal result that is not exact | Underflow and inexact | `documented` [1] |
| A result that is not exact | Inexact | `documented` [1] |
| A number that is not zero, divided by zero | Division by zero | `documented` [2] |
| A conversion of NaN or of a value that is too large | Invalid | `documented` [2] |
| Other arithmetic with a NaN operand | Invalid | `inferred` from the multiplication |
| An exact denormal result | None | `guess` |
| A result that the flush bit removes | Underflow and inexact | `guess` |

## Arithmetic

The result of `add.s`, `sub.s`, `mul.s`, `div.s` and `sqrt.s` is the exact result, rounded one time with the rounding mode. An exact zero from a sum is `-0` if the mode is "down", and `+0` in the other modes. `documented` [1]

`abs.s`, `neg.s` and `mov.s` change only the sign bit or nothing. The flush bit has no effect on them. `documented` [1] We do not change the status register for them, and we do this also for a NaN. This is a `guess`.

### NaN

- An operation that makes a new NaN gives `0x7FC00000`. `documented` [1]
- If an operand is a NaN, the result is that NaN with bit 22 set. The sign and the other bits stay. If the two operands are NaN, the result comes from the first one. `documented` [1]
- The test for two NaN operands used only NaN values with bit 22 set. For other pairs, the rule is a `guess`.

### Denormal results

- Denormal operands always have their full value. `documented` [1]
- If the flush bit is 0, a denormal result is correct. `documented` [1]
- If the flush bit is 1, a result that is smaller than the smallest normal number becomes zero with the same sign. The FPU examines this before the rounding, and the rounding mode has no effect. `documented` [1]
- `add.s` and `sub.s` do not flush the result if one operand is zero. `documented` [1]

## Conversions

- `round.w.s`, `trunc.w.s`, `ceil.w.s` and `floor.w.s` have a fixed mode. `cvt.w.s` and `cvt.s.w` use the rounding mode. `documented` [1]
- A value that is too large gives `0x7FFFFFFF` or `0x80000000`, with the sign of the value. `documented` [1]
- A NaN always gives `0x7FFFFFFF`. `documented` [1]

## Comparisons

The low four bits of the function field select the comparison. `documented` [2]

| Bit | The condition is true if |
|---|---|
| 0 | One operand is a NaN |
| 1 | The operands are equal. `+0` and `-0` are equal |
| 2 | The first operand is less than the second |
| 3 | No effect on the condition. A NaN operand gives the exception "invalid" |

A console gives these conditions for all 16 comparisons. `documented` [1] MIPS also gives the exception for a signaling NaN when bit 3 is 0. We do not do this, because we do not know which NaN values are signaling on this FPU. This is a `guess`.

## What we do not emulate

- **The branch directly after a comparison.** On a console, `bc1t` and the other branches use the old condition if they come directly after the comparison. `cfc1` reads the new one, and a branch after `ctc1` also uses the new one. `documented` [1] Our branch always uses the new condition. Compilers put an instruction between them, so correct programs do not see a difference.
- **Timing.** Each instruction is complete immediately.

## Open questions

Each question needs a test program on a console.

- Which exceptions does an exact denormal result give? Which does a flushed result give? Read the status register after `mul.s`.
- Do `abs.s` and `neg.s` change the status register for a NaN? Read it after them.
- Which NaN values give an exception in a comparison with bit 3 at 0? Compare `0x7FC00000` and `0x7F800001` with 1.
- Do `bc1t` and an interrupt between the comparison and the branch give the old or the new condition?

## Sources

1. pspautotests, [`tests/cpu/fpu`](https://github.com/hrydgard/pspautotests/tree/master/tests/cpu/fpu). We used the results in the files `denormal`, `fcr`, `fpu`, `fpu_branch_hazard`, `fpu_nan`, `rounding` and `roundmode`
2. MIPS Technologies, MIPS IV Instruction Set, revision 3.2, 1995, appendix B
