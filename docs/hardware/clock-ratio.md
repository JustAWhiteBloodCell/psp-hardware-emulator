# Clock ratio

## Summary

Two registers divide the frequency of the PLL. One gives the CPU clock, and one gives the bus clock. The PLL is in the [system registers](sysreg.md#clock-select).

We did not verify these facts on our console. All facts on this page are `inferred` from `sysreg.prx` of 1.50, if the text gives no other label.

## Registers

All addresses are physical. The registers have 32 bits.

| Address | Name | Frequency |
|---|---|---|
| `0x1C200000` | CPU clock | PLL × numerator / denominator |
| `0x1C200004` | Bus clock | PLL / 2 × numerator / denominator |

The two registers have the same format:

| Bits | Function |
|---|---|
| 0 to 8 | Denominator |
| 16 to 24 | Numerator |

The other bits are always 0 in the values of the driver.

## Behavior

- To set a frequency, the driver uses the denominator 511 and calculates the numerator. The numerator is 1 to 511.
- The driver has a second function that takes the numerator and the denominator. It refuses a numerator that is larger than the denominator.
- Before the VSH starts the system again, the firmware sets the bus clock to 111 MHz and the CPU clock to 222 MHz. We read these two parameters in a run of the emulator.
- The Media Engine has its own register at `0x1C200000`. See [media-engine.md](media-engine.md).

## Emulation

The module is `crates/psp-core/src/clock_ratio.rs`.

- The registers keep their values. The CPU of the emulator always has 222 MHz, and the PLL has 222 MHz at the start. Thus a ratio of 1 agrees with the emulator.
- Each other ratio gives a warning, and the speed does not change.
- The two ratios are 511 / 511 at the start. This is a `guess`.
- An unknown bit and a denominator of 0 are a fault.
- If a program changes the PLL, the [system registers](sysreg.md) give the warning. The ratio is not a part of that warning.

## Open questions

- **What are the values after a reset?** Read the two registers on a console before the firmware writes them.
- **When does a new ratio start?** Write a ratio on a console and measure the CPU counter against the microsecond clock.
- **Which devices use the bus clock?** Change only the bus ratio, and measure the timers and the LCD.
