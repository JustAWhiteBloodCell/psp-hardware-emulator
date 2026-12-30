# I2C port, clock generator and audio codec

## Summary

The CPU uses this port to talk to small chips on the board. The 1.50 IPL uses only the clock generator. The kernel also uses the audio codec. The registers start at `0x1E200000`. We did not verify these facts on our console.

## Registers

All addresses are physical. All functions are `inferred` from [1] and [2], if the table does not give a different label. No source gives official names.

| Address | Name | Access | Function |
|---|---|---|---|
| `0x1E200000` | Status | R | Bit 5 shows an error in the transfer |
| `0x1E200004` | Command | R/W | `0x85` and `0x87` send the queue. `0x8A` receives data. A program uses `0x85` if a read follows, and `0x87` if not. Thus bit 1 is possibly the stop signal, which is a `guess` |
| `0x1E200008` | Length | R/W | The number of bytes, minus 1. An address byte is included in this number |
| `0x1E20000C` | Data | R/W | A write puts one byte in the transmit queue. A read takes one byte from the receive queue |
| `0x1E200010`, `0x1E200014` | Speed | R/W | The IPL writes 4 in each one. `guess`: the times of the clock signal |
| `0x1E20001C` | Enable | R/W | 1 at the start of a transfer, and 0 at its end |
| `0x1E200028` | Interrupt state | R/W | Bit 0 shows the end of a command. A write of 1 clears it |
| `0x1E20002C` | Interrupt enable | R/W | The IPL writes 1. The function is a `guess` |

The IPL waits until bit 15 is 0 after most accesses. Thus bit 15 probably shows a busy port.

I2C uses interrupt 12. `documented` [3]

## Behavior

To read a chip, the IPL does these steps. `inferred` from [1]

1. It sends the write address and one command byte.
2. It sends the read address, with no data.
3. It receives 16 bytes.

After each step, it waits for bit 0 of the interrupt state and clears it.

## Clock generator

The chip is a CY27040. Its write address is `0xD2`, and its read address is `0xD3`. `documented` [4]

| Register | Function |
|---|---|
| 0 | The revision |
| 1 | The clock control. Bit 0 selects the audio frequency, bit 3 is the clock of the UMD reader, and bit 4 is the audio clock |
| 2 | The spread spectrum |

The command byte 0 selects all registers. The answer starts with the number of registers. A command byte of `0x80` or more selects one register. `documented` [4] The IPL of 2.50 reads each of the three registers in this way. It receives 1 byte, and uses it as the value of the register. `inferred` from [5] To write to register N, the program sends the write address, the command byte `0x80` + N and the value. `inferred` from [1]

The low 4 bits of the revision select the values for the spread spectrum. The 1.50 IPL and `clockgen.prx` of 1.00 and 1.50 accept only 8 and 4. For all other revisions, they return an error. `inferred` The uOFW driver also accepts 3, 7, 9, 10 and 15. `documented` [4]

If leaf 5 of the ID storage is correct, the IPL sets the spread spectrum. If this returns an error, the IPL stays in an endless loop at `0x04000860`. `inferred` from [1]

## Audio codec

The write address is `0x34`. `codec.prx` 1.50 sends two data bytes to it: `inferred`

| Byte | Contents |
|---|---|
| 0 | Bits 1 to 7 are the register, and bit 0 is bit 8 of the value |
| 1 | Bits 0 to 7 of the value |

Each register has 9 bits. The driver uses registers 0 to 42. It writes 1 to register 15 first, which is probably a reset, and then it writes the registers that have a start value. It never reads the chip. It keeps a copy of all values in memory.

The chip is a Wolfson WM8750L, or a chip with the same registers. `inferred`: `codec.prx` 1.50 uses the address, the form of a write, the reset register and the last register of the data sheet [6].

### Registers for the sound

All facts in this table are `documented` [6]. "Start" is the value after a reset.

| Register | Start | Contents |
|---|---|---|
| 5 | `0x008` | Bit 3 makes the sound silent (soft mute) |
| 15 | | Each write resets all registers |
| 26 | `0x000` | The switches. Bits 8 and 7 are the left and right converter, 6 and 5 are output 1, and 4 and 3 are output 2 |
| 34, 37 | `0x050` | Bit 8 connects the converter to the mixer of its side: 34 is left, and 37 is right |
| 2, 3 | `0x079` | The volume of output 1, left and right |
| 40, 41 | `0x079` | The volume of output 2, left and right |

A volume has these bits:

| Bits | Contents |
|---|---|
| 0 to 6 | The level. `0x7F` is +6 dB, `0x79` is 0 dB, and `0x30` is -67 dB. A level below `0x30` is silent |
| 7 | The change waits until the signal is zero |
| 8 | 1 changes the left and the right level together. With 0, the chip only keeps the value until a write to one of the two sides has 1 |

We use 1 dB for each step. This is a `guess`, because the data sheet does not give the step. The two highest values in the table agree with 1 dB. The lowest one does not: with 1 dB, `0x30` is -73 dB. To examine this, play one tone on a console and measure the output at each level.

Output 1 is probably the headphones, and output 2 the speakers. This is a `guess`: the data sheet tells that output 2 can drive a speaker, and the start of 1.50 uses only output 2. To examine this, connect headphones to a console and read the writes.

