# Timers

## Summary

The PSP has a clock that counts microseconds and four system timers. The kernel uses the clock to schedule its threads. The CPU also has its own counter, which is not on this page.

We did not verify these facts on our console.

## Kernel clock

The registers start at `0x1C600000`. The clock uses interrupt 19. `inferred` from [3]

| Address | Name | Access | Function | Evidence |
|---|---|---|---|---|
| `0x1C600000` | Count | R/W | Microseconds. It has 32 bits and starts again at 0 | `inferred` from [3] |
| `0x1C600004` | Alarm | R/W | The interrupt occurs when the count gets to this value | `inferred` from [3] |
| `0x1C600008` | Divisor | R/W | The kernel writes 48 | `inferred` from [3] |
| `0x1C60000C` | Multiplier | R/W | The kernel writes 1 | `inferred` from [3] |
| `0x1C600010` | Unknown | R/W | The kernel writes 0 at the start | `inferred` from [3] |

The interrupt handler of the kernel does not write a register to clear the interrupt. It only sets the next alarm. `inferred` from [3] Thus our `guess` is that a write to the alarm register clears the interrupt.

The kernel never sets an alarm that is too near. It uses a minimum time. `inferred` from [3] When it continues after a suspend, it compares the saved count with the alarm. If the count is equal to the alarm or a little after it, the kernel sets the count to the alarm minus 1. `inferred` from [3] Thus the interrupt needs the exact value, and an alarm in the past does not operate. `inferred` from [3]

## System timers

The registers start at `0x1C500000`. Each of the four timers has a block of `0x10` bytes. They use the interrupts 15 to 18. `documented` [1] and `inferred` from [4]

| Offset in the block | Name | Access | Function | Evidence |
|---|---|---|---|---|
| `0x00` | Control | R/W | See the next table. A read clears the number of expirations | `inferred` from [2] and [4] |
| `0x04` | Remaining | R | The cycles before the timer expires | `inferred` from [2] and [4] |
| `0x08` | Multiplier | R/W | Changes the rate of the timer | `inferred` from [2] and [4] |
| `0x0C` | Divisor | R/W | Changes the rate of the timer | `inferred` from [2] and [4] |
| `0x100` | Control copy | R | The same value as the control register. A read does not clear a bit | `inferred` from [2] and [4] |

| Control bits | Function | Evidence |
|---|---|---|
| 0 to 21 | The limit. The timer counts down from it | `inferred` from [2] and [4] |
| 22 | 1 permits the interrupt | `inferred` from [2] and [4] |
| 23 | 1 lets the timer count | `inferred` from [2] and [4] |
| 24 to 31 in a read | The number of expirations | `inferred` from [2] and [4] |
| 31 in a write | 1 starts the timer again at the limit | `inferred` from [2] and [4] |

This is how we found the functions:

- The driver calculates the count as the limit minus the value at `0x04`. Thus the value at `0x04` goes down.
- To start the timer, the driver reads `0x100`, adds bit 23 and writes the result to the control register. The limit must stay the same, so `0x100` contains the limit.
- The interrupt handler reads the control register and then sets its own number of expirations to 0. Most other functions read `0x100` and do not do this. The function that sets the count to 0 also reads the control register, but it then writes bit 31. Thus only a read of the control register clears the number.
- When the driver stops the timer, it clears bit 31. If not, 128 or more expirations look like a command to start again.

The comments in the uOFW source give different names to some of these registers.

To get a period of N cycles, the driver writes N − 1 as the limit. `inferred` from [2] Thus a period is the limit plus one.

## Clock rates

The kernel writes 48 as the divisor to get microseconds, so the input of the clock is 48 MHz. `inferred` from [3] We use the same input for the system timers. This is a `guess`, but it agrees with a comment in [2]: the longest period is approximately 1/10 of a second.

The driver of the system timers accepts only rates of 1/12 or lower. `inferred` from [2] and [4] At the start, it writes `0xFFFFFFFF` to the multiplier and the divisor. `inferred` from [2] and [4] We use this as a rate of 1. This is a `guess`.

## Emulation

The modules are `clock.rs`, `system_timers.rs` and `rate.rs` in `crates/psp-core/src`.

- The timers and the clock do not change with the speed of the CPU. They get their time in [ticks](../design.md#ticks). This is `inferred` from the driver, which always writes the same divisor.
- The interrupt of a system timer is active while the number of expirations is not 0. This is a `guess`.
- The number of expirations stops at 255. This is a `guess`.
- Before the program writes a multiplier and a divisor, the clock does not count. This is a `guess`.
- A value that is not 0 in `0x1C600010` is a fault, and also a divisor of 0.

## Open questions

- **Does a write to the alarm register clear the interrupt?** Read the interrupt flags before and after the write.
- **Does an alarm in the past operate?** Set the alarm to the count minus one, and wait.
- **What does `0x1C600010` do?** Write 1 to it, and read the count and the interrupt flags.
- **What is the input clock of the system timers?** Compare a timer with the kernel clock.
- **Which CPU frequency does each firmware use?** Log the writes to the clock registers. See [sysreg.md](sysreg.md#clock-select).

## Sources

1. [PSPTEK](https://uofw.github.io/upspd/docs/hardware/PSPTEK.htm), "PSP Interrupt Management Controller"
2. uOFW, [`src/kd/systimer/systimer.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/systimer/systimer.c) and [`include/common/hardware.h`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/include/common/hardware.h)
3. The module `threadman.prx` of firmware 1.50
4. The module `systimer.prx` of firmware 1.50
