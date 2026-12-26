# FPU

The FPU is coprocessor 1 of the Allegrex CPU. It calculates with single-precision numbers of 32 bits. It has no double precision.

We did not measure these facts on our console. The label `documented` [1] means that other persons recorded the result on a console. They do not give the model. The vector unit is a different coprocessor and is not on this page.

## Registers

There are 32 registers of 32 bits, `$f0` to `$f31`. A register holds a number or an integer. The moves do not change the bits. `documented` [2]

The contents after power-on are a `guess`. A [reset of the CPU](cpu.md#reset) keeps them. We use 0 for all registers and for the status register. A test on a console that reads them first can give the answer.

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
| Multiplication with a signaling NaN operand | Invalid | `inferred`. See [NaN](#nan) |
| Overflow | Overflow and inexact | `documented` [1] |
| A denormal result that is not exact | Underflow and inexact | `documented` [1] |
| A result that is not exact | Inexact | `documented` [1] |
| A number that is not zero, divided by zero | Division by zero | `documented` [2] |
| A conversion of NaN or of a value that is too large | Invalid | `documented` [2] |
| Other arithmetic and all comparisons with a signaling NaN operand | Invalid | `documented` [2] |
| Arithmetic with a quiet NaN operand | None | `documented` [2] |
| An exact denormal result | None, or underflow if its enable bit is 1 | `documented` [2] |
| A result that the flush bit removes | Underflow and inexact | `guess` |

## Arithmetic

The result of `add.s`, `sub.s`, `mul.s`, `div.s` and `sqrt.s` is the exact result, rounded one time with the rounding mode. An exact zero from a sum is `-0` if the mode is "down", and `+0` in the other modes. `documented` [1]

`abs.s`, `neg.s` and `mov.s` change only the sign bit or nothing. The flush bit has no effect on them. `documented` [1] `abs.s` and `neg.s` change the cause as arithmetic instructions do, and `mov.s` does not. `documented` [2] For a NaN, we also change only the sign bit. This is a `guess`.

### NaN

- An operation that makes a new NaN gives `0x7FC00000`. `documented` [1]
- If an operand is a NaN, the result is that NaN with bit 22 set. The sign and the other bits stay. If the two operands are NaN, the result comes from the first one. `documented` [1]
- MIPS has quiet NaN values, which give no exception in arithmetic, and signaling NaN values, which do [2]. On this FPU, a NaN with bit 22 at 1 is quiet, and a NaN with bit 22 at 0 is signaling. `inferred` from two results in [1]:
  - `c.eq.s` with two values `0x7FC00000` gives no exception.
  - `mul.s` gives the exception "invalid". The program `fcr.prx` contains `0x7FBFFFFF` as its NaN constant, not `0x7FC00000`.
- MIPS makes the new NaN `0x7FBFFFFF` [2], but a console makes `0x7FC00000` [1]. We use the value from the console.
- The test for two NaN operands used only NaN values with bit 22 set. For other pairs, the rule is a `guess`.

### Denormal results

- Denormal operands always have their full value. `documented` [1]
- If the flush bit is 0, a denormal result is correct. `documented` [1]
- If the flush bit is 1, a tiny result becomes zero with the same sign. This occurs in all rounding modes. `documented` [1]
- To find if a result is tiny, round it to 24 bits as if the exponent had no limit. It is tiny if it is then smaller than the smallest normal number. `documented` [2] The results in [1] agree, but no case there shows a difference from a check before the rounding.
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
| 3 | No effect on the condition. If it is 1, a quiet NaN also gives the exception "invalid" |

A console gives these conditions for all 16 comparisons. `documented` [1] A signaling NaN gives the exception in all comparisons. `documented` [2]

## What we do not emulate

- **The branch directly after a comparison.** On a console, `bc1t` and the other branches use the old condition if they come directly after the comparison. `cfc1` reads the new one, and a branch after `ctc1` also uses the new one. `documented` [1] Our branch always uses the new condition. MIPS I to III need one instruction between them [2], so correct programs do not see a difference.
- **Timing.** Each instruction is complete immediately.

## Open questions

Each question needs a test program on a console.

- Which exceptions does a flushed result give? Read the status register after `mul.s`.
- What is the result of `abs.s` and `neg.s` for `0x7F800001`?
- Does `mul.s` with `0x7FC00000` give no exception? Read the status register after it.
- Does the FPU find a tiny result before or after the rounding? With the flush bit at 1, multiply `0x3F800001` by `0x007FFFFF`.
- Do `bc1t` and an interrupt between the comparison and the branch give the old or the new condition?

## Sources

1. pspautotests, [`tests/cpu/fpu`](https://github.com/hrydgard/pspautotests/tree/59f23c0475926067c3605a05d9e58ec7d13904f8/tests/cpu/fpu). We used the results in the files `denormal`, `fcr`, `fpu`, `fpu_branch`, `fpu_branch_hazard`, `fpu_nan`, `rounding` and `roundmode`
2. [MIPS IV Instruction Set](https://www.cs.cmu.edu/afs/cs/academic/class/15740-f97/public/doc/mips-isa.pdf), revision 3.2, appendix B
