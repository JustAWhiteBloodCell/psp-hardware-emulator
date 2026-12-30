# Machine code for the main CPU

The emulator translates the frequent code of the main CPU into machine code of the host. This is the JIT. **It does not change a result.** The [interpreter](design.md#decoded-code) stays the reference, and it still does all rare work. The option `--interpreter` switches the JIT off.

`crates/jit` makes and runs the machine code with the library [Cranelift](https://cranelift.dev/). `psp-core` has no `unsafe` code and does not know Cranelift. It has only the interface in `cpu/translated.rs`.

## When it works

The JIT works only on a host with an x86-64 processor. We compared the results with the interpreter only there. On a different processor, the sign of a NaN and the rounding are possibly different.

If the JIT cannot start, the emulator prints a warning with the reason and uses the interpreter. This occurs on a different processor, and if the host refuses executable memory or the reservation of its addresses. If the host refuses pages, the text of a panic of Cranelift also comes to the terminal before the warning.

Each new machine gets its own JIT, also after "Load" on the menu bar. A sleep, a power-off and a [reset by syscon](design.md#reset-by-syscon) also make a new machine. This machine gets the JIT of the old one.

## Where it works

The JIT does only the instructions of the main CPU in the [quiet steps](design.md#quiet-steps). These parts always use the interpreter:

- The ticks in which the [two CPUs](design.md#two-cpus-in-step) work.
- All instructions of the Media Engine.
- The instructions that need `Cpu::step`, for example those of the system and an access to a device.
- `Machine::step`. Thus the tests can compare the two ways.

`Cpu::run_translated` has the same limit as the fast part of the interpreter. It is the number of instructions before the next event, the timer signal or the end of the run. The JIT counts instructions and never reads a clock of the host. Thus the host has no effect on what the guest sees.

## Blocks

- **What a block is.** It starts at an address and ends after the delay slot of a branch or a jump. It also ends at an instruction that the JIT does not translate. It has a maximum of 65 instructions: 63, a branch and its delay slot. All of them are in one page of 4 KiB.
- **The limit.** A block runs only if all its instructions are in the limit. If not, the interpreter does the rest of the run.
- **An access that the fast part refuses.** The block leaves before this instruction and changes nothing for it. `Cpu::step` then does the instruction. In the delay slot of a branch, the block goes back to the state before the branch. The interpreter then does the branch and the slot again.
- **User mode and kernel mode.** Each mode has its own blocks. User mode has no blocks at the addresses of the kernel, so the interpreter gives the exception.

### Links

A block continues directly in the next block, without the emulator between them:

- **A fixed target.** The block reads the address of the next code from a link. A new link goes back to the emulator, which finds the next block and connects the link.
- **A target in a register.** The block looks into a table with 4,096 places. Each mode has its own table.

The blocks are tail calls. Cranelift needs the option `preserve_frame_pointers` for them.

## Translation

The emulator counts the starts of each block. After 1,000 starts, it asks for a translation. The emulator translates 32 blocks together, because each translation uses new pages of the host. A block with 2,000 starts does not wait for the others.

Cranelift does not optimize the code. In our [trial](speed.md#jit-trial), its optimization did not make the program faster.

### Changed code

`decoded_code.rs` keeps which instructions have machine code. If a write changes one of them, all machine code of its page is old. A store of a block then ends this block immediately after the instruction. The emulator removes the entries, the places in the table and the links before the next start of machine code.

Machine code also becomes old in these cases:

- A device, a DMA channel or the graphics engine writes to an instruction that has machine code. All machine code of this page is then old.
- A load of a state changes the memory. The machine code is not in a saved state.
- A sleep, a power-off or a reset by syscon makes the memory new. Only main RAM can have blocks, so the boot ROM never has old ones.

### Memory of the machine code

Cranelift cannot release the code of one block. Thus the code of a removed block stays in the memory. If all code is larger than 64 MiB, the emulator removes all of it and gives the memory back. The frequent blocks then get new code after 1,000 starts.

- **Why 64 MiB.** Only the size of the machine code decides when a removal occurs. In our longest runs of a mission, this limit was approximately 8 times larger than all machine code. Thus a removal is rare, and the used memory stays small against the arena of 256 MiB.
- **When.** This occurs only between two runs of machine code. No block runs at that time.
- **The host refuses new memory, or refuses to make new code executable.** The emulator prints one warning, and the text of a panic of Cranelift can come before it. The old code stays in use, and new blocks use the interpreter. The old code can still run, because Cranelift never changes a page again after its code is complete. A page is writable or executable, but never the two at the same time. We read this in `memory/arena.rs` of `cranelift-jit` 0.139.1.
- **The reserved addresses.** Cranelift gets 256 MiB of addresses. The host gives memory only for the used part. The limit is much smaller, because the last translation can go over it.

We measured these sizes on 2026-12-30 with the software driver. The run started at frame 610 of the mission and ended after 339 frames:

| Frames after the start | Machine code | Blocks |
|---|---|---|
| 100 | 4.8 MB | 3,674 |
| 200 | 6.0 MB | 4,568 |
| 300 | 6.5 MB | 5,099 |
| 338 | 8.2 MB | 6,715 |

**Two longer runs.** On 2026-12-30, two runs of approximately 8 minutes used build `fdbdbab` and the software driver. A script read the size of the executable memory of the JIT each 10 seconds:

| Run | Frames | Machine code at the end | Memory of the emulator at the end |
|---|---|---|---|
| Menu of the official 5.50, with pictures and a silent MP3 | 16,050 | 7.4 MiB | 524 MiB |
| Mission, with buttons in the middle part | 700 | 8.8 MiB | 633 MiB |

- **The size did not become constant.** In the last 4 minutes of the menu, it grew by approximately 0.24 MiB each minute.
- **The emulator did not become slower.** The menu run had equal rounds of 2,000 frames. The first round needed 67 s, and the next six needed 60 to 65 s. Each time is from one run.
- **The mission gave the same result with the interpreter.** The saved state at the end, the 23 pictures and the text output were equal. We did not compare the menu run.

**What is not measured.** The 700 frames are only 12 seconds of the PSP. We do not know the size after some minutes of a mission. No run filled the limit of 64 MiB. If the size is larger than the limit, a test with a small limit shows that the emulator removes the code and continues with the same result.

**The time of a removal.** We removed all code at frame 200 of the mission, in three runs with an earlier version. The removal needed 1.8 to 2.8 ms. The translation then needed approximately 45 ms in each of the next seven frames. The longest frame after the removal had 173 to 199 ms, and the longest one before it had 133 to 163 ms. Thus a removal can be visible as a short slow part.

## Registers

A block reads a register of the guest when it needs it the first time, and keeps it in a register of the host. It writes the changed registers back before it leaves and before a call. The registers of the VFPU stay in the memory between two instructions.

### Pointers to the main RAM

Machine code gets the address of the main RAM and of the marks of its pages from the shared data at each access. A call for a slow access uses the same memory through `Memory`. The rules of Rust give no promise for an older pointer after this. Thus the call puts new pointers into the shared data. This is the only function that uses the memory during a block.

### Alignment

The registers of the VFPU and the main RAM are not always at an address that is a multiple of 16. A processor without AVX has instructions that need such an address, so the machine code tells Cranelift that these accesses are not aligned. A debug build examines this for each block.

## FPU

Machine code does the usual calculations, conversions, comparisons and moves. The processor of the host always rounds to the nearest number. The rare cases do not use this path:

- **A different rounding mode, or the exception "inexact" is on.** The block does not start, and the interpreter does its instructions.
- **A NaN, an infinity, or a result that is too small for a usual number.** The block calls the present function of `psp-core` for this instruction. This function also finds the other exceptions, because they occur only in these cases.

A denormal operand with a usual result stays in machine code. This is exact, because the control register changes only small results.

A result that is not exact changes the flags of the control register. The block finds this from the numbers, and not from the flags of the host. The thread must have the usual rounding and denormal numbers of the host, and a debug build examines this at each start. See [FPU](hardware/fpu.md).

## VFPU

Machine code does the frequent instructions for all lanes at the same time: `vadd`, `vsub`, `vmul`, `vscl`, `vmin`, `vmax`, `vmov`, `vabs`, `vneg`, moves, constants and prefixes. The others are calls of the present functions. A branch of the VFPU ends the block, and the interpreter does it.

Most programs set a prefix directly before its use. Thus the translation knows the prefixes in most cases. A block examines once that the prefixes at its start have their usual values. See [VFPU](hardware/vfpu.md).

## Tests

`crates/jit/tests/interpreter/` runs each program with machine code and with `Machine::step`, and compares the registers and the memory. Some tests also compare the saved states.

- **The programs of `psp-core`.** The JIT uses the same test programs as the decoded code.
- **Numbers.** Special numbers go through each calculation of the FPU and the VFPU: NaN, infinity, denormal numbers and all rounding modes. The other numbers come from a fixed sequence, so each run is the same.
- **A processor without AVX.** The same numbers for the VFPU go through machine code that does not use AVX, with the registers of the VFPU at two different distances from a multiple of 16.
- **Random programs.** 600 programs use all units together, two times each. They have branches with slots, unusual addresses, exceptions, interrupts of the timer, user mode, and stores into their own code. They do not have a second CPU or DMA: `writes.rs` and `second_cpu.rs` have a write of each over a block that ran before.
- **Prefixes.** Each instruction that the machine code expects to use up the prefixes of the VFPU does this in `psp-core`.
- **Many pages.** A loop through 1,500 pages of code gets only one translation of each block. In an earlier version, a page could lose its place, and the emulator then translated the same code again and again.
- **Links and changed code.** The programs change a linked block, also from a different block.
- **A new machine.** A state with a different program comes to a machine that has blocks. The console also sleeps, wakes up and starts after a power-off. In one test, the store that resets the main chip is in a block.
- **Full memory.** The limit comes at each block, after many changes, and inside a chain of links.

We put 36 deliberate errors into the code, one at a time. The tests found all of them. One of these tests is in `crates/psp`, for the machine that "Load" makes.