### Volume buttons and sound button

We recorded the writes of 1.50 in the emulator. All facts are `inferred` from these runs.

- The start sets output 2 to the level `0x6E`, and switches on the two converters and output 2.
- One step of the volume writes the four volumes. The left side has bit 8 = 0, and the right side has 1.
- Output 2 has 30 levels, from `0x5B` to `0x78`. Below them, the level is 0.
- A press of the sound button for approximately one second writes the level 0. The next short press writes the old level.
- A new start of the kernel first switches off all outputs.

### Start in 6.61

The driver `codec_01g.prx` of 6.61 switches on output 1 at its start, before it knows which output it needs. The emulator then gives the warning "ignored the start of a different output: 0x60". The sound of 6.61 does not need this step. All facts are `inferred` from `codec_01g.prx` and from a run of 6.61, if a line has no other label.

1. After the reset, the driver writes the values of a table in its data. The value for register 26 is `0x060`. This switches on the two sides of output 1, but no converter, so output 1 has no signal. It is a `guess` that this prepares the output, to prevent a noise in the headphones.
2. Then `impose_01g.prx` selects the outputs with one function of the driver. It has one argument for output 1 and one for output 2. The function writes `0x1E0` for output 1 and `0x19A` for output 2. The two values contain the two converters. `documented` for the bits in the function `sceCodecOutputEnable` of [7]

In the run, the chip had `0x19A` in register 26 during the start logo and at the first page of the settings. Thus output 2 was on, with the level `0x6E` as in 1.50. The value also has bit 1, which the [table](#registers-for-the-sound) does not have. The emulator ignores this bit without a warning.

### Registers after 42

The register map of the data sheet ends at register 42. `documented` [6] But some drivers know 56 registers, 0 to 55. All facts here are `inferred` from the drivers and from runs with a PSP-1001 image, if a line has no other label.

- The driver of 2.71 and the driver of 3.52 keep a copy of 56 values. At a cold start, they write only the values that have no mark, and none of these registers has such a value.
- After a sleep, the marks are absent. The driver then writes the reset and all 56 registers, also on a PSP-1001. These firmware versions operate on that console, so the chip accepts these writes.
- The driver uses registers 47 and 49 only if the version of the board is more than `0x4FFFFF`. Thus registers 43 to 55 are probably for the chip of a newer board. This is a `guess`.
- `codec_01g.prx` of 6.61 knows only 43 registers.

It is a `guess` that these writes have no effect on the chip of the PSP-1001. To examine this, write one of these registers on a console while it plays a tone, and measure the output.

## Emulation

The modules are `crates/psp-core/src/i2c.rs`, `crates/psp-core/src/clock_generator.rs` and `crates/psp-core/src/audio_codec.rs`.

- Each transfer ends immediately, and the port is never busy.
- The answer of the clock generator has zeros after its three registers. This is a `guess`.
- The values of the clock registers come from the machine. It uses 8 for the revision, and 0 for the two others. This is a `guess`. We found no source for the revision of a board.
- After a command byte of `0x80` + N, a read gives only register N. A read of more than 1 byte is then a fault. A write to a register does not change the selection. This is a `guess`.
- A write changes the clock control or the spread spectrum. The new values have no effect on other devices.
- A write to the revision, or to a register that is not in the table, is a fault.
- `Machine::sound_levels` gives the level of each side of output 2, or nothing if the side is silent. The [host](audio.md#sound-for-the-host) uses the levels.
- The audio codec changes a level immediately. It does not wait for a zero of the signal.
- Output 1 makes no sound.
- A setting that changes the sound of output 2 in a different way gives a warning. Examples are bass, treble, the digital volume and more signals in a mixer.
- A write to the registers 43 to 55 has no effect and gives one warning. See [Registers after 42](#registers-after-42). The emulator does not keep the value, because no program can read the chip.
- A register after 55 is a fault. The other registers of the audio codec have no effect.
- The device does not need the enable register for a transfer.
- These are faults: a different chip address, a different command of the port or of the clock generator, an incorrect length, and a read of an empty queue.

## Open questions

- **What does the clock generator answer on our console?** Do the read sequence of the IPL.
- **What occurs if no chip has the address?** Send an address that no chip uses, and read the status.
- **Which chip is the audio codec?** Read the text on the chip of a PSP-1001.
- **Which output has the speakers, and what is one step of the volume?** See [Registers for the sound](#registers-for-the-sound).

## Sources

1. The 1.50 IPL, part 2. See [ipl-1.50.md](ipl-1.50.md)
2. The 1.00 module `i2c.prx`
3. [PSPTEK](https://uofw.github.io/upspd/docs/hardware/PSPTEK.htm), "PSP Interrupt Management Controller"
4. uOFW, [`src/kd/clockgen/clockgen.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/clockgen/clockgen.c)
5. The 2.50 IPL, part 2, function at `0x04008500`
6. Wolfson, [WM8750L data sheet](https://dtsheet.com/doc/1791637/wolfson-wm8750l), Rev 4.2, August 2005: "Analogue outputs", "Power management" and "Register map"
7. uOFW, [`src/kd/codec/codec.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/codec/codec.c)
