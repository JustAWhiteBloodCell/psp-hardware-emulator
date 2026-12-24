# Display

## Summary

Two devices make the picture on the LCD. The scanout is a part of DMACplus. It reads the framebuffer from memory. The LCD controller gives the timing. The firmware driver calls it LCDC. A timer counts the lines for the firmware.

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

### Color conversion

The block starts at `0x1C800150`. It is a different part of DMACplus, and it changes the pictures of the video decoder to RGB. The driver calls it AVC. All facts are `inferred` from `dmacplus.prx` 1.50. The use for the video colors is a `guess` from the name and the matrix.

| Address | Name | Access | Function |
|---|---|---|---|
| `0x1C800150` to `0x1C800158` | Matrix | R/W | Each register has three numbers of 10 bits, at bits 0, 10 and 20 |
| `0x1C80015C` | Unknown | R/W | A number in bits 0 to 7, and one switch in bit 8 |
| `0x1C800160` | Control | R/W | Bit 0 is probably the start. The driver writes 0 to stop |

The driver reads the first four registers at its start, and writes them again after a suspend.

The module is `crates/psp-core/src/color_conversion.rs`. The registers keep their values, and they are 0 at the start, which is a `guess`. A conversion is not emulated, so a control value that is not 0 is a fault.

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

### Display timer

The block starts at `0x1E740000`. It is timer 1 of the peripheral bus. `documented` [2]

| Address | Name | Access | Function | Evidence |
|---|---|---|---|---|
| `0x1E740000` | Control | R/W | 0 stops the timer. The driver writes `0x20201` to start it | `inferred` from [2] and [4] |
| `0x1E740004` | Count | R/W | The number of lines | `inferred` from [4] |
| `0x1E740008` | Count at sync | R | The count at the end of the last vertical sync | `inferred` from [4] |
| `0x1E74000C` | Limit | W | The driver writes `0xFFFFFFFF`. The name is a guess | `guess` |
| `0x1E740010` | Unknown | W | The driver writes 0 | `inferred` from [2] and [4] |
| `0x1E740014` | Unknown | W | The driver writes 0 | `inferred` from [2] and [4] |
| `0x1E740020` | Status | R | A bit is 1 while a register is busy. See the next table | `inferred` from [2] and [4] |
| `0x1E740024` | Unknown | W | The driver writes 1 after it starts the timer | `inferred` from [2] and [4] |

The driver waits until a status bit is 0 before it writes the related register. `inferred` from [2] and [4]

| Status bit | Register |
|---|---|
| 0 | Possibly the full timer. The driver waits for it before it starts the timer |
| 1 | Count |
| 2 | Control |
| 3 | Limit |
| 4 | `0x1E740010` |
| 5 | `0x1E740014` |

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

`documented` [2] and [3], and `inferred` from [5]

| Item | X | Y in [5] | Y in [2] and [3] |
|---|---|---|---|
| Back porch | 41 | 10 | 2 |
| Sync width | 2 | 2 | 2 |
| Front porch | 2 | 2 | 10 |
| Resolution | 480 | 272 | 272 |
| Total | 525 | 286 | 286 |

The sources disagree about the Y porches. The totals are the same, so the rate is also the same.

The pixel clock is 9 MHz. `documented` [2] Thus the LCD shows 9,000,000 / (525 × 286) = 59.94 pictures each second. `inferred` from these values

### Raster

The controller sends the picture, the front porch, the sync and the back porch, in this sequence. This is the usual sequence of an LCD. The next section shows that the sequence of the lines agrees with [4]. The driver of [5] has functions that read the X and Y positions. We did not find which pixel has position 0. Our `guess` is the first pixel of the picture.

### Count of the lines

`display.prx` calculates the number of the current line from the display timer. `inferred` from [4]

1. It subtracts the count at sync from the count.
2. It subtracts 1 and adds 4.
3. If the result is 286 or more, it subtracts 286. The number comes from the LCD driver.

The result is 0 in the first line after the picture. The driver compares it with 14, the number of lines without a picture, to find if there is a vertical blank. The number 4 is the front porch plus the sync width of [5]. Thus the hardware copies the count during the last line of the sync.

Before the driver starts the timer, it selects clock 4. After the start, it selects clock 7. `inferred` from [2] and [4] Thus clock 7 is probably the signal for a new line. This is a `guess`.

### Vertical blank

The vertical blank is interrupt 30. `documented` [1] It starts after the last line of the picture. This is a `guess`.

The peripheral timers have different interrupts. `documented` [2] Thus our `guess` is that the LCD controller makes interrupt 30, and not the display timer. But [2] and [4] start the timer immediately before they permit the interrupt, so the interrupt possibly needs the timer.

## Emulation

The modules are `scanout.rs`, `lcd_controller.rs`, `raster.rs` and `display_timer.rs` in `crates/psp-core/src`.

- The scanout gives the framebuffer address, the stride and the pixel format. `Framebuffer::rgb` reads the picture from memory.
- A width that is not 480, an unknown format and an unknown configuration bit are faults.
- The timing registers change the raster, but they have no effect on the picture.
- The raster moves while bits 0 and 1 of the control register are 1. If they are 0, it keeps its position. This is a `guess`.
- The pixel clock is always 9 MHz. The clock select in the system registers has no effect.
- The line of interrupt 30 is active during the full vertical blank. The interrupt controller uses only its start.
- The display timer always counts the lines, also while its clock is off or different. The driver writes the count again when it continues.
- The status of the display timer is always 0, because a write is complete immediately.
- For the display timer, a value that the driver of [4] does not write is a fault. The count accepts all values.
- All registers are 0 at the start. This is a `guess`.

## Open questions

- **When does a new framebuffer address have an effect?** Change the address in the middle of a picture on a console.
- **Does interrupt 30 need the display timer?** Stop the timer, and read the interrupt flags after 20 milliseconds.
- **In which line does interrupt 30 start?** Read the Y position in the interrupt handler.
- **Which pixel has the X and Y position 0?** Read the two positions and the display timer many times.
- **Which Y porches are correct?** Read `0x1E140020` and `0x1E140028` on each firmware version.
- **What do the bits of `0x1E740000` and the register `0x1E740024` do?** Clear one bit at a time, and read the count.
- **What does configuration bit 1 do?** Clear it on a console.

## Sources

1. [PSPTEK](https://uofw.github.io/upspd/docs/hardware/PSPTEK.htm), "LCDC I/O Registers" and "PSP Interrupt Management Controller"
2. iplsdk, [`src`](https://github.com/DaveeFTW/iplsdk/tree/ca02f07c4e068fff84d3336d63d2db7b220e4bd5/src): `dmacplus`, `lcdc` and `display`
3. uOFW, [`src/kd/lowio/lcdc.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/lowio/lcdc.c)
4. The module `display.prx` of firmware 1.50
5. The module `lcdc.prx` of firmware 1.50
