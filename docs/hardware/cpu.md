# CPU

The main CPU is an Allegrex. It is a 32-bit little-endian CPU of the MIPS family, with more instructions for bits and bytes. The Media Engine has a second CPU of the same type. `documented` [1]

We did not measure these facts on our console. The project pspautotests [2] has results that other persons recorded on a console. It does not give the model of that console.

## Registers

| Register | Contents after power-on | Label |
|---|---|---|
| `$1` to `$31` | We use 0. A console probably has random values | `guess` |
| HI and LO | We use 0 | `guess` |
| Program counter | `0xBFC00000`, also after a [reset](#reset) | `documented` [3] |

`$0` always gives 0. `documented` [3]

## Reset

A program can reset its own CPU with bit 1 of the [reset register](sysreg.md#cpu-reset). The MIPS manual has two types of reset: a cold reset, after which almost all registers are not known, and a soft reset, which keeps them. `documented` [3], pages 124 to 126

We use the rules of the soft reset for this bit. The new cIPL of ARK-4 supports this: after the reset, it uses the stack of the boot ROM and does not set `$sp`. `inferred` from [its code](cfw-start.md#new-cipl-of-ark-4) Sleep and power-on are different: they give the values of the table in [Registers](#registers).

| Part | After the reset | Label |
|---|---|---|
| `$sp` | Keeps its value | `inferred` from the cIPL of ARK-4 |
| Scratchpad | Keeps its contents | `inferred` from the cIPL of ARK-4, which has its stack there |
| Other registers of `$1` to `$31`, HI and LO | Keep their values | `guess` from the rule in [3] |
| FPU and VFPU | Keep all registers | `guess` from the rule in [3]. The manual does not have the VFPU |
| Status | ERL, BEV and SR become 1, and TS becomes 0. The other bits stay | `guess` from the rule in [3] |
| ErrorEPC | The address of the instruction that did not run. In a delay slot, the address of the branch | `guess` from the rule in [3] |
| Other COP0 registers, also Count and Compare | Keep their values | `guess` from the rule in [3] |
| `halt` and `ll` | The reset ends them | `guess` |
| Caches | We have no cache, so no data is lost. On a console, data that is only in the cache is lost. See [CPU reset](sysreg.md#cpu-reset) | |

The Media Engine has a different reset bit. See [media-engine.md](media-engine.md#emulation).

## Address segments

The CPU has no page table. The high bits of the address select a segment, and the low 29 bits are the physical address.

| Virtual address | Segment | Label |
|---|---|---|
| `0x00000000` to `0x1FFFFFFF` | KU0, with cache | `documented` [1] |
| `0x40000000` to `0x5FFFFFFF` | KU1, without cache | `documented` [1] |
| `0x80000000` to `0x9FFFFFFF` | K0, with cache | `documented` [1] |
| `0xA0000000` to `0xBFFFFFFF` | K1, without cache | `documented` [1] |

A console ran the same code through the segments KU0 and KU1. `documented` [2]

User mode cannot use K0 and K1. The result is an address error. `documented` [3]

The machine stops at all other addresses. PSPTEK also gives the segments K2 and K3 at `0xC0000000` and `0xE0000000`, but not their translation.

## Instructions

The numbers of the instructions come from the PSP assembler. `documented` [4] An unknown instruction stops the machine.

The usual MIPS instructions operate as the MIPS manual tells. `documented` [3] The subsequent sections give only the Allegrex instructions and the special cases.

### Bit and byte operations

| Instruction | Operation | Label |
|---|---|---|
| `clz`, `clo` | Count the first 0 bits or 1 bits | `documented` [2] |
| `min`, `max` | Select one of two signed values | `documented` [2] |
| `movz`, `movn` | Move if the second register is 0, or not 0 | `documented` [3] |
| `madd`, `maddu`, `msub`, `msubu` | Multiply, and then change the 64-bit value in HI and LO | `documented` [2] |
| `rotr`, `rotrv` | Rotate to the right | `documented` [2] |
| `seb`, `seh` | Extend the sign of a byte or 16 bits | `documented` [2] |
| `wsbh`, `wsbw` | Change the byte sequence in each 16 bits, or in the word | `documented` [2] |
| `bitrev` | Change the sequence of all bits | `documented` [2] |
| `ext`, `ins` | Copy a bit field from or to the low bits | `documented` [2] |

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

### FPU instructions

[fpu.md](fpu.md) describes these instructions. If bit 29 of Status is 0, each of them gives exception 11. `documented` [3] `lwc1` and `swc1` need an address that is a multiple of 4, and give the same address errors as `lw` and `sw`. `documented` [3] The branches `bc1f`, `bc1t`, `bc1fl` and `bc1tl` have a delay slot and follow the rules in [A branch in a delay slot](#a-branch-in-a-delay-slot). The console results there do not include them, so this is a `guess` for a branch in a slot.

### VFPU instructions

[vfpu.md](vfpu.md) describes these instructions. If bit 30 of Status is 0, each of them gives exception 11.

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

## COP0 registers

`mfc0` and `mtc0` use these registers. The machine stops if a program uses a different one.

| Number | Name | Function | Label |
|---|---|---|---|
| 8 | BadVAddr | The address of the last address error | `documented` [3] |
| 9 | Count | A counter. See [Timer](#timer) | `documented` [3] |
| 11 | Compare | The value for the timer interrupt | `documented` [3] |
| 12 | Status | See the subsequent table | `documented` [3] |
| 13 | Cause | The exception code, the active interrupts and the delay slot bit | `documented` [3] |
| 14 | EPC | The return address of an exception | `documented` [3] |
| 15 | PRId | The version of the CPU. Read-only. We do not know its value, so the emulator gives 0, which is a `guess` | `documented` [3] |
| 16 | Config | Bits 6 to 8 give the size of the data cache, and bits 9 to 11 that of the instruction cache. The size is 4 KiB, and it doubles for each step | `inferred` from `cache.S` in [5] |
| 21 | SCCode | The code of the last `syscall`, times 4 | `inferred` from `syscallExcepHandler` in [5] |
| 22 | CPUId | 0 on the main CPU and 1 on the Media Engine | `documented` [5] |
| 24 | | Bit 0 tells if there is a second-level cache that is on. We use 0 for the PSP-1000. A write of 0 switches the cache off. All other writes stop the machine | `inferred` from `start.S` of sysmem in [5], and from the restart code of 6.61 at `0x880015E8` in the RAM |
| 25 | EBase | The address of the exception handler | `inferred` from `excep.S` in [5] |
| 28, 29 | TagLo, TagHi | The tags of the two ways of a cache line | `inferred` from `start.S` of sysmem in [5]. The [boot ROM of a PSP-1001](boot-rom-psp-1001.md) supports the two ways of the data cache, because it writes back each line position two times |
| 30 | ErrorEPC | The return address of an error | `documented` [3] |

`sysmem.prx` 1.50 reads PRId when it saves the registers of the CPU before a sleep. It does not write it back or compare it after the wake-up, so our value has no effect there. `inferred` from `sysmem.prx` at `0x8674` and `0x8868`

Each cache has 16 KiB. `documented` [1] Thus our Config value is `0x480`. The value of the other bits is a `guess`.

Bits of the Status register:

| Bits | Function | Label |
|---|---|---|
| 0 | IE: permit interrupts | `documented` [3] |
| 1 | EXL: an exception is active | `documented` [3] |
| 2 | ERL: an error is active. It is 1 after power-on and after a reset | `documented` [3] |
| 3 and 4 | The mode. 0 is kernel mode. EXL and ERL also select kernel mode | `documented` [3] |
| 8 to 15 | Permit each interrupt | `documented` [3] |
| 20 | SR: 1 after a soft reset, and 0 after a cold reset | `documented` [3] |
| 21 | TS: an error of the TLB. The PSP has no TLB, so we only keep the bit | `documented` [3] |
| 22 | BEV: use the exception handlers in the boot ROM. It is 1 after power-on and after a reset | `documented` [3] |
| 28 to 30 | Turn on COP0 for user mode, the FPU and the VFPU | `documented` [3] |

`cfc0` and `ctc0` use 32 more registers. The kernel keeps its own values there, for example the return address and the stack of an exception. `documented` [5] We found no function of the hardware in them.

## Exceptions

1. The CPU writes the exception code to Cause, and the return address to EPC. In a delay slot, EPC has the address of the branch, and bit 31 of Cause is 1.
2. It sets EXL and continues at the address in EBase.
3. `eret` goes to EPC and clears EXL. If ERL is 1, it goes to ErrorEPC and clears only ERL. The instruction after `eret` does not run.

Step 1 is `documented` [3]. If EXL is already 1, EPC and bit 31 of Cause do not change. Step 3 is `documented` in the operation of `ERET` in [8].

Step 2 is `inferred` from `excep.S` in [5]: the kernel writes the address of one handler to EBase, and this handler reads the exception code. This is different from the MIPS manual, which gives a fixed address.

| Code | Exception |
|---|---|
| 0 | Interrupt |
| 4 | Address error of a load or an instruction |
| 5 | Address error of a store |
| 8 | `syscall` |
| 9 | `break` |
| 11 | Coprocessor that is off. Bits 28 and 29 of Cause give its number |
| 12 | Overflow |
| 15 | An exception of the FPU. See [fpu.md](fpu.md#exceptions) |

All codes are `documented` [3]. An access to an address without memory or a device stops the machine. On a console, the result is probably a bus error. This is a `guess`.

The machine also stops if BEV is 1, because the sources do not agree on the address of the handler. The MIPS manual gives `0xBFC00380` [3], and JPCSP gives `0xBFC00200` [6].

## Interrupts

| Bit in Cause | Source | Label |
|---|---|---|
| 8 and 9 | A program sets these bits in Cause | `documented` [3] |
| 10 | The interrupt controller | `inferred` from `interruptman.c` in [5] |
| 15 | The timer | `documented` [3] |

An interrupt starts if all these conditions are true:

- Its bit is 1 in Cause and in Status.
- IE is 1, and EXL and ERL are 0.

`mfic` and `mtic` are not in the MIPS manual. They read and write IE in Status. `documented` [7] The kernel uses only the values 0 and 1. `interruptman.prx` of firmware 1.50 agrees with this rule. `inferred` from this code:

- The interrupt handler writes 0 to IE and EXL with `mtc0`. Then it uses `mtic` with 1 to permit a nested interrupt.
- At its end, the handler uses `mtic` with 0. It writes the old value of Status and runs `eret`, with no second `mtic`. The next interrupt must still start.
- One system call uses `mtic` with 0 and then `eret`, to turn interrupts off for its caller. Thus `eret` does not turn them on.

`halt` stops the CPU until an interrupt. We continue when a bit is 1 in Cause and in Status, also if IE is 0. This is a `guess`.

## Timer

Count increases by 1 in each CPU cycle. `inferred` from the name `sceKernelGetCpuClockCounter` in [5] The MIPS manual gives half of that speed. [3]

When Count is equal to Compare, the timer interrupt becomes active. A write to Compare clears it. `documented` [3]

## Cache

We have no cache, so a program always sees the newest data. `cache` operates as follows:

- The operations that read a tag give 0, so each line is not valid.
- The other operations that the kernel uses have no effect.
- Operation `0x0A` probably loads a line into the instruction cache. The idle thread of `threadman.prx` 1.50 uses it on the address in EBase, immediately before `halt`. Thus the exception handler is in the cache when an interrupt occurs. `inferred`
- Operation `0x1E` probably loads a line into the data cache. The Media Engine program of 6.61 uses it on an address, and loads a word from this address in the next instruction. Then it uses `0x0A` and `halt`. `inferred` from `meimg.img` of 6.61 at `0x883003F8`
- An operation that we did not see in the start of a firmware stops the machine.

This is different from a console in three cases:

- If a program does not write its data back, a device on a console sees the old data.
- If a program discards changed data, the memory on a console keeps the old data.
- If a program changes code and does not invalidate the instruction cache, a console can run the old instructions. We always run the new ones. `guess`, see [Open questions](#open-questions)

The [decoded code](../design.md#decoded-code) of the emulator is not a cache of the PSP, and it does not change these cases.

## Timing

Each instruction uses one cycle. This is a `guess`, and it is not correct for a load that misses the cache, or for a division. A test on a console can measure this with the Count register.

## What we do not emulate

- The caches. Each access goes directly to the memory.
- The trap instructions, for example `teq`. The assembler does not permit them for this CPU. `documented` [4]

## Open questions

- **What is the limit for `divu` by 0?** Divide `0xFFFF`, `0x10000` and `0xFFFFF` by 0.
- **What do `ext` and `ins` do with a field after bit 31?** Run them with data words, because the assembler refuses them.
- **What do the segments at `0x20000000`, `0x60000000`, `0xC0000000` and `0xE0000000` contain?** Load one word from each segment, and record the exception.
- **Does `mtic` write IE?** Run `mtic` with 0 and with 1, and read Status after each.
- **Which registers does the reset keep?** Write a different value to each register of the CPU, the FPU, the VFPU and COP0. Do the reset, and store all of them first. Do not use the stack.
- **What are the values of Config and Status after power-on?** Read them in the first instructions of an IPL.
- **Is Count as fast as the CPU clock?** Compare it with the system timer.
- **Does `halt` end if IE is 0?** Set IE to 0, start a timer interrupt, and then run `halt`.
- **What is the value of COP0 register 15?** Read it with `mfc0` in kernel mode, on each model and on the two CPUs. No source on this page gives the value for the CPU of the PSP.
- **Does a console run old instructions?** Run a function, and change one instruction of it through an uncached address. Then run it again, first without `cache` and then with it. Do the same with a cached store, with and without a write back.
- **Does `sc` fail after an interrupt?** Run `ll` and `sc` in a loop with a timer interrupt.

## Sources

1. [PSPTEK](https://uofw.github.io/upspd/docs/hardware/PSPTEK.htm), main CPU and memory map
2. [pspautotests](https://github.com/hrydgard/pspautotests/tree/49ed32cd5890d3817d18d253fa7ea95b7faa8279/tests/cpu), the `.expected` files in `cpu_alu`, `delayslot`, `exec`, `jump` and `lsu`
3. [MIPS R4000 Microprocessor User's Manual](https://groups.csail.mit.edu/cag/raw/documents/R4400_Uman_book_Ed2.pdf), second edition
4. pspdev binutils, [mips-opc.c](https://github.com/pspdev/binutils-gdb/blob/a8b53fe2b5825fa86337623c743d21a19aeb0daf/opcodes/mips-opc.c)
5. uOFW, [src/kd](https://github.com/uofw/uofw/tree/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd) and [include/common](https://github.com/uofw/uofw/tree/f7b0623168842f02cddbdbf9437ac0c2380c51c8/include/common)
6. JPCSP, [RuntimeContextLLE.java](https://github.com/jpcsp/jpcsp/blob/00ac4d6daedd89c0492093ae83fb0d3d819af414/src/jpcsp/Allegrex/compiler/RuntimeContextLLE.java)
7. JPCSP, `MFIC` and `MTIC` in [Instructions.java](https://github.com/jpcsp/jpcsp/blob/00ac4d6daedd89c0492093ae83fb0d3d819af414/src/jpcsp/Allegrex/Instructions.java)
8. MIPS Technologies, [MIPS32 Architecture For Programmers, Volume II](https://www.cs.cornell.edu/courses/cs3410/2008fa/MIPS_Vol2.pdf), revision 0.95, page 113
