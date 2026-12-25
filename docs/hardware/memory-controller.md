# Main memory controller

## Summary

This device controls the DDR memory chip at `0x08000000`. The IPL must start it before a program can use the main memory. Its registers start at `0x1D000000`. We did not verify these facts on our console.

## Registers

All addresses are physical. No source gives official names, so most names here are descriptions.

| Address | Name | Access | Function | Evidence |
|---|---|---|---|---|
| `0x1D000000` | Status | R | Before a sleep, `syscon.prx` 1.50 waits until bit 9 is 0. We do not know the other bits | `inferred` from `syscon.prx` at `0x3138` |
| `0x1D000004` | Flush | R/W | `emc_ddr.prx` 1.50 writes this register, and waits until some of the bits 0 to 3 are 0. Its argument selects these bits. The value that it writes is random, because it comes from the CPU register v1, which the function does not set. In our run, the values were 4 and `0x55F20`. `mebooter.prx` uses this before it starts the second CPU. The name is a `guess`: possibly the controller writes its buffers to the memory | `inferred` from [2] and [3] |
| `0x1D000020` | Command | R/W | Bit 15 starts the command in bits 0 to 7. Bit 16 is 1 while the command operates | `inferred` from [1] and [2] |
| `0x1D000024` | Parameter | R/W | The address bits of the command. Bits 16 and more are the bank | `inferred` from [1] and [2] |
| `0x1D00002C` | Refresh | R/W | Bit 31 is on, and the other bits are a counter value. Possibly the refresh | `guess` |
| `0x1D000030` | Settings | R/W | Possibly the time settings | `guess` |
| `0x1D000034`, `0x1D000038`, `0x1D000044` | Settings | R/W | Possibly the time settings | `guess` |
| `0x1D000040` | Calibration | R/W | The programs write some values in sequence. Bit 8 shows the end of a step in the 1.00 driver | `inferred` from [1] and [3] |

The drivers of 1.50, 2.50 and 6.61 have the same calibration function. It writes `0x2B` until bit 8 is 1, but not more than 64 times. Then it writes `0x2A` one time more than the number of these steps, and at the end `0x20`. It returns the number of steps. 6.61 uses it when a program selects a different clock. `inferred` from `emc_ddr.prx` 1.50 at `0x130`, 2.50 at `0x158`, and the RAM of 6.61 at `0x88087818`

## Commands

| Command | Function |
|---|---|
| `0x02` | Unknown. Possibly the self-refresh, with which the chip keeps its data during a sleep |
| `0x20` | Write a mode register of the chip. The bank selects the register |
| `0x22` | Refresh |
| `0x25` | Precharge |

The numbers are `documented` in [1], except `0x02`. `syscon.prx` 1.50 sends `0x02` as the last command before a sleep, with the parameter 0. `inferred` from `syscon.prx` at `0x3148` The functions are a `guess`. They agree with the usual start sequence of a DDR chip: one precharge of all banks, two refreshes, the mode register and the extended mode register.

[ipl-1.50.md](ipl-1.50.md#10-main-memory-commands) gives the sequence of the 1.50 IPL.

## Emulation

The module is `crates/psp-core/src/memory_controller.rs`.

- The memory operates from the start, also before the IPL starts this controller. On a console, it does not.
- The registers keep their values. The values have no effect on the memory.
- Each command ends immediately, so the busy bit is always 0. This is a `guess` that no program needs the delay.
- The device permits only the values of the 1.50 IPL and of `syscon.prx` 1.50 for the command, and the values of the 1.50 IPL and of the drivers for the calibration. All others are faults.
- Bit 8 of the calibration register is always 0, because the register keeps only the written value. That a console has a 1 there after some steps is a `guess`. The driver does all 64 steps and then continues, and the memory does not change.
- Command `0x02` has no effect, because the main memory always keeps its data.
- `0x1D000000` is always 0, which is a `guess` for the bits other than bit 9. A write to it is a fault.
- A flush ends immediately. `0x1D000004` accepts all values, and it is always 0.
- All registers are 0 at the start. This is a `guess`.

## Open questions

- **What do the settings change?** Compare the values that the IPL writes for each memory chip with the documents of that chip.
- **What are the values at the start?** Read the registers on a console before the IPL changes them.

- **When does the calibration set bit 8?** Write `0x2B` to `0x1D000040` on a console, read it after each write, and count the steps until bit 8 is 1. Then write `0x2A` and `0x20`, as the driver does.

## Sources

1. iplsdk, [`src/emcddr`](https://github.com/DaveeFTW/iplsdk/tree/ca02f07c4e068fff84d3336d63d2db7b220e4bd5/src/emcddr)
2. The 1.50 IPL, part 2. See [ipl-1.50.md](ipl-1.50.md)
3. The 1.00 module `emc_ddr.prx`
