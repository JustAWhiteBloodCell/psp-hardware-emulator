# VFPU

The VFPU is coprocessor 2 of the Allegrex CPU. It calculates with vectors and matrices of single-precision numbers.

The label `verified` means that we measured the fact on our PSP-1001 with the [VFPU recorder](../../tools/vfpu_record/README.md). The other facts are from sources. The label `documented` [1] means that other persons recorded the result on a console. They do not give the model. The authors of [2] ran their tests on a PSP-3000, and some of them also on a PSP-1000.

## Registers

There are 128 registers of 32 bits, in 8 matrices with 4 columns and 4 rows. `S123` is the register in matrix 1, column 2 and row 3. A register holds a number or an integer, and the moves do not change the bits. `documented` [1]

An instruction uses them as a single value, or as a vector or matrix. The size of a vector or matrix is 2 (pair), 3 (triple) or 4 (quad). Bits 7 and 15 of the instruction give the size: neither for a single value, bit 7 for a pair, bit 15 for a triple, and the two bits for a quad. `documented` [3]

The number of a register has 7 bits:

| Bits | Single value | Vector or matrix |
|---|---|---|
| 0 and 1 | Column | The line: a column, or a row if bit 5 is 1. For a matrix, this is the first line |
| 2 to 4 | Matrix | Matrix |
| 5 | Row, bit 0 | 0 uses columns, and 1 uses rows |
| 6 | Row, bit 1 | The first lane is 0, or 1 for a triple and 2 for a pair or quad |

`documented` [3] for all numbers that the assembler permits. The console also accepts the other numbers for `vmmov`: after line 3 comes line 0, and after lane 3 comes lane 0. `documented` [1] We use the same rule for all vectors. This is `inferred`, because a matrix instruction works on one vector after the other.

If a matrix uses rows as its lines, it is the transposed matrix. The assembler writes it as `E`, and not as `M`.

