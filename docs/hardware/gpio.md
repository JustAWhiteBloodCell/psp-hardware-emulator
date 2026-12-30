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
| `0x1E240010` | Level mode | R/W | 1 selects the level of the pin, and 0 selects an edge | `inferred` from [5] |
| `0x1E240014` | Falling edge | R/W | 1 makes an interrupt when the pin changes from 1 to 0 | `inferred` from [5]. The direction is a `guess` |
| `0x1E240018` | Rising edge | R/W | 1 makes an interrupt when the pin changes from 0 to 1 | `inferred` from [5]. The direction is a `guess` |
| `0x1E24001C` | Interrupt enable | R/W | 1 permits the interrupt of that pin. The program writes 0 at the start | `inferred` from [3] and [5] |
| `0x1E240020` | Interrupt state | R | 1 shows an interrupt of that pin | `inferred` from [3] |
| `0x1E240024` | Interrupt clear | W | 1 clears the interrupt of that pin | `inferred` from [3] |
| `0x1E240030` | Capture pins | R/W | The pin number for each of four timer capture ports. Port N has 5 bits, at bit 8 x N | `inferred` from `gpio.prx` 1.50 |
| `0x1E240034` | Capture enable | R/W | Bit N starts the capture of port N | `inferred` from `gpio.prx` 1.50. The name "capture" is a `guess` |
| `0x1E240040` | Input enable | R/W | 1 makes the pin an input | `inferred` from [2] and [3] |
| `0x1E240048` | Capture state | R | The IPL waits until bits 0 and 1 are 0 before it changes the interrupt mode. Possibly the state of a timer capture | `inferred` from [5]. The use is a `guess` |

The 1.50 IPL has five interrupt modes for a pin. They use the first three interrupt registers: two level modes, one mode for each edge, and one mode for the two edges. `inferred` from [5]

A pin must also be on in the GPIO enable register `0x1C10007C`. See [sysreg.md](sysreg.md). `inferred` from [2] and [3]

GPIO uses interrupt 4. `documented` [1]

## Pins

| Pin | Use | Evidence |
|---|---|---|
| 3 | The CPU asks syscon to do a command. See [syscon.md](syscon.md#pins) | `documented` in [syscon.md](syscon.md#sources) |
| 4 | Syscon tells the CPU that the answer is ready. See [syscon.md](syscon.md#pins) | `documented` in [syscon.md](syscon.md#sources) |
| 4 | The boot ROM reads it to select the boot source. 0 is the NAND and 1 is the Memory Stick | `documented` [4] |
| 6 | The LED of the Memory Stick. 1 is on | The use is `documented` [6]. The value is `inferred` from `led.prx` 1.50, see [LEDs](#leds) |
| 7 | The LED of the WLAN. 1 is on | The same evidence |
| 24 | 1 if the chip of the UMD drive operates. See [umd.md](umd.md#start) | `inferred` in [umd.md](umd.md) |
| 25 | The CPU sets it to 1 to use a UMD disc. See [umd.md](umd.md#disc-power) | `inferred` in [umd.md](umd.md) |
| 26 | 1 if there is a UMD disc. The two edges give an interrupt. See [umd.md](umd.md#removal) | `inferred` in [umd.md](umd.md) |

### LEDs

`led.prx` of 1.50 controls two LEDs. All facts here are `inferred` from this module and from `gpio.prx` and `syscon.prx` of 1.50:

- At its start, it sends the [syscon command `0x47`](syscon.md#switches) with `0x50` and then `0x90`. Then it makes the pins 6 and 7 outputs.
- For an LED that is on, it writes the bit to the set register. For an LED that is off, and for the two LEDs when the module stops, it writes to the clear register. Thus 1 is on.

**Our own program did not switch the LEDs on.** The [dump program](../rom-dump.md#why-did-the-leds-not-operate) does the same steps before the kernel starts. On 2026-12-29 the two LEDs did not operate on a PSP-1001, but the program was correct in all other parts. Thus these steps are possibly not sufficient, or syscon did not get the commands.

## Emulation

The module is `crates/psp-core/src/gpio.rs`.

- Pin 4 is 0 at the start. Only the [service mode](syscon.md#service-mode) makes it 1.
- An output pin reads the value that the program gave to it. This is a `guess`.
- A pin that is not an input or an output reads 0. This is a `guess`.
- If a pin is an input and an output, it reads as an output. This is a `guess`.
- All registers are 0 at the start. This is a `guess`.
- The device does not examine `0x1C10007C`.
- `0x1E240020` also shows an interrupt that is not enabled. This is a `guess`.
- Only the edge modes operate. A 1 in the level mode register is a fault.
- Captures are not emulated. A 1 in the capture enable register is a fault. The capture state is always 0, because no capture can start.

## Open questions

- **What do the LEDs need before the kernel starts?** Let a program write the answers of syscon and the GPIO registers to the stick, and look at the LEDs.
- **What does a disabled pin read?** On a console, read a pin before and after a change of each enable register.
- **Which edge does each register select?** Change one bit, change the pin and examine the interrupt state.

## Sources

1. [PSPTEK](https://uofw.github.io/upspd/docs/hardware/PSPTEK.htm), "PSP GPIO Controller" and "PSP Interrupt Management Controller"
2. uOFW, [`src/kd/lowio/gpio.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/lowio/gpio.c)
3. iplsdk, [`src/gpio`](https://github.com/DaveeFTW/iplsdk/tree/ca02f07c4e068fff84d3336d63d2db7b220e4bd5/src/gpio)
4. uOFW, `src/preipl/payload.S`. The author of our boot ROM must not open it.
5. The 1.50 IPL, part 2. See [ipl-1.50.md](ipl-1.50.md)
6. PSP_IPL_SDK, [`MS_MULTI_LOADER/fatload.c`](https://github.com/mathieulh/PSP_IPL_SDK/blob/cf7fe15ca121d872bf99e24cbc0d17b93f384440/MS_MULTI_LOADER/fatload.c#L36-L50): the pins 6 and 7 as LEDs. Its code does not show if 1 or 0 is on. It first permits the two LEDs with the [syscon command `0x47`](syscon.md#switches)
