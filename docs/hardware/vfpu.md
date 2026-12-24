# VFPU

The VFPU is coprocessor 2 of the Allegrex CPU. It calculates with vectors and matrices of single-precision numbers.

We did not measure these facts on our console. The label `documented` [1] means that other persons recorded the result on a console. They do not give the model. The authors of [2] ran their tests on a PSP-3000, and some of them also on a PSP-1000.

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

The contents after a reset are a `guess`. We use `0x7F800001` for all registers. `threadman.prx` of firmware 1.50 gives this value to the registers of a new thread.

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

After a reset, the prefixes have no effect. The condition bits are 1, and the state of the random numbers is 1, 2, 4, 8, 0, 0, 0 and 0. These values are a `guess`. `threadman.prx` gives them to a new thread.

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

A prefix can select a lane that a short vector does not have, for example `z` for a pair. For `vmov` we do not know the result, so the machine stops.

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

- `vmmov`, `vmfvc` or `vmtvc` with a prefix that has an effect.
- `vmtvc` to a prefix register.
- `vmmov` between two matrices that have common registers, but are not the same. The assembler refuses it, and [2] says that the result is not correct.

`vnop`, `vsync` and `vflush` wait. Each instruction of our VFPU is complete immediately, so they have no effect.

## Differences between models

On a PSP-1000, `lvl.q` and `lvr.q` also change a register of the FPU. The low 5 bits of the VFPU register number give the number of the FPU register. Later models do not have this error. `documented` [2] The new value is probably the last value on the bus of the coprocessors, but the authors are not sure. See the next section.

## What we do not emulate

- **The error of `lvl.q` and `lvr.q` on a PSP-1000.** The FPU register keeps its value, because we do not know the new one. Correct programs do not depend on this register.
- **Delays.** On a console, a branch finds the new condition bits only after some instructions if `mtvc` wrote them. `mfvc` directly after a comparison reads the old bits. `documented` [1] Our registers always have the new value.
- **Timing.** Each instruction is complete immediately.
- All instructions that this page does not describe. They stop the machine.

## Open questions

Each question needs a test program on a console.

- What are the contents of the registers after a reset? Read them in the first instructions of an IPL.
- Which bits of register 132 can a program write, and what is its function? Write `0xFFFFFFFF` and read it.
- Which bits of register 131 exist? Write `0xFFFFFFFF` and read it.
- What is the result of `vmov.p` with the lanes `z` and `w` in the prefix?
- Which prefixes does `vmmov` use, and for which column?
- Which value does `lvl.q` write to the FPU register on a PSP-1000? Use `mtc1` with a known value directly before it.
- What do `lv.q` and `sv.q` do if bit 1 of the offset is 1?

## Sources

1. pspautotests, [`tests/cpu/vfpu`](https://github.com/hrydgard/pspautotests/tree/49ed32cd5890d3817d18d253fa7ea95b7faa8279/tests/cpu/vfpu). We used the results in the files `overlap`, `prefix_branch`, `prefix_consume`, `prefix_ctrl`, `prefix_load`, `prefixes`, `undefined`, `vbranch`, `vbranch_hazard` and `vrnd`
2. [vfpu-docs](https://github.com/pspdev/vfpu-docs/tree/f283bbb8d2ed39b6fa3414bd9f62632143b63e06), the text and the test programs. The license is GPLv3, so we use only its facts
3. pspdev binutils, [mips-opc.c](https://github.com/pspdev/binutils-gdb/blob/allegrex-v2.44/opcodes/mips-opc.c), and the output of its assembler
