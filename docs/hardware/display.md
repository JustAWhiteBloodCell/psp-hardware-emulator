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

The block starts at `0x1C800120`. It is [channel 1](dma.md#channels-of-dmacplus) of DMACplus, and it changes the pictures of the [video decoder](video-decoder.md) to RGB. The driver calls it AVC. The facts are `inferred` from `dmacplus.prx` of 2.50, at `0x8807CE40`, `0x8807D0C8` and `0x8807D618` in the RAM, if there is no other label.

| Address | Name | Access | Function |
|---|---|---|---|
| `0x1C800120` to `0x1C80013C` | Buffers | R/W | The addresses of the 8 [picture buffers](#picture-buffers) |
| `0x1C800140` | Size and mode | R/W | Bits 16 to 21: height. Bits 8 to 13: width. Both are in blocks of 16 pixels. Bit 0 is 1 for a picture in 6 buffers. Bits 1 and 2 are unknown settings of the driver |
| `0x1C800144` | Output | R/W | Address of the RGB picture |
| `0x1C800148` | Second output | R/W | An address, or 0. We do not know which part of the picture goes there |
| `0x1C80014C` | Format | R/W | Bits 8 to 31: pixels from one line to the next. Bits 1 and 2: format. Bit 0 is 1 if there is a second output |
| `0x1C800150` to `0x1C800158` | Matrix | R/W | One register for each of red, green and blue. Bits 0 to 9 are the factor of the brightness, bits 10 to 19 that of Cb, and bits 20 to 29 that of Cr |
| `0x1C80015C` | Levels | R/W | Bits 0 to 7: the value of black. Bit 8 is 1. It probably selects colors that have 128 as the middle, which is a `guess` |
| `0x1C800160` | Control | R/W | `0xD` starts a conversion, and 0 stops it |

- JPCSP has the same registers, and gives the same meaning for the size, the format and the start. `documented` [6]
- The formats have the numbers of the [scanout](#pixel-formats). `documented` [6]
- The end gives interrupt 21, with bit 1 in the [interrupt registers](dma.md#interrupts) of DMACplus.
- A video picture uses the control value `0xD`. Bits 2 and 3 probably permit the two interrupts, which is a `guess` from the other channels.

The driver of 2.50 writes these numbers. With 7 bits after the point, they are the usual factors for video. Thus the numbers have a sign and 7 bits after the point. `inferred` from the values

| Register | Value | Brightness | Cb | Cr |
|---|---|---|---|---|
| `0x1C800150`, red | `0x0CC00095` | 1.164 | 0 | 1.594 |
| `0x1C800154`, green | `0x398F3895` | 1.164 | -0.391 | -0.813 |
| `0x1C800158`, blue | `0x00040895` | 1.164 | 2.016 | 0 |
| `0x1C80015C` | `0x110` | Black is 16 | | |

#### Picture buffers

The first 4 buffers have the brightness, with one byte for each pixel. The last 4 have the color, with two bytes for 2 x 2 pixels.

- Two buffers have the left 16 pixels of each 32 pixels, and two have the right 16 pixels. The other division is by lines: each buffer has each second line.
- A buffer contains columns of 16 bytes. A column goes from the top to the bottom of the picture, and then the next column starts.

The columns and the two halves are `inferred` from `mpegbase.prx` of 2.50, from `0x88217878` to `0x88217DB8` in the RAM. The driver there calculates the addresses for a part of a picture. The sequence of the lines and of Cb and Cr is `documented` [6].

| Buffer | Contents |
|---|---|
| 0 and 1 | Brightness of the even lines, left and right half |
| 2 and 3 | Brightness of the odd lines, left and right half |
| 4 and 5 | Cb and then Cr for the even color lines, left and right half |
| 6 and 7 | The same for the odd color lines |

**The sources disagree.** For JPCSP, the buffers 4 and 5 have the same half and different lines, and 6 and 7 have the other half. [6] The driver of 2.50 exchanges 4 with 5, and 6 with 7, if the part starts at a right half. It does the same with 0 and 1, and with 2 and 3. Thus we use the driver.

**The buffers are in the local RAM of the Media Engine.** For the first picture of a video, the driver of 2.50 wrote the addresses `0x2000`, `0x82000`, `0xA000`, `0x8A000`, `0x32000`, `0xB2000`, `0x36000` and `0xB6000`, all with bit 30. They are below 2 MiB, and the main CPU has no RAM there. Thus this channel uses the addresses of the Media Engine for the buffers. `inferred` from a run

- [Channel 2](dma.md#channel-2) also uses these addresses, but it has a bus bit in its control value. This channel has no such bit that we know. For the copy channel, we have no evidence of an access to the local RAM.
- The driver changes only the upper bits of an address, [as for the copy channel](dma.md#addresses). `inferred` from `0x8807CE40` to `0x8807CF20`
- The first and the second buffer of each pair have a distance of `0x80000`. The Media Engine gives only one address for each pair. Thus 4 and 5 are a pair, as 0 and 1 are, which agrees with the driver and not with JPCSP. `inferred` from the same run
- The output has an address of the main CPU.

#### Emulation of the color conversion

The module is `crates/psp-core/src/color_conversion.rs`.

- A start converts the complete picture immediately, and then gives the interrupt. This is a `guess`.
- The result is rounded to the nearest number, and limited to 0 to 255. This is a `guess`.
- A format with less than 8 bits for each color uses the upper bits. This is a `guess`. The transparency is 0. `documented` [6]
- The registers are 0 after power-on, which is a `guess`.
- A start is a fault for a picture in 6 buffers, a second output, the unknown bits of the mode, a size of 0, or bit 8 of the levels equal to 0.
- The buffers can be in the local RAM of the Media Engine or in the main RAM, as for channel 2. All other addresses are faults. That the main RAM is possible is a `guess`.
- No decoder writes the buffers now. Only tests with invented pictures used the conversion. One of them had 480 x 272 pixels and the addresses of the driver.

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
| `0x1E740008` | Copy of the count | R | The count in the 4th line of the last vertical blank. See [Count of the lines](#count-of-the-lines) | `inferred` from [4] |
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

The sources disagree about the Y porches. The totals are the same, so the rate is also the same. The driver of 6.61 also sets a back porch of 2 and a front porch of 10. `inferred` from our run

The emulator uses the porches of [2] and [3] as the [timing after a reset](#timing-after-a-reset).

The pixel clock is 9 MHz. `documented` [2] Thus the LCD shows 9,000,000 / (525 × 286) = 59.94 pictures each second. `inferred` from these values

### Timing after a reset

The timing registers `0x1E140010` to `0x1E14002C` have values after a reset of the main chip, before a program writes them. `inferred` from runs of 1.50, 2.71, 3.52 and 6.61:

- In a cold start with a real boot ROM and the IPL of the firmware, no code writes a register of the controller before the driver reads the timing. This is the same in the four versions. This is the path in our emulator. We did not measure it on a console.
- The driver of 6.61 keeps these values. The display driver divides by the total number of lines when it prepares a sleep, at `0x88100610` in the RAM. If the timing is 0, the number of lines is 0. The CPU then stops at the `break` at `0x8810063C`, and the console does not sleep.

The drivers of [2] and [3] also read the timing at their start, and compare it with their own table. `documented` [2], [3] No source gives the values.

The values are a `guess`. The emulator uses the values that the driver of 6.61 writes later: 41, 2, 2, 480 for X and 2, 2, 10, 272 for Y. The driver of 1.50 writes 10, 2, 2, 272 for Y. The total is 286 lines in the two sequences.

All drivers in the next table start the controller first and write the timing later. With the start timing, our raster moves in this time. The table gives its position at the first write of the timing. `inferred` from the drivers in the emulator

| Firmware | Line | Lines after the start of the controller |
|---|---|---|
| 1.50 | 52 | 910 |
| 2.71 | 67 | 1211 |
| 3.52 | 17 | 1161 |

Thus the start timing changes the phase of the vertical blank in these versions. If the timing is 0 at the start, the raster stands still until the write. That a real raster moves from the start of the controller is a `guess`.

A trial compared the menu with and without this movement, at 8 places in one frame. In 2.71, the picture was different only at the place between the two vertical blanks. In 3.52, no place was between them, and all pictures were the same. Thus these two versions probably show the same picture after the same number of vertical blanks. In 1.50, the pictures came in the same sequence, but one picture later. We do not know the reason. `inferred` from these runs

### Raster

The controller sends the picture, the front porch, the sync and the back porch, in this sequence. This is the usual sequence of an LCD. The next section shows that the sequence of the lines agrees with [4]. The driver of [5] has functions that read the X and Y positions. We did not find which pixel has position 0. Our `guess` is the first pixel of the picture.

### Count of the lines

`display.prx` calculates the number of the current line from the display timer. `inferred` from [4]

1. It subtracts the copy of the count from the count.
2. It subtracts 1 and adds 4.
3. If the result is 286 or more, it subtracts 286. The number comes from the LCD driver.

The result is 0 in the first line after the picture. The driver compares it with 14, the number of lines without a picture, to find if there is a vertical blank.

Thus the hardware copies the count in the 4th line after the picture. With the porches of [5], this is the last line of the sync. But the driver of 6.61 also adds 4, and its sync is in the lines 10 and 11. Thus the copy does not depend on the porches. `inferred` from `display.prx` of 6.61, at `0x88112568` in the RAM. We do not know which signal makes the copy.

This line is important for a new picture format. In the interrupt of the vertical blank, 6.61 subtracts the number of the line from the first line of the sync. If the result is less than 2, it does not change the format, and it tries again in the next picture. `inferred` from `0x881111A0` and `0x881128E4` in the RAM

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
- A saved state from before the copy moved to the 4th line gets the correct copy when it loads.
- The display timer always counts the lines, also while its clock is off or different. The driver writes the count again when it continues.
- The status of the display timer is always 0, because a write is complete immediately.
- For the display timer, a value that the driver of [4] does not write is a fault. The count accepts all values.
- The timing registers have the [values after a reset](#timing-after-a-reset) at the start, after a sleep and after a reset by syscon. The first read of one of them gives a warning, if the guest did not write the timing before. The other registers are 0 at the start. The values are a `guess`.
- A saved state from before this change keeps its timing, and gives no warning.

## Open questions

- **When does a new framebuffer address have an effect?** Change the address in the middle of a picture on a console.
- **Does interrupt 30 need the display timer?** Stop the timer, and read the interrupt flags after 20 milliseconds.
- **In which line does interrupt 30 start?** Read the Y position in the interrupt handler.
- **Which pixel has the X and Y position 0?** Read the two positions and the display timer many times.
- **Which Y porches are correct?** Read `0x1E140020` and `0x1E140028` on each firmware version.
- **Which timing does the controller have after a reset?** Read `0x1E140010` to `0x1E14002C` in a program that starts before the LCD driver, for example in our own IPL, before the first write to the controller. Do this after a power-on and after a sleep.
- **When does the raster start to move?** After a reset, set bits 0 and 1 of `0x1E140000` before a write of the timing. Then read the Y position many times.
- **When does the display timer copy the count?** Read `0x1E740008`, the count and the Y position many times. Then set the front porch to 10 and the back porch to 2, and do it again.
- **What do the bits of `0x1E740000` and the register `0x1E740024` do?** Clear one bit at a time, and read the count.
- **What does configuration bit 1 do?** Clear it on a console.
- **Which halves and lines are in the color buffers 4 to 7?** Convert a picture on a console that has a different color in each block.
- **How does the color conversion round a number?** Convert all values of the brightness on a console with the matrix of the driver.
- **What are bits 1 and 2 of `0x1C800140`, and what goes to the second output?** Change one of them on a console, and compare the results.

## Sources

1. [PSPTEK](https://uofw.github.io/upspd/docs/hardware/PSPTEK.htm), "LCDC I/O Registers" and "PSP Interrupt Management Controller"
2. iplsdk, [`src`](https://github.com/DaveeFTW/iplsdk/tree/ca02f07c4e068fff84d3336d63d2db7b220e4bd5/src): `dmacplus`, `lcdc` and `display`
3. uOFW, [`src/kd/lowio/lcdc.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/lowio/lcdc.c)
4. The module `display.prx` of firmware 1.50
5. The module `lcdc.prx` of firmware 1.50
6. JPCSP, [`MMIOHandlerDmacplus.java`](https://github.com/jpcsp/jpcsp/blob/00ac4d6daedd89c0492093ae83fb0d3d819af414/src/jpcsp/memory/mmio/MMIOHandlerDmacplus.java#L271-L345) and [`sceMpegbase.java`](https://github.com/jpcsp/jpcsp/blob/00ac4d6daedd89c0492093ae83fb0d3d819af414/src/jpcsp/HLE/modules/sceMpegbase.java)