The contents after power-on are a `guess`. A [reset of the CPU](cpu.md#reset) keeps them. We use `0x7F800001` for all registers. `threadman.prx` of firmware 1.50 gives this value to the registers of a new thread.

## Control registers

`mfvc` and `mtvc` use the numbers from 128. `vmfvc` and `vmtvc` use the same registers.

| Number | Function | Bits that exist | Label |
|---|---|---|---|
| 128 | Prefix S | 0 to 19 | `documented` [1] |
| 129 | Prefix T | 0 to 19 | `documented` [1] |
| 130 | Prefix D | 0 to 11 | `documented` [1] |
| 131 | The six condition bits | 0 to 5 | `inferred`. A branch on bit 6 or 7 finds 0 after a write of `0xFF` [1] |
| 132 | Not known | It reads as 0 | `documented` [1] |
| 133, 134 | None | They read as 0 | `documented` [1] |
| 135 | Revision. It is `0x7772CEAB` | All, but a program cannot write them | `documented` [1], [2] |
| 136 to 143 | State of the random numbers | 0 to 19. The other bits are always those of `0x3F800000` | `documented` [1] |
| From 144 | None | They read as 0 | `documented` [1] |

The console results for the registers that read as 0 come from `vmfvc`. We use them also for `mfvc`. This is `inferred`.

The kernel of firmware 1.50 saves and loads the registers 128 to 132 and 136 to 143 when it changes the thread. For a new thread, it uses 0 for register 132. Thus we accept a write of 0 to register 132. All other writes to 132, 133, 134, 135 and from 144 stop the machine.

After power-on, the prefixes have no effect. The condition bits are 1, and the state of the random numbers is 1, 2, 4, 8, 0, 0, 0 and 0. These values are a `guess`. `threadman.prx` gives them to a new thread.

## Prefixes

A prefix changes the operands or the result of the next vector instruction. `vpfxs`, `vpfxt` and `vpfxd` write the registers 128 to 130.

- The next instruction that calculates uses the three prefixes one time. Then they have no effect: 128 and 129 contain `0xE4`, and 130 contains 0. This occurs also if the instruction has no use for one of them. `documented` [1]
- `mfv`, `mtv`, `mfvc`, all loads and stores, `vnop`, `vsync`, `vflush` and the instructions of the CPU do not use the prefixes and do not clear them. `documented` [1] The text of [2] says that `vnop` clears them, but the recording of a console shows that it does not.
- A prefix stays active through a jump, a branch and a system call. `documented` [1]

### Source prefixes

S changes the first operand, and T changes the second one. Each lane has these bits. `documented` [1], [2]

| Bits | Function |
|---|---|
| 0 to 7 | Two bits for each lane: the lane of the operand to use |
| 8 to 11 | One bit for each lane: set the sign bit to 0 |
| 12 to 15 | One bit for each lane: use a constant |
| 16 to 19 | One bit for each lane: change the sign bit. This is the last step |

If the constant bit is 1, the two lane bits and the bit from 8 to 11 select the constant:

| | 0 | 1 | 2 | 3 |
|---|---|---|---|---|
| Bit is 0 | 0 | 1 | 2 | 1/2 |
| Bit is 1 | 3 | 1/3 | 1/4 | 1/6 |

1/3 is `0x3EAAAAAB`, and 1/6 is `0x3E2AAAAB`. `documented` [2]

A prefix can select a lane that a short vector does not have, for example `z` for a pair. See [Lanes outside the vector](#lanes-outside-the-vector).

### Destination prefix

| Bits | Function |
|---|---|
| 0 to 7 | Two bits for each lane: 1 limits the result to 0 to 1, and 3 limits it to -1 to 1. 0 and 2 have no effect |
| 8 to 11 | One bit for each lane: do not write the register |

`documented` [1], and the value 2 is `documented` [2]. A NaN stays as it is. The limit "0 to 1" changes `-0` to `+0`, and the limit "-1 to 1" keeps `-0`. `documented` [1]

## Loads and stores

| Instruction | Function | Label |
|---|---|---|
| `lv.s`, `sv.s` | Access one register. The address must be a multiple of 4 | `documented` [2] |
| `lv.q`, `sv.q` | Access a quad. The address must be a multiple of 16 | `documented` [2] |
| `lvl.q`, `svl.q` | Access the words from the start of the 16-byte block to the address. They belong to the last lanes | `documented` [2] |
| `lvr.q`, `svr.q` | Access the words from the address to the end of the 16-byte block. They belong to the first lanes | `documented` [2] |

- The two low bits of the offset are not a part of the address. For the single accesses, they are the bits 5 and 6 of the register number. For the others, bit 0 is bit 5 of the register number, and bit 1 selects the second instruction of a pair. `documented` [3]
- `lvl.q`, `lvr.q`, `svl.q` and `svr.q` ignore the two low bits of the address. `documented` [2]
- An address that is not aligned gives the address errors 4 and 5. `documented` [2] for `lv.q` and `sv.q`. It is `inferred` for `lv.s` and `sv.s`, because [2] calls it a fault.
- `sv.q` with bit 1 has the name "write back" in the assembler. `documented` [3] We make a normal store, because we have no cache. This is a `guess`. `lv.q` with bit 1 stops the machine.

If bit 30 of Status is 0, each instruction of the VFPU gives exception 11, and bits 28 and 29 of Cause contain 2. See [cpu.md](cpu.md#exceptions). This is `documented` for coprocessor instructions in the MIPS manual. For the opcodes that MIPS does not use for coprocessor 2, it is `inferred`: a note in [1] tells that the first VFPU instruction of a program makes the kernel turn on the VFPU.

## Moves

| Instruction | Function | Label |
|---|---|---|
| `mfv`, `mtv` | Move between a CPU register and a VFPU register | `documented` [2] |
| `mfvc`, `mtvc` | Move between a CPU register and a control register | `documented` [2] |
| `vmfvc`, `vmtvc` | Move between a VFPU register and a control register | `documented` [2] |
| `vmov` | Move a vector. It uses the prefixes S and D | `documented` [1] |
| `vmmov` | Move a matrix | `documented` [1] |

`vmov` reads all lanes before it writes one. `documented` [1]

These cases stop the machine, because we do not know the result:

- `vmfvc` or `vmtvc` with a prefix that has an effect. For `vmmov`, see [Prefixes of matrices](#prefixes-of-matrices).
- `vmtvc` to a prefix register.
- `vmmov` between two matrices that have common registers, but are not the same. The assembler refuses it, and [2] says that the result is not correct.

`vnop`, `vsync` and `vflush` wait. Each instruction of our VFPU is complete immediately, so they have no effect.

## Arithmetic

| Instruction | Function in each lane | Label |
|---|---|---|
| `vadd`, `vsub`, `vmul`, `vdiv` | S + T, S - T, S * T, S / T | `documented` [1] |
| `vscl` | S * the single value T | `documented` [1] |
| `vcrs.t` | The half cross product: (Sy * Tz, Sz * Tx, Sx * Ty) | `documented` [2] |
| `vmin`, `vmax` | The smaller or larger of S and T | `documented` [1] |
| `vabs`, `vneg` | A move that sets the bits "absolute" or "change the sign" of the prefix S | `documented` [1] |
| `vsat0`, `vsat1` | A move that limits the result to 0 to 1, or to -1 to 1 | `documented` [1] |
| `vocp` | 1 - S | `documented` [1] |
| `vsgn` | -1, 0 or 1. The result for a NaN is -1 or 1 | `documented` [1] |

- A denormal operand counts as zero with the same sign. A result that is too small becomes zero with the same sign. `documented` [1]
- The result is rounded to the nearest number, and to an even number if two are equally near. The status register of the FPU has no effect. `documented` [1] for all four calculations. Our `vmul` and `vdiv` agree with 118,416 and 110,224 recorded results of [4]. `verified`: our calculations agree with 147,456 results of `vadd.s`, 16,384 of `vsub.s`, 65,536 of `vmul.s` and 65,536 of `vdiv.s` from our PSP-1001 with the VFPU recorder. Some of the operands of `vadd` have a large difference between the exponents.
- A NaN result is always `0x7F800001` for `vadd` and `vsub`. For `vmul`, `vdiv` and `vscl`, its sign is the sign of S times the sign of T. `documented` [1]
- `vmin`, `vmax` and the instructions that sort do not change the bits of the value. For the comparison, a denormal is zero. If the two are equal, the result is T. A NaN is larger than infinity, and a NaN with a sign is smaller than -infinity. `documented` [1]

### Prefixes with a fixed part

Some instructions replace a part of a prefix. The other part of the prefix of the program stays active. For example, `vone` with the prefix "change the sign" gives -1. The files `prefix_consume` and `prefix_sat` of [1] agree with this rule for the instructions that they contain. For the others, it is `inferred`.

| Instruction | Fixed part |
|---|---|
| `vscl` | T uses the first lane in all lanes |
| `vcrs.t` | S uses the lanes y, z, x, and T uses z, x, y |
| `vocp` | S changes the sign, and the constant 1 is the other operand |
| `vzero`, `vone`, `vidt` | S contains constants |
| `vsat0`, `vsat1`, `vsocp` | D contains the limits |
| `vfad`, `vavg` | T contains the constant 1, 1/2, 1/3 or 1/4 in four lanes |
| `vhdp` | The last lane of S is the constant 1 |
| `vdet` | T uses the lanes y, x, and changes the sign of the second one |

### Lanes outside the vector

If a prefix selects a lane that a short vector does not have, the result of this lane is 0. This is `verified` for `vmov.p` with the lanes `z` and `w`: PSP-1001, VFPU recorder. It is `documented` [1] for the instructions in the file `prefix_lanes`. It is `inferred` for the other instructions of the table in [Arithmetic](#arithmetic).

The [dot product](#dot-product) always uses four lanes. For a short vector, the operands of the other lanes are 0, but a constant from a prefix has an effect. `documented` [1] If the prefix of such a lane selects a register of the vector and the product is not zero, the machine stops.

### Instructions with more than one step

`vdiv`, `vtfm`, `vhtfm`, `vcrsp` and `vqmul` calculate one lane after the other, from the last lane to the first. Only the first step uses the prefixes. Thus the first lane of each prefix has an effect on the last lane of the result. `verified` for `vtfm4.q`, for S and D of `vcrsp.t` and `vqmul.q`: PSP-1001, VFPU recorder. `documented` [1] for `vdiv` and for the order of `vcrsp`. It is `inferred` for the others.

`vcrsp.t` does the steps of `vqmul.q`, but `w` of the two operands does not exist. A product with a missing lane is 0, also if its other operand is infinity. For example, the last step of the two is Sx * Ty - Sy * Tx + Sz * Tw + Sw * Tz. With the lanes `w`, `z`, `y`, `x` in the prefix S, `vcrsp.t` thus gives -Sz * Tx + Sx * Tz. `verified` for this prefix: PSP-1001, VFPU recorder. The rule is `inferred` from it.

These cases stop the machine:

- `vdiv` if the result has some registers of an operand, but is not the same vector.
- `vcrsp` if the result has registers of T, and `vqmul`, `vtfm` and `vhtfm` if it has registers of an operand. For `vcrsp`, a common register of the result and S is permitted: each step finds the results of the steps before it. `documented` [1]
- `vcrsp` and `vqmul` with an absolute value or a constant in the prefix T.
- `vcrsp` and `vqmul` of a single value or a pair with a prefix S that has an effect.

#### Prefix T of vcrsp and vqmul

The two instructions ignore a different sequence of the lanes and a negative sign in the prefix T.

| Prefix T | Instructions | Label |
|---|---|---|
| `0x1B`, the lanes `w`, `z`, `y`, `x` | `vcrsp.t`, `vqmul.q` | `verified`: PSP-1001, VFPU recorder, 32 calculations of each |
| `0x200E4`, a negative lane `y` | `vcrsp.t`, `vqmul.q` | `verified`: PSP-1001, VFPU recorder, 32 calculations of each |
| All other sequences and signs, and all other sizes | | `inferred` from these two values. The emulator gives a warning for each value |
| An absolute value or a constant | | We do not know the result, so the machine stops |

## Dot product

| Instruction | Function | Label |
|---|---|---|
| `vdot` | The sum of S * T for all lanes | `documented` [1] |
| `vhdp` | The same, but the last lane of S is 1 | `documented` [1] |
| `vdet.p` | Sx * Ty - Sy * Tx | `documented` [2] |
| `vfad` | The sum of the lanes of S | `documented` [2] |
| `vavg` | The mean of the lanes of S | `documented` [1] |
| `vcrsp.t` | The cross product | `documented` [1] |
| `vqmul.q` | The product of two quaternions | `documented` [2] |

The console does not round after each addition. It uses these steps. `documented` [4]

1. A denormal operand becomes zero.
2. Each product keeps 2 bits more than a number has. If a lost bit was 1, the last bit that stays becomes 1.
3. The products move to the largest exponent of the four. The bits that move out are lost.
4. The sum is exact.
5. The 2 additional bits are lost, without rounding. If the result is then 0, it is `-0` for a negative sum and `+0` for the others.
6. The result is rounded to the nearest number, as for `vadd`.

If the result is a NaN, it is always `0x7F800001`.

We compared 214,530 recorded results of `vdot.q`, 65,536 vectors of `vtfm4.q` and 262,144 columns of `vmmul.q` from [4]. All agree. For the other instructions that make a sum, the steps are `inferred`. The smaller recordings of [1] agree with them.

The assembler has only one size for `vdet`, `vcrsp` and `vqmul`. The console accepts `vdet` with all sizes. `documented` [1] for `vdet.s` and `vcrsp.p`, which is `vqmul` with two lanes.

## Constants

| Instruction | Function | Label |
|---|---|---|
| `vzero`, `vone` | 0 or 1 in all lanes | `documented` [1] |
| `vidt.q` | One line of the identity matrix. The line of the register number gives the lane that is 1 | `documented` [2] |
| `vidt.p` | The same with bit 0 of the line | `inferred` from `vidt.q` |
| `vcst` | A constant of the table in [2], with a number from 1 to 19. The numbers 0 and 20 to 31 give 0 | `documented` [2]. `verified` for 0, 1 and 19 to 31: PSP-1001, VFPU recorder |
| `viim` | An integer with 16 bits and a sign | `documented` [2] |
| `vfim` | A [half-precision number](#half-precision-numbers) | `documented` [1] |

`vcst`, `viim` and `vfim` use the prefix D. S and T have no effect. This is `inferred`.

## Instructions that mix the lanes

| Instruction | Result | Label |
|---|---|---|
| `vsrt1.q` | min(x, y), max(x, y), min(z, w), max(z, w) | `documented` [1] |
| `vsrt2.q` | min(x, w), min(y, z), max(y, z), max(x, w) | `documented` [1] |
| `vsrt3.q` | max(x, y), min(x, y), max(z, w), min(z, w) | `documented` [1] |
| `vsrt4.q` | max(x, w), max(y, z), min(y, z), min(x, w) | `documented` [1] |
| `vbfy1` | x + y, x - y, z + w, z - w | `documented` [1] |
| `vbfy2.q` | x + z, y + w, x - z, y - w | `documented` [1] |
| `vsocp` | 1 - x, x, 1 - y, y, with the limits 0 and 1 | `documented` [1] |

If two lanes are equal but have different bits, `vsrt1` and `vsrt2` give the first lane two times. `vsrt3` and `vsrt4` give the second lane two times. This is important only for `-0` and denormals. `documented` [1]

With a prefix S or T that has an effect, these instructions stop the machine.

## Conversions

| Instruction | Function | Label |
|---|---|---|
| `vf2in`, `vf2iz`, `vf2iu`, `vf2id` | Number * 2^n to an integer. It rounds to the nearest integer (even if two are equally near), to zero, up or down | `documented` [1] |
| `vi2f` | Integer / 2^n to the nearest number | `documented` [1] |
| `vf2h`, `vh2f` | To or from [half precision](#half-precision-numbers) | `documented` [1] |
| `vc2i`, `vs2i` | An integer with 8 or 16 bits to the high bits of 32 bits | `documented` [1] |
| `vus2i` | An integer with 16 bits to bits 15 to 30 | `documented` [1] |
| `vuc2ifs` | An integer with 8 bits, four times one after the other, and then one bit to the right | `documented` [1] |
| `vi2c`, `vi2s` | The high 8 or 16 bits | `documented` [1] |
| `vi2uc`, `vi2us` | Bits 23 to 30, or 15 to 30. A negative integer gives 0 | `documented` [1] |
| `vt4444`, `vt5551`, `vt5650` | A color with 32 bits to 16 bits. The low bits of each part are lost | `documented` [1] |

- `vf2i` limits the result to the integers with 32 bits. Each NaN gives `0x7FFFFFFF`. A denormal gives 0 for all types of rounding. `documented` [1]
- The first lane uses the low bits of a register, and the next lane uses the higher bits. `documented` [1]
- The prefix S changes the bits of the operand before the conversion. The prefix D has one lane for each register of the result, and the limits compare the bits as a number. `documented` [1] for the instructions in the files `prefix_unpack` and `prefix_consume`. It is `inferred` for the others.
- The sizes are those that the assembler permits. `vc2i` and `vuc2ifs` also accept the size "quad" and use the first lane. `documented` [1] Other sizes stop the machine.
- If the prefix S selects a lane outside the vector, the console repeats a value of an earlier instruction. `documented` [1] We do not emulate this value, so the machine stops. This is not necessary for `vf2i` and `vi2f`, which follow the rule for [lanes outside the vector](#lanes-outside-the-vector). That is `inferred`.

### Half-precision numbers

`vf2h` does not round: the bits that do not fit are lost. Thus `0x477FF000`, which is near 65536, gives the largest number `0x7BFF`. From 65536, the result is infinity. A number that is too small for a normal half-precision number gives zero with the same sign. `documented` [1]

`vh2f` gives zero with the same sign for a denormal. `documented` [1]

The fraction of a NaN does not move in the two directions: its 10 low bits stay. Thus `vf2h` changes `0x7FC00000` to `0x7C00`, which is infinity. `documented` [1]

## Comparisons

`vcmp` writes the condition bits. Bits 0 to 3 belong to the lanes. Bit 4 is 1 if a lane is true, and bit 5 is 1 if all lanes are true. The bits of lanes that the vector does not have keep their values. `documented` [1]

| Number | Condition | Number | Condition |
|---|---|---|---|
| 0 `FL` | Never | 8 `EZ` | S is 0 |
| 1 `EQ` | S = T | 9 `EN` | S is a NaN |
| 2 `LT` | S < T | 10 `EI` | S is infinity |
| 3 `LE` | S <= T | 11 `ES` | S is a NaN or infinity |
| 4 `TR` | Always | 12 `NZ` | S is not 0 |
| 5 `NE` | S is not equal to T | 13 `NN` | S is not a NaN |
| 6 `GE` | S >= T | 14 `NI` | S is not infinity |
| 7 `GT` | S > T | 15 `NS` | S is not a NaN and not infinity |

With a NaN, the conditions 1, 2, 3, 6 and 7 are false, and 5 is true. A denormal counts as 0. `documented` [1]

| Instruction | Function | Label |
|---|---|---|
| `vscmp` | -1, 0 or 1 if S is less than, equal to or greater than T. A NaN has the same order as for `vmin` | `documented` [1] |
| `vsge`, `vslt` | 1 if S >= T or S < T, and 0 if not or for a NaN | `documented` [1] |
| `vcmovt`, `vcmovf` | Move S if a condition bit is 1 or 0. The number 6 uses the bit of each lane | `documented` [1] |
| `bvt`, `bvf`, `bvtl`, `bvfl` | Branch if a condition bit is 1 or 0 | `documented` [1] |

- The numbers 6 and 7 for a branch, and 7 for a move, use a condition that is always 0. `documented` [1]
- Bit 20 has no effect on `vcmovt` and `vcmovf`. `documented` [1]
- `vcmp` stops the machine if a prefix selects a lane outside the vector, because we do not know the result.
- `vcmovt` and `vcmovf` use the three prefixes. S changes the operand, and T changes the old values of the result register. Each lane takes one of the two, and then D operates on all lanes. Thus a lane that does not move can also change. `verified` for the size "quad": PSP-1001, VFPU recorder. `documented` [2] for S with all sizes. For a pair or a triple, a prefix T or D that has an effect stops the machine, because we have no recorded result.

## Exponents

These instructions have only a form for single values. Other sizes stop the machine.

| Instruction | Function | Label |
|---|---|---|
| `vsbn` | Replaces the exponent of S. The new one is the low 8 bits of the integer T + 127 | `documented` [1], and `verified` for normal numbers: PSP-1001, VFPU recorder |
| `vsbz` | Replaces the exponent of S with that of 1, and removes the sign | `documented` [2], and `verified`: PSP-1001, VFPU recorder |
| `vlgb` | The exponent of S as a number, for example 6 for 100 | `documented` [2], and `verified`: PSP-1001, VFPU recorder |
| `vwbn` | Replaces the exponent of S with the 8 bits of the instruction, and moves the fraction | `documented` [2] |

- `vsbn` keeps zero, infinity and NaN. `documented` [1] and [2] `vsbz` keeps zero, denormals and NaN with their sign, and infinity gives 1. `verified`: PSP-1001, VFPU recorder
- `vlgb` of zero or a denormal is minus infinity, and infinity stays as it is. `verified`: PSP-1001, VFPU recorder
- `vlgb` of a NaN keeps the sign, and moves the 7 low bits of the fraction to its 7 high bits. The other bits of the fraction become 0. Thus `0x7F800001` gives `0x7F810000`, `0xFFC00000` gives `0xFF800000`, and `0x7FFFFFFF` gives `0x7FFF0000`. These three results are `verified`: PSP-1001, VFPU recorder. The rule for all other NaN values is `inferred` from them.
- `vwbn` moves the significand, with its hidden bit, by the difference between the two exponents. It moves to the left if the old exponent is larger or equal, and to the right if not. The console uses only the low 4 bits of the difference. `documented` [2], and the results in [1] agree. If the old exponent is 0 or 255, the result is a bitwise OR of S and the new exponent. `documented` [1]

## Special functions

| Instruction | Function | Table | Label |
|---|---|---|---|
| `vrcp`, `vnrcp` | 1 / S, -1 / S | `vrcp` | `verified` |
| `vsqrt` | The square root of S | `vsqrt` | `verified` |
| `vrsq` | 1 / the square root of S | `vrsq` | `verified` |
| `vexp2`, `vrexp2` | 2^S, 2^-S | `vexp2` | `verified` |
| `vlog2` | The logarithm of S to the base 2 | `vlog2` | `verified` |
| `vsin`, `vcos`, `vnsin` | The sine, the cosine and the negative sine. S is in quarters of a circle | `vsin` | `verified` |
| `vasin` | The arcsine of S, in quarters of a circle | `vasin` | `verified` |
| `vrot` | A line of a rotation matrix, see [Rotations](#rotations) | `vsin` | `verified` |

`verified` in this section means: PSP-1001, VFPU recorder. The rules below give the same bits as all recorded results of these instructions. The operands for the test are not a part of the calculation of the tables. The 4,048 results in the file `exact` of [1] also agree.

### Tables

Each table has 128 segments, and each segment has a parabola. A row of the table has three integers and a unit: `start`, `slope`, `curve` and the exponent of the unit. The position has 23 bits: the high 7 bits select the segment, and the low 16 bits are the offset in it. `verified`

1. `part` is the offset >> 6. `bend` is (`part` * (1024 - `part`)) >> 8. It is 0 at the ends of the segment and 1024 in the middle.
2. `sum` is ((`start` + ((`curve` * `bend`) >> 9)) << 15) + `slope` * offset.
3. The significand is `sum` >> 17. The result is the significand * 2^unit.

Each `>>` rounds down, also for a negative number. There is no other rounding. Thus the last two bits of most results are 0.

`tools/vfpu_record/find_tables.py` calculates the integers from our recording. For each segment, only one row gives all recorded results. The integers are thus exact and are not an approximation. They are in `crates/psp-core/src/vfpu/functions/tables`.

### Positions

| Table | Position | Exponent of the result |
|---|---|---|
| `vrcp` | The fraction of S | The negative exponent of S |
| `vsqrt`, `vrsq` | The fraction of S >> 1. If the exponent of S is odd, 2^22 is added | One half of the exponent of S, rounded down. It is negative for `vrsq` |
| `vexp2` | S * 2^23, rounded down, without its integer part | The integer part. For a negative S, the bits of \|S\| * 2^23, rounded down, are inverted. Thus `vexp2` of -1 is `0x3EFFFFFC`, and not 1/2 |
| `vlog2` | The fraction of S | See below |
| `vsin` | The distance from the nearest maximum or minimum of the function, as for a cosine. At a distance of 1, the result is 0 | The unit |
| `vasin` | \|S\| * 2^23, rounded down | The unit |

- `vlog2` adds the exponent of S to the result of the table. The console first removes the low bits of `start`, `slope`, `curve` and of the exponent, and makes the unit larger. It removes 7 bits for a negative exponent, and floor(log2(exponent)) bits for a positive one. The magnitude of a negative result is rounded down. Thus a result for S < 1 is a multiple of 2^-15.
- `vsin` and its relatives use |S| * 2^23, rounded down. If the exponent of S is larger than 0, the significand moves to the left by this distance. The console uses only 5 bits of the distance, and the distance 32 stays 32. Thus the result for |S| >= 2^33 is usually not the correct sine. The next two bits after the 23 bits of the position select the quarter.

### Special numbers

A denormal operand counts as zero. A result that is too small is zero with its sign.

| Instruction | 0 | Infinity | Negative number | NaN |
|---|---|---|---|---|
| `vrcp` | Infinity with the sign of S | 0 with the sign of S | | `0x7F800001` with the sign of S |
| `vsqrt` | +0 | Infinity | `0x7F800001` | `0x7F800001` |
| `vrsq` | Infinity with the sign of S | 0 | `0xFF800001` | `0x7F800001` with the sign of S |
| `vexp2` | 1 | Infinity, and 0 for -infinity | | `0x7F800001` |
| `vlog2` | -Infinity | Infinity | `0x7F800001` | `0x7F800001` |
| `vsin` | 0 with the sign of S | As for a NaN | | `0x7F800001` with the sign of S |
| `vcos` | 1 | `0x7F800001` | | `0x7F800001` |
| `vasin` | 0 with the sign of S | As for a NaN | | `0x7F800001` with the sign of S |

`vasin` of 1 or -1 is exact. If |S| > 1, the result is that of a NaN. `vnrcp` and `vnsin` change the sign of the result, also for a NaN. `vrexp2` changes the sign of the operand.

### Vectors and prefixes

The special functions calculate one lane after the other, from the last lane to the first. The last lane uses the first lane of the prefixes S and D, as for the other [instructions with more than one step](#instructions-with-more-than-one-step). T has no effect. `documented` [1] for `vrcp`, `vsin`, `vsqrt`, `vlog2` and `vexp2` in the file `prefix_sat`. It is `inferred` for `vrsq`, `vcos` and `vasin`.

These cases stop the machine:

- `vnrcp`, `vnsin` and `vrexp2` with a prefix S that has an effect. They possibly use its sign bit for their own function.
- A result that has some registers of S, but is not the same vector.

### Rotations

`vrot` writes the cosine of the single value S to one lane, and the sine to one or more lanes. Its field T is not a register:

| Bits | Function |
|---|---|
| 16 to 17 | The lane of the cosine |
| 18 to 19 | The lane of the sine. If it is the lane of the cosine, all other lanes get the sine |
| 20 | Change the sign of the sine |

The other lanes are 0. `verified` for four different fields of `vrot.q` with 4096 operands each. `documented` [1] for all 32 fields of the three sizes in the file `vrot`. A field can select a lane that the vector does not have. That lane is not written.

These cases stop the machine:

- A prefix that has an effect.
- A result that contains the register S. On a console, some steps then use the result of an earlier step. `documented` [1]
- The size "single".

## Random numbers

| Instruction | Function | Label |
|---|---|---|
| `vrnds.s` | Uses the bits of S as the seed. The field of the result has no effect | `documented` [1] |
| `vrndi` | An integer with 32 bits | `documented` [1] |
| `vrndf1` | A number from 1 to 2: `0x3F800000` with the low 23 bits of the integer | `documented` [1] |
| `vrndf2` | A number from 2 to 4: `0x40000000` with the low 23 bits of the integer | `documented` [1] |

The recorded numbers agree with an old version of the generator KISS by G. Marsaglia. The state has five words: X, Y, Z, W and a carry C. `vrnds` gives the seed to all five. All 32-bit calculations lose the bits that do not fit. Each step does this work. `inferred` from the 292 single numbers and the states in [1]:

1. X = 69069 * X + 1.
2. Y = Y xor (Y << 13), then Y xor (Y >> 17), then Y xor (Y << 5).
3. The new W is 2 * W + Z + C. The new Z is the old W.
4. The new C is ((Z >> 2) + (W >> 3) + (C >> 2)) >> 30, with the old values.
5. The result is X + Y + the new W.

The control registers 136 to 143 contain the state. The low 16 bits of 136 to 139 are the low halves of X, Y, Z and W, and those of 140 to 143 are the high halves. Bits 16 to 19 of the eight registers are the 32 bits of C, from the low bits to the high bits. `inferred` from the same results.

A vector gets the first number in its last lane. As for the other [instructions with more than one step](#instructions-with-more-than-one-step), only this lane uses the prefix D, with the bits of the first lane. `documented` [1] A prefix S that has an effect stops the machine for `vrnds`, and has no effect on the others.

## Matrices

| Instruction | Function | Label |
|---|---|---|
| `vmmul` | S * T | `documented` [1] |
| `vmscl` | Each number of S * the single value T | `documented` [1] |
| `vmidt`, `vmzero`, `vmone` | The identity matrix, or 0 or 1 in all registers | `documented` [1] |
| `vtfm` | The matrix S * the vector T | `documented` [1] |
| `vhtfm` | The same, but the last lane of T is 1 | `documented` [1] |

In the instruction word of `vmmul`, bit 5 of the number of S is inverted. Thus the lines of the number are the rows of S. `documented` [3] The number of S for `vtfm` has no inverted bit, so the lines of the number `M000` are the columns in the register file. Each lane of the result is the [dot product](#dot-product) of one line and T. `documented` [1]

`vmmul` stops the machine if the result has a register of an operand. `vmscl` permits this only if S and the result are the same matrix.

### Prefixes of matrices

A matrix instruction calculates one line after the other. Only the last step uses the prefixes. `verified` for the size "quad": PSP-1001, VFPU recorder. The recordings of [1] agree, because their first line does not use the prefix.

| Instruction | Part of the result that uses the prefixes | Effect |
|---|---|---|
| `vmmul.q` | The last number of the last line | As for a `vdot.q` of the last row of S and the last line of T. The first lane of the prefix D operates on the result |
| `vmscl.q` | The last line | As for `vscl.q` |
| `vmmov.q` | The last line | As for `vmov.q`. T has no effect |
| `vmidt.q` | The last line | As for `vidt.q`. T has no effect |

For the smaller sizes, and for `vmzero` and `vmone`, a prefix that has an effect stops the machine. We have no recorded result for them.

### Transforms

The opcode gives the size of the matrix, and bits 7 and 15 give the size of the vector. `vhtfm` is the same instruction as `vtfm`, with a vector that is one lane shorter. If the vector is shorter by more than one lane, the other lanes of T are 0. `documented` [1]

The result of `vhtfm` has one lane more than the size in the instruction. If the result starts in the lower half of the register file, the console uses the size in the instruction to find its first lane. `vhtfm4.t` thus starts in lane 1 and not in lane 2, and `vhtfm3.p` starts in lane 2 and not in lane 1. After lane 3 comes lane 0. All models have this error. `documented` [2]

## Differences between models

On a PSP-1000, `lvl.q` and `lvr.q` also change a register of the FPU. The low 5 bits of the VFPU register number give the number of the FPU register. Later models do not have this error. `documented` [2] The new value is probably the last value on the bus of the coprocessors, but the authors are not sure. See the next section.

## What we do not emulate

- **The error of `lvl.q` and `lvr.q` on a PSP-1000.** The FPU register keeps its value, because we do not know the new one. Correct programs do not depend on this register.
- **Delays.** On a console, a branch finds the new condition bits only after some instructions if `mtvc` wrote them. `mfvc` directly after a comparison reads the old bits. `documented` [1] Our registers always have the new value.
- **Timing.** Each instruction is complete immediately.
- All instructions that this page does not describe. They stop the machine.

## Open questions

Each question needs a test program on a console. The [VFPU recorder](../../tools/vfpu_record/README.md) can answer many of them. We have a recording from a PSP-1001 with the devkit version `0x06060010`. It answered the questions that are not in this list.

- What are the contents of the registers after power-on? Read them in the first instructions of an IPL.
- Which bits of register 132 can a program write, and what is its function? Write `0xFFFFFFFF` and read it.
- Which bits of register 131 exist? Write `0xFFFFFFFF` and read it.
- Which value does `lvl.q` write to the FPU register on a PSP-1000? Use `mtc1` with a known value directly before it.
- What do `lv.q` and `sv.q` do if bit 1 of the offset is 1?

- Do `vmzero`, `vmone` and the matrices of a smaller size also use the prefixes only for the last step? Use a prefix D that prevents the write of one lane.
- Do `vcrsp` and `vqmul` ignore the complete prefix T? Record each of its 20 bits alone, for all four sizes, and compare with the result of no prefix.
- Do `vcmovt` and `vcmovf` of a pair or triple use the prefixes T and D as a quad does?
- How do `vnrcp`, `vnsin` and `vrexp2` use the prefix S? Record a negative sign and an absolute value.
- Which bits of a NaN does `vlgb` use? Record a NaN for each bit of the fraction.

## Sources

1. pspautotests, [`tests/cpu/vfpu`](https://github.com/hrydgard/pspautotests/tree/49ed32cd5890d3817d18d253fa7ea95b7faa8279/tests/cpu/vfpu). We used the results in the files `colors`, `convert`, `convert_scaled`, `exact`, `fcr31`, `matrix`, `minmax`, `minmax_tie`, `minmax_zero`, `nan_gen`, `overlap`, `overlap_vcrsp`, `prefix_branch`, `prefix_consume`, `prefix_ctrl`, `prefix_lanes`, `prefix_load`, `prefix_sat`, `prefix_unpack`, `prefixes`, `signed_zero`, `specials`, `undefined`, `vavg`, `vbranch`, `vbranch_hazard`, `vector`, `vfim`, `vrnd` and `vrot`
2. [vfpu-docs](https://github.com/pspdev/vfpu-docs/tree/f283bbb8d2ed39b6fa3414bd9f62632143b63e06), the text and the test programs. The license is GPLv3, so we use only its facts
3. pspdev binutils, [mips-opc.c](https://github.com/pspdev/binutils-gdb/blob/a8b53fe2b5825fa86337623c743d21a19aeb0daf/opcodes/mips-opc.c), and the output of its assembler
4. PPSSPP, [issue 21070](https://github.com/hrydgard/ppsspp/issues/21070). It contains recordings of a console by danzel, and an analysis of the dot product by fp64. We used the recordings only for a comparison outside this repository
