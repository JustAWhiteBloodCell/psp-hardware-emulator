# PWM

## Summary

The PWM makes three signals with a variable pulse width. The block starts at `0x1E300000`. PSPTEK does not describe it. We did not verify these facts on our console.

All facts on this page are `inferred` from `pwm.prx` of 1.50, if the row gives no other label.

## Registers

All addresses are physical. Channel N starts at `0x1E300000` + N x `0x20`. N is 0, 1 or 2.

| Offset | Name | Access | Function |
|---|---|---|---|
| `0x00` | Divisor | R/W | Bits 0 to 5 are the divisor of the clock. This use is a `guess`. The driver waits until bit 15 is 0 before it changes the channel |
| `0x04` | Run | R/W | 1 starts the signal, and 0 stops it. After a stop, the register possibly reads 1 until the signal ends |
| `0x08` | Update | R/W | The driver writes 1 after it changes the two times. A different function reads this bit. Our `guess` is that it reads 1 until the change is complete |
| `0x10` | Time 1 | R/W | 16 bits. The high time or the low time |
| `0x14` | Time 2 | R/W | 16 bits. The other time |

The device clock and I/O enable registers have one bit each for the PWM. See [sysreg.md](sysreg.md).

## Emulation

The module is `crates/psp-core/src/pwm.rs`.

- The signals go to no part of the emulator. The registers only keep their values.
- A change and a stop end immediately. The update register always reads 0, and bit 15 of the divisor always reads 0.
- All registers are 0 at the start. This is a `guess`.
- A write to a bit that is not on this page is a fault.

## Open questions

- **Where do the three signals go?** Possible answers are the light of the screen and an LED. Change a channel on a console and look at the result.
- **Which time is the high time?** Measure the signal, or compare the light with the two values.

## Sources

1. `pwm.prx` of 1.50: all facts with the label `inferred`
2. [PSPTEK](https://uofw.github.io/upspd/docs/hardware/PSPTEK.htm): it names the PWM in its list of the I/O bits, but it does not describe the registers. We read it on 2026-12-26
