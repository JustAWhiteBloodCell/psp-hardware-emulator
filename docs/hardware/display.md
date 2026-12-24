# Display

## Summary

Two devices make the picture on the LCD. The scanout is a part of DMACplus. It reads the framebuffer from memory. The LCD controller gives the timing. The firmware driver calls it LCDC.

We did not verify these facts on our console. This page describes the PSP-1000.

## Registers

All addresses are physical. Each register has 32 bits.

### Scanout

The block starts at `0x1C800100`. We have only one source for it.

| Address | Name | Access | Function | Evidence |
|---|---|---|---|---|
| `0x1C800100` | Framebuffer address | R/W | A physical address. The driver permits only multiples of 16 | `documented` [2] |
| `0x1C800104` | Pixel format | R/W | See [Pixel formats](#pixel-formats) | `documented` [2] |
| `0x1C800108` | Width | R/W | Pixels in a line. The driver permits only multiples of 8 | `documented` [2] |
| `0x1C80010C` | Stride | R/W | Pixels from one line to the next. The driver permits only multiples of 64 | `documented` [2] |
| `0x1C800110` | Configuration | R/W | Bit 0 starts the scanout. Bit 1 is unknown, and the driver sets it at the start | `documented` [2] |

### LCD controller

The block starts at `0x1E140000`.

| Address | Name | Access | Function | Evidence |
|---|---|---|---|---|
| `0x1E140000` | Control | R/W | The drivers set bits 0 and 1 to start the controller | `documented` [1] |
| `0x1E140004` | Sync difference | R/W | 0 for the LCD | `documented` [1] |
| `0x1E140008` | Unknown | R/W | The driver of [2] writes the pixel format here | `documented` [1] |
| `0x1E140010` | X back porch | R/W | Timing, in pixels | `documented` [1] |
| `0x1E140014` | X sync width | R/W | Timing, in pixels | `documented` [1] |
| `0x1E140018` | X front porch | R/W | Timing, in pixels | `documented` [1] |
| `0x1E14001C` | X resolution | R/W | Timing, in pixels | `documented` [1] |
| `0x1E140020` | Y back porch | R/W | Timing, in lines | `documented` [1] |
| `0x1E140024` | Y sync width | R/W | Timing, in lines | `documented` [1] |
| `0x1E140028` | Y front porch | R/W | Timing, in lines | `documented` [1] |
| `0x1E14002C` | Y resolution | R/W | Timing, in lines | `documented` [1] |
| `0x1E140030` | X position | R | The pixel that the controller sends now | `documented` [1] |
| `0x1E140034` | Y position | R | The line that the controller sends now | `documented` [1] |
| `0x1E140040` | Y shift | R/W | Moves the picture | `documented` [1] |
| `0x1E140044` | X shift | R/W | Moves the picture | `documented` [1] |
| `0x1E140048` | Scaled X resolution | R/W | The width of the picture | `documented` [1] |
| `0x1E14004C` | Scaled Y resolution | R/W | The height of the picture | `documented` [1] |
| `0x1E140050` | Unknown | R/W | Unknown | `documented` [1] |
| `0x1E140070` | Unknown | R/W | The driver writes 1 on the PSP-2000 and later | `documented` [1] |

## Behavior

### Pixel formats

| Value | Format | Evidence |
|---|---|---|
| 0 | RGBA8888 | `documented` [2] |
| 1 | RGB565 | `documented` [2] |
| 2 | RGBA5551 | `documented` [2] |
| 3 | RGBA4444 | `documented` [2] |

The driver changes the format only when the scanout is off. `inferred` from [2]

### Black picture

To show black, the driver sets the stride to 0 and uses a small buffer with zeros. `inferred` from [2] Thus the hardware shows the same line 272 times.

### Timing of the LCD

The drivers of [2] and [3] have the same values for the LCD. `documented` [2]

| Item | X | Y |
|---|---|---|
| Back porch | 41 | 2 |
| Sync width | 2 | 2 |
| Front porch | 2 | 10 |
| Resolution | 480 | 272 |
| Total | 525 | 286 |

The pixel clock is 9 MHz. `documented` [2] Thus the LCD shows 9,000,000 / (525 × 286) = 59.94 pictures each second. `inferred` from these values

### Vertical blank

The vertical blank is interrupt 30. `documented` [1] iplsdk starts timer 1 of the peripheral bus at `0x1E740000` for it. `inferred` from [2], `setup_vblank_irq` We do not know how the timer and the interrupt are connected.

## Emulation

The modules are `crates/psp-core/src/scanout.rs` and `crates/psp-core/src/lcd_controller.rs`.

- The scanout gives the framebuffer address, the stride and the pixel format. `Framebuffer::rgb` reads the picture from memory.
- A width that is not 480, an unknown format and an unknown configuration bit are faults.
- The LCD controller keeps its values, but they have no effect on the picture.
- The X and Y positions are faults, because the device has no time yet.
- There is no vertical blank interrupt yet.
- All registers are 0 at the start. This is a `guess`.

## Open questions

- **When does a new framebuffer address have an effect?** Change the address in the middle of a picture on a console.
- **How does the timer at `0x1E740000` start interrupt 30?** `display.prx` of 1.50 uses the offsets `0x00` to `0x24` of this timer. Read its code. The interrupt controller holds interrupt 30, and the kernel clears it there. See [interrupts.md](interrupts.md#held-interrupts).
- **What does configuration bit 1 do?** Clear it on a console.

## Sources

1. [PSPTEK](https://uofw.github.io/upspd/docs/hardware/PSPTEK.htm), "LCDC I/O Registers" and "PSP Interrupt Management Controller"
2. iplsdk, [`src`](https://github.com/DaveeFTW/iplsdk/tree/ca02f07c4e068fff84d3336d63d2db7b220e4bd5/src): `dmacplus`, `lcdc` and `display`
3. uOFW, [`src/kd/lowio/lcdc.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/lowio/lcdc.c)
