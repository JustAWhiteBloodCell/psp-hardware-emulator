# Speed

This page tells where the time of the emulator goes, and compares the ways to make machine code for the main CPU (a JIT). It is a base for a decision of the owner. Nothing here is a change of the emulator.

**Result.** In a heavy scene, the wait for the GPU has the largest cost. A JIT alone does not help there. After the graphics are faster, the main CPU becomes the limit, and full speed then needs a JIT.

## Conditions

All times and counts on this page are `inferred` from the emulator, and no number is from a console.

- The two scenes are from a game on 6.61: its title, and the start of its first mission.
- **Measured with a software driver** (llvmpipe with 8 threads), so not with a real GPU. The waits and the times of the driver can be very different there.
- The program is a release build of commit `6d18eaf`, without a window and without pictures. A window reads each picture, so it needs more time.
- At this commit, the main CPU always has 222 MHz. The later [clock of the CPU](design.md#ticks) gives it 333 MHz in this game. It then does more instructions in each second, so we expect a lower speed. We did not measure this.
- No other large program ran during the measurement of the times. The first 20 frames after the load of the state are not in the numbers.
- There were two runs for each scene. The tables have the first one. All large parts of the second one differ by less than 4 %.
- The instrument was a patch outside git. A thread read the active part of the emulator each millisecond.

## Where the time goes

| Measured with a software driver | Title, 300 frames | Mission, 60 frames |
|---|---|---|
| Time on the console | 4.99 s | 0.99 s |
| Time of the run | 11.5 s | 43.4 s |
| Speed | 44 % | 2.3 % |
| CPU time of all threads | 20.1 s | 80.4 s |
| CPU time of the emulator thread | 7.2 s | 14.6 s |
| Draws in each frame | 11 | 6,060 |

These are the parts of the emulator thread. The numbers are times of the run, so they contain the waits.

| Measured with a software driver | Title | Mission |
|---|---|---|
| Main CPU, [fast path](design.md#decoded-code) | 0.70 s | 2.19 s |
| Main CPU, single steps | 0.64 s | 3.08 s |
| Media Engine CPU | 2.79 s | 1.21 s |
| VME | 0.86 s | 0.30 s |
| Devices, events, loop and idle ticks | 1.46 s | 0.39 s |
| Lists, vertices, textures and preparation of the draws | 0.03 s | 1.27 s |
| Recording of the GPU commands | 0.27 s | 5.77 s |
| Change of the target: write the old buffer back, read the new one | 4.59 s | 3.26 s |
| Wait for the [positions](design.md#positions-from-the-gpu) of triangles | 0.12 s | 25.95 s |

In the mission, one thread of the driver alone needs 24.0 s of CPU time (measured with a software driver). Of this, 16.8 s are time of the system. We do not know the cause.

## Single steps of the main CPU

The fast path does only instructions of the CPU that use registers and memory. `Machine::step` or `Cpu::step` does all others. These are the 216 million steps of the main CPU in the mission:

| Reason, measured with a software driver | Steps | Part of all steps | Part of the single steps |
|---|---|---|---|
| None: the fast path does it | 142.7 million | 65.9 % | |
| Load or store of the FPU | 19.7 million | 9.1 % | 26.6 % |
| Calculation or branch of the FPU | 15.9 million | 7.3 % | 21.5 % |
| Load or store of the VFPU | 7.7 million | 3.5 % | 10.4 % |
| Calculation or branch of the VFPU | 4.4 million | 2.0 % | 6.0 % |
| The Media Engine works, so the two CPUs go tick by tick | 21.6 million | 10.0 % | 29.3 % |
| Skipped slot of a likely branch | 1.5 million | 0.7 % | 2.1 % |
| All others: devices, interrupts, COP0, cache, `ext`, `ins` and unaligned access | 3.0 million | 1.4 % | 4.1 % |

- The FPU and the VFPU are 22 % of all steps, and 65 % of the single steps.
- They also divide the fast path. It does a mean of only 2.8 instructions before it must stop.
- A step on the fast path needs a mean of 15 ns, and a single step 42 ns (calculated from the two tables). The start of the fast path is thus possibly a large part of its time (`guess`).
- At the title, the main CPU is halted in 95 % of the steps in which the Media Engine works (measured with a software driver). There, the FPU and the VFPU are only 2 % of the steps of the main CPU.

## Waits for the positions

The renderer collects a maximum of 256 [waiting draws](design.md#waiting-draws). If 8 shapes or more need the [old colors](design.md#old-colors), it waits for their positions. In the mission, each group of waiting draws needed one wait.

| Mission, measured with a software driver | Number |
|---|---|
| Waits in each frame | 25 |
| Time of each wait | 18 ms |
| Draws in each group, so between two waits | 246 |
| Draws of them that need the old colors | 210 |
| Triangles that one wait reads, after the clipping | 1,981 |
| Groups that ended because 256 draws waited | 1,372 of 1,479 |
| Groups that ended because a draw had a different target | 107 of 1,479 |

**Which state makes the old colors necessary.** It is only blending. No draw had a stencil test, a write mask or a logic operation, and no drawing area was wider than the stride.

| Blending, measured with a software driver | Draws in 60 frames |
|---|---|
| Source alpha and its inverse | 298,616 |
| The full old color, plus or minus the new color with its alpha | 11,787 |
| None | 53,237 |

**Most of these draws are opaque.** For 80 % of the draws that need the positions, and for 84 % of their triangles, each vertex and each texel has an alpha of 255 (measured with a software driver). The usual case is a palette in format 5650. With this alpha, the [formula of the blending](hardware/graphics-engine.md#blending) gives exactly the new color. We calculated all 65,536 pairs of a new and an old color.

## Possible changes

This is a proposal. The gains are calculated limits, not measurements.

| Change | Expected gain in the mission | Risk for the pixels |
|---|---|---|
| **A. Let more than 256 draws wait** | A minimum of 2 waits in each frame, and not 25. If one thread of the driver keeps its present work of 24 s, the run cannot become shorter than this | None from the rule: the limit has no effect on the pixels. But more textures stay on the GPU, so the limit must count their bytes |
| **B. Draw opaque shapes without the old colors** | 84 % fewer triangles to read, and fewer copies. Alone, it removes only 17 % of the waits, because 1,230 of 1,479 groups also have other draws | Small. Each vertex and texel must have an alpha of exactly 255, also after the light and the linear filter. A test must compare the pixels with the present method |
| **C. Calculate the positions on the CPU of the host** | No waits for positions. The calculation has a cost that we did not measure | Medium. The CPU and the GPU can round differently, so two triangles can wrongly be in one group. The comparison needs a safe distance, and a proof for it |
| **D. FPU and VFPU loads and stores on the fast path** | A part of the 3.08 s of the single steps, and longer runs of the fast path | None for the graphics. The rules for exceptions must stay the same |
| **E. A short loop for the Media Engine while the main CPU is halted** | Very little in the mission. At the title, a part of its 2.79 s | None for the graphics. The loop must end at the same events as the [quiet steps](design.md#quiet-steps) |

- A and B together are better than each one alone: fewer waits, and fewer triangles in each wait.
- For D, there was a [trial](design.md#decoded-code) without a measurable gain. Its scenes were different, and we do not know the part of FPU instructions in them. A new trial must use the mission.
- Two larger changes of the renderer are in [design.md](design.md#positions-from-the-gpu).
- Measure A on a real GPU first. A wait can have a very different cost there.

## What a JIT can give

These are calculated limits from the times above. "No time" is not possible, so a real JIT gives less.

| Part that needs no time, calculated from a measurement with a software driver | Title | Mission |
|---|---|---|
| Nothing (measured) | 44 % | 2.3 % |
| Main CPU | 49 % | 2.6 % |
| Main CPU and Media Engine CPU | 68 % | 2.7 % |
| Graphics | 77 % | 14 % |
| Graphics and main CPU | 98 % | 52 % |
| Graphics, main CPU and Media Engine CPU | 215 % | 143 % |

- **A JIT now gives almost nothing in the mission.** The graphics are 84 % of the run.
- **Without a faster main CPU, the mission stays below 14 %**, also with graphics that need no time.
- **At the title, the Media Engine needs more time than the main CPU.** A JIT only for the main CPU gives little there.

These parts stay slow with a JIT, or make it difficult:

- **The two CPUs go tick by tick.** While the Media Engine works, the main CPU can do only one instruction before the other CPU continues. Blocks of machine code cannot do this. In the mission, it is 10 % of the steps. At the title, the main CPU is usually halted then, so blocks for the Media Engine are possible.
- **The FPU and the VFPU.** If the JIT does not translate them, a block ends after a mean of 2.8 instructions. Their special cases must agree with the interpreter bit by bit. A call of the present function is the safe first solution, and it is slower than machine code.
- **The end of a block.** The JIT must stop before the next event, the timer signal and an access to a device, as the fast path does.
- **Changed code.** `Memory` must remove a block when a write changes its bytes, as it does for the decoded code.
- **The VME, the devices and the graphics** do not change.

## Library or own generator

We read the documentation on 2026-12-26. We did not install or try a library, so we have no measurement of our own.

| | Cranelift | dynasm-rs | iced-x86 | Own generator |
|---|---|---|---|---|
| Version | `cranelift-jit` [0.139.1](https://crates.io/api/v1/crates/cranelift-jit) | `dynasmrt` [5.1.0](https://crates.io/api/v1/crates/dynasmrt) | [1.22.0](https://crates.io/api/v1/crates/iced-x86), feature `code_asm` | |
| License | Apache-2.0 WITH LLVM-exception | MPL-2.0 | MIT | Ours |
| Direct dependencies | [13](https://crates.io/api/v1/crates/cranelift-jit/0.139.1/dependencies), one of them only for Windows | 4 | 0 | 0 |
| Size with dependencies | [197,000 lines](https://lib.rs/crates/cranelift-jit) | [44,000 lines](https://lib.rs/crates/dynasmrt) | [294,000 lines](https://lib.rs/crates/iced-x86), without dependencies | Only the instructions that we use |
| Processors | [x86-64, ARM64, s390x and riscv64](https://github.com/bytecodealliance/wasmtime/blob/2984ebe33cde25d67ea118063785fd101690c13b/cranelift/README.md#L54-L55) | [x86, x86-64, ARM64, riscv32 and riscv64](https://censoredusername.github.io/dynasm-rs/language/index.html) | [Only x86](https://docs.rs/iced-x86/latest/iced_x86/code_asm/) | Only those that we write |
| Our code for a second processor | The same translator (`inferred` from its independent code format) | A second translator (`inferred` from its separate instruction sets) | Not possible | A second translator and a second encoder |
| Selects the registers of the host (`inferred`) | Yes | No | No | No |
| Memory for machine code | In the library (`inferred` from its interface) | [In the library](https://docs.rs/dynasmrt/latest/dynasmrt/), never writable and executable together | We must write it | We must write it |
| Published speed of the translation | [Approximately 10 times faster than LLVM](https://cranelift.dev/) in WebAssembly tests, not ours | None found | None found for making code | None |
| Published speed of the code | [14 % slower than LLVM](https://cranelift.dev/) in the same tests | None found | None found | None |
| Stability | `cranelift-jit` calls itself ["extremely experimental"](https://docs.rs/crate/cranelift-jit/latest), and the interface is not stable | No warning found | No warning found | Ours |

- **`unsafe` code.** Each solution needs it for the call of the generated code. iced-x86 and an own generator also need it for the memory of the code. Now, only `crates/gpu` can have `unsafe` code. Thus `crates/jit` needs a permission of the owner in each case.
- **Our work.** The rules of the [last section](#what-a-jit-can-give) are the same for all four: blocks, events, changed code and the tests against the interpreter. The difference is the encoder, the selection of registers and the second processor.
- **Rust.** Cranelift needs Rust 1.98, and our version is 1.101.

## Recommendation

1. **Make the graphics faster first**, with A and B. Before this, a JIT has no visible effect in the mission.
2. **Then try D again**, because it is small, and a JIT also needs a fast solution for the FPU and the VFPU.
3. **For the JIT, use Cranelift** in `crates/jit`, and keep the interpreter as the reference. Start with x86-64. The same translator can then serve ARM64, and we write no encoder and no code memory. The price is a large dependency with an interface that is not stable.

These results can change the recommendation:

- **A measurement on a real GPU.** If the waits are short there, the main CPU is the limit earlier, and the JIT comes before A and B.
- **The time of the translation.** Before the decision is final, a small trial (`spike`) must translate the blocks of the mission. If the translation causes visible stops, dynasm-rs is the next candidate, because it only encodes instructions.
- **The dependencies.** If the owner does not want a dependency of this size, use an own generator for x86-64. ARM64 is then a second project.
- **Only x86-64.** If ARM64 is not a target, the largest advantage of Cranelift is gone.
