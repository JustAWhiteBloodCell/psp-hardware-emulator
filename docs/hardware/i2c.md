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

Our `guess` is that the chip is a Wolfson WM8750, or a chip with the same registers. We did not compare the values with its data sheet.

## Emulation

The modules are `crates/psp-core/src/i2c.rs`, `crates/psp-core/src/clock_generator.rs` and `crates/psp-core/src/audio_codec.rs`.

- Each transfer ends immediately, and the port is never busy.
- The answer of the clock generator has zeros after its three registers. This is a `guess`.
- The values of the clock registers come from the machine. It uses 8 for the revision, and 0 for the two others. This is a `guess`. We found no source for the revision of a board.
- After a command byte of `0x80` + N, a read gives only register N. A read of more than 1 byte is then a fault. A write to a register does not change the selection. This is a `guess`.
- A write changes the clock control or the spread spectrum. The new values have no effect on other devices.
- A write to the revision, or to a register that is not in the table, is a fault.
- A write to the audio codec has no effect, because we make no sound yet. Thus the volume has no effect. A register after 42 is a fault.
- The device does not need the enable register for a transfer.
- These are faults: a different chip address, a different command of the port or of the clock generator, an incorrect length, and a read of an empty queue.

## Open questions

- **What does the clock generator answer on our console?** Do the read sequence of the IPL.
- **What occurs if no chip has the address?** Send an address that no chip uses, and read the status.
- **Which chip is the audio codec?** Read the text on the chip of a PSP-1001.

## Sources

1. The 1.50 IPL, part 2. See [ipl-1.50.md](ipl-1.50.md)
2. The 1.00 module `i2c.prx`
3. [PSPTEK](https://uofw.github.io/upspd/docs/hardware/PSPTEK.htm), "PSP Interrupt Management Controller"
4. uOFW, [`src/kd/clockgen/clockgen.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/clockgen/clockgen.c)
5. The 2.50 IPL, part 2, function at `0x04008500`
