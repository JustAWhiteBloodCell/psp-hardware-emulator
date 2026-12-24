# CPU

The main CPU is an Allegrex. It is a 32-bit little-endian CPU of the MIPS family, with more instructions for bits and bytes. The Media Engine has a second CPU of the same type. `documented` [1]

We did not measure these facts on our console. The project pspautotests [2] has results that other persons recorded on a console. It does not give the model of that console.

## Registers

| Register | Contents at reset | Label |
|---|---|---|
| `$1` to `$31` | We use 0. A console probably has random values | `guess` |
| HI and LO | We use 0 | `guess` |
| Program counter | `0xBFC00000` | `documented` [3] |

`$0` always gives 0. `documented` [3]

## Address segments

The CPU has no page table. The high bits of the address select a segment, and the low 29 bits are the physical address.

| Virtual address | Segment | Label |
|---|---|---|
| `0x00000000` to `0x1FFFFFFF` | KU0, with cache | `documented` [1] |
| `0x40000000` to `0x5FFFFFFF` | KU1, without cache | `documented` [1] |
| `0x80000000` to `0x9FFFFFFF` | K0, with cache | `documented` [1] |
| `0xA0000000` to `0xBFFFFFFF` | K1, without cache | `documented` [1] |

A console ran the same code through the segments KU0 and KU1. `documented` [2]

The machine stops at all other addresses. PSPTEK also gives the segments K2 and K3 at `0xC0000000` and `0xE0000000`, but not their translation.

## Instructions

The numbers of the instructions come from the PSP assembler. `documented` [4] An unknown instruction stops the machine.

The usual MIPS instructions operate as the MIPS manual tells. `documented` [3] The subsequent sections give only the Allegrex instructions and the special cases.

### Bit and byte operations

| Instruction | Operation | Label |
|---|---|---|
| `clz`, `clo` | Count the first 0 bits or 1 bits | `documented` [4] |
| `min`, `max` | Select one of two signed values | `documented` [4] |
| `movz`, `movn` | Move if the second register is 0, or not 0 | `documented` [3] |
| `madd`, `maddu`, `msub`, `msubu` | Multiply, and then change the 64-bit value in HI and LO | `documented` [4] |
| `rotr`, `rotrv` | Rotate to the right | `documented` [2] |
| `seb`, `seh` | Extend the sign of a byte or 16 bits | `documented` [2] |
| `wsbh`, `wsbw` | Change the byte sequence in each 16 bits, or in the word | `documented` [2] |
| `bitrev` | Change the sequence of all bits | `documented` [2] |
| `ext`, `ins` | Copy a bit field from or to the low bits | `documented` [4] |

The CPU ignores some fields of these instructions. All these facts are `documented` [2].

- `srl` rotates if bit 21 is 1. `srlv` rotates if bit 6 is 1. The other free bits have no effect.
- For opcode `0x1F` with function `0x20`, the shift field selects the operation:

| Shift field | Operation |
|---|---|
| 0 to `0x0F` | `wsbh` if it is even, and `wsbw` if it is odd |
| `0x10` to `0x13` | `seb` |
| `0x14` to `0x17` | `bitrev` |
| `0x18` to `0x1B` | `seh` |
| `0x1C` to `0x1F` | `bitrev` |

- Opcode `0x1F` with function `0x18` has no effect.

The assembler does not make an `ext` or `ins` with a bit field after bit 31. We do not know what a console does, so the machine stops.

### Division

| Case | LO | HI | Label |
|---|---|---|---|
| `div` by 0, and the value is negative | 1 | The value | `documented` [2] |
| `div` by 0, and the value is not negative | `0xFFFFFFFF` | The value | `documented` [2] |
| `divu` by 0, and the value is 0, 1, 2 or `0x64` | `0xFFFF` | The value | `documented` [2] |
| `divu` by 0, and the value is `0x12345678` or more | `0xFFFFFFFF` | The value | `documented` [2] |
| `div` of `0x80000000` by -1 | `0x80000000` | 0 | `documented` [2] |

The limit between the two results of `divu` is not in the recordings. We use `0xFFFF` for values that are not more than `0xFFFF`. This is a `guess`.

### Jumps

`jr` and `jalr` ignore the two low bits of the address. There is no exception. `documented` [2]

A branch with link writes the link register also when it is not taken. `documented` [2]

### A branch in a delay slot

The MIPS manual does not permit this, but the CPU has a fixed behavior. All rules are `documented` [2]. In this section, the outer branch is the first one, and the inner branch is in its delay slot.

| Outer | Inner | Result |
|---|---|---|
| Jump | Jump or taken branch | The CPU goes to the inner target. A link points to the outer target |
| Taken branch | Jump | The CPU goes to the outer target. The link is normal |
| Taken branch | Taken branch | The CPU goes to the inner target. The link is normal |
| Jump or taken branch | Branch that is not taken | The CPU goes to the outer target |
| Branch that is not taken | All | The inner branch operates normally |
| Likely branch that is not taken | Jump | The jump and its delay slot run, but there is no link |
| Likely branch that is not taken | Branch | No effect |

## Timing

Each instruction uses one cycle. This is a `guess`, and it is not correct for a load that misses the cache, or for a division. A test on a console can measure this with the Count register.

## What we do not emulate

- The FPU and the VFPU. These instructions stop the machine.
- The caches. Each access goes directly to the memory.
- The trap instructions, for example `teq`. The assembler does not permit them for this CPU. `documented` [4]

## Open questions

- **What is the limit for `divu` by 0?** Divide `0xFFFF`, `0x10000` and `0xFFFFF` by 0.
- **What do `ext` and `ins` do with a field after bit 31?** Run them with data words, because the assembler refuses them.
- **What do the segments at `0x20000000`, `0x60000000`, `0xC0000000` and `0xE0000000` contain?** Load one word from each segment, and record the exception.
- **Does `sc` fail after an interrupt?** Run `ll` and `sc` in a loop with a timer interrupt.

## Sources

1. [PSPTEK](https://uofw.github.io/upspd/docs/hardware/PSPTEK.htm), main CPU and memory map
2. [pspautotests](https://github.com/hrydgard/pspautotests/tree/49ed32cd5890d3817d18d253fa7ea95b7faa8279/tests/cpu), the `.expected` files in `cpu_alu`, `delayslot`, `exec`, `jump` and `lsu`
3. [MIPS R4000 Microprocessor User's Manual](https://groups.csail.mit.edu/cag/raw/documents/R4400_Uman_book_Ed2.pdf), second edition
4. pspdev binutils, [mips-opc.c](https://github.com/pspdev/binutils-gdb/blob/allegrex-v2.44/opcodes/mips-opc.c)
