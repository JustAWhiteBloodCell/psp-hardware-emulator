# GPIO

## Summary

The GPIO block reads and changes 32 general pins of the CPU chip. The block starts at `0x1E240000`. We did not verify these facts on our console.

## Registers

All addresses are physical. In each register, bit N is pin N.

| Address | Name | Access | Function | Evidence |
|---|---|---|---|---|
| `0x1E240000` | Output enable | R/W | 1 makes the pin an output | `inferred` from [2] and [3] |
| `0x1E240004` | Read | R | The value of each pin | `documented` [1] |
| `0x1E240008` | Set | W | 1 sets the pin. 0 has no effect | `documented` [1] |
| `0x1E24000C` | Clear | W | 1 clears the pin. 0 has no effect | `documented` [1] |
| `0x1E240010` | Interrupt mask | R/W | The driver clears a bit to permit the interrupt of that pin | `inferred` from [3] |
| `0x1E240014`, `0x1E240018`, `0x1E24001C` | Unknown | R/W | Probably for the interrupts. iplsdk writes 0 to `0x1E24001C` at the start | `inferred` from [3] |
| `0x1E240020` | Interrupt state | R | 1 shows an interrupt of that pin | `inferred` from [3] |
| `0x1E240024` | Interrupt clear | W | 1 clears the interrupt of that pin | `inferred` from [3] |
| `0x1E240040` | Input enable | R/W | 1 makes the pin an input | `inferred` from [2] and [3] |

A pin must also be on in the GPIO enable register `0x1C10007C`. See [sysreg.md](sysreg.md). `inferred` from [2] and [3]

GPIO uses interrupt 4. `documented` [1]

## Pins

| Pin | Use | Evidence |
|---|---|---|
| 4 | The boot ROM reads it to select the boot source. 0 is the NAND and 1 is the Memory Stick | `documented` [4] |

## Emulation

The module is `crates/psp-core/src/gpio.rs`.

- An output pin reads the value that the program gave to it. This is a `guess`.
- A pin that is not an input or an output reads 0. This is a `guess`.
- If a pin is an input and an output, it reads as an output. This is a `guess`.
- All registers are 0 at the start. This is a `guess`.
- The device does not examine `0x1C10007C`.
- The interrupt registers are not emulated. An access to them is a fault.

## Open questions

- **What does a disabled pin read?** On a console, read a pin before and after a change of each enable register.
- **What do `0x1E240014` to `0x1E24001C` do?** Change one bit and examine when the interrupt occurs.

## Sources

1. [PSPTEK](https://uofw.github.io/upspd/docs/hardware/PSPTEK.htm), "PSP GPIO Controller" and "PSP Interrupt Management Controller"
2. uOFW, [`src/kd/lowio/gpio.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/lowio/gpio.c)
3. iplsdk, [`src/gpio`](https://github.com/DaveeFTW/iplsdk/tree/ca02f07c4e068fff84d3336d63d2db7b220e4bd5/src/gpio)
4. uOFW, `src/preipl/payload.S`. The author of our boot ROM must not open it.
