# UART

## Summary

The CPU chip has some serial ports (UART). This page describes two of them. We did not verify these facts on our console.

| Start address | Use | Interrupt | Evidence |
|---|---|---|---|
| `0x1E4C0000` | The firmware sends its debug text to this port. PSPTEK calls it UART 4 | | `documented` [1] |
| `0x1E500000` | The remote control in the headphone cable | 36 | `inferred` from `hpremote.prx` of 1.50 |

## Registers

All addresses are physical. Each port has the register layout of the ARM PL011. `documented` [2] for the debug port, and `inferred` from `hpremote.prx` of 1.50 for the remote control. The table gives the addresses of the debug port.

| Address | Name | Access | Function | Evidence |
|---|---|---|---|---|
| `0x1E4C0000` | Data | R/W | A write sends one byte. A read takes a received byte | `documented` [1] |
| `0x1E4C0004` | Receive errors | R/W | `hpremote.prx` reads it and writes the value back. In the PL011, a write clears the errors | `inferred` from `hpremote.prx` of 1.50 |
| `0x1E4C0018` | Status | R | Bit 4: the receive queue is empty. Bit 5: the transmit queue is full. Bit 7: the transmit queue is empty | `documented` [1] [2] |
| `0x1E4C0024` | Divisor | R/W | The upper part of the speed divisor | `documented` [1] |
| `0x1E4C0028` | Divisor fraction | R/W | The lower 6 bits of the speed divisor | `documented` [1] |
| `0x1E4C002C` | Line control | R/W | Bits 5 and 6 select the number of data bits. Bit 4 switches the queues on | `documented` [2] |
| `0x1E4C0030` | Control | R/W | Bit 0 switches the port on, bit 8 the transmitter and bit 9 the receiver | `documented` [2] |
| `0x1E4C0034` | Queue levels | R/W | The levels that make an interrupt | `documented` [2] |
| `0x1E4C0038` | Interrupt enable | R/W | One bit for each cause | `documented` [2] |
| `0x1E4C0044` | Interrupt clear | W | One bit for each cause | `documented` [2] |

The 1.50 IPL selects 9600 bits each second. It writes `0x9C` and `0x30` to the divisor registers. `inferred` from [3] The calculation of iplsdk gives `0x9C` and `0x10` for this speed. `documented` [2] We do not know why the lower parts are different. The effect is small.

### Remote control

`hpremote.prx` of 1.50 does these steps in its start function. `inferred` from the module

1. It writes `0x300` to Control, so the port is off.
2. It writes `0x138` and `0x20` to the divisor registers. These are the values for 4800 bits each second, if the clock is the same as that of the debug port.
3. It writes `0x70` to Line control, 0 to Queue levels and `0x10` to Interrupt enable. Bit 4 is the interrupt for received data.
4. It reads Receive errors and writes the value back.
5. It writes `0x301` to Control.

## Emulation

The module is `crates/psp-core/src/uart.rs`.

- Each byte goes out immediately. The speed has no effect.
- The machine collects the debug text, and the program shows it after the run.
- No remote control is connected. The bytes to it have no effect.
- No data comes in. A read of the data register is a fault.
- A program can enable the interrupt for received data. It is never active, because no data comes in. Each other bit in the interrupt enable register is a fault.
- A read of the interrupt clear register gives 0. The 1.50 IPL reads it. This is a `guess`.
- All registers are 0 at the start. This is a `guess`.

## Open questions

- **What does the interrupt clear register read?** Read it on a console.
- **Does a retail console have this signal on its board?** Find the pin and connect a serial adapter.

## Sources

1. [PSPTEK](https://uofw.github.io/upspd/docs/hardware/PSPTEK.htm), "PSP UART Ports"
2. iplsdk, [`src/uart`](https://github.com/DaveeFTW/iplsdk/tree/ca02f07c4e068fff84d3336d63d2db7b220e4bd5/src/uart). It uses the names of the ARM PL011
3. The 1.50 IPL, part 3. See [ipl-1.50.md](ipl-1.50.md#start-of-part-3)
