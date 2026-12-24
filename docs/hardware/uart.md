# Debug UART

## Summary

The CPU chip has some serial ports (UART). The firmware sends its debug text to the port at `0x1E4C0000`. PSPTEK calls it UART 4. We did not verify these facts on our console.

## Registers

All addresses are physical. The port has the register layout of the ARM PL011. `documented` [2]

| Address | Name | Access | Function | Evidence |
|---|---|---|---|---|
| `0x1E4C0000` | Data | R/W | A write sends one byte. A read takes a received byte | `documented` [1] |
| `0x1E4C0018` | Status | R | Bit 4: the receive queue is empty. Bit 5: the transmit queue is full. Bit 7: the transmit queue is empty | `documented` [1] [2] |
| `0x1E4C0024` | Divisor | R/W | The upper part of the speed divisor | `documented` [1] |
| `0x1E4C0028` | Divisor fraction | R/W | The lower 6 bits of the speed divisor | `documented` [1] |
| `0x1E4C002C` | Line control | R/W | Bits 5 and 6 select the number of data bits. Bit 4 switches the queues on | `documented` [2] |
| `0x1E4C0030` | Control | R/W | Bit 0 switches the port on, bit 8 the transmitter and bit 9 the receiver | `documented` [2] |
| `0x1E4C0034` | Queue levels | R/W | The levels that make an interrupt | `documented` [2] |
| `0x1E4C0038` | Interrupt enable | R/W | One bit for each cause | `documented` [2] |
| `0x1E4C0044` | Interrupt clear | W | One bit for each cause | `documented` [2] |

The 1.50 IPL selects 9600 bits each second. It writes `0x9C` and `0x30` to the divisor registers. `inferred` from [3] The calculation of iplsdk gives `0x9C` and `0x10` for this speed. `documented` [2] We do not know why the lower parts are different. The effect is small.

## Emulation

The module is `crates/psp-core/src/debug_uart.rs`.

- Each byte goes out immediately. The speed has no effect.
- The machine collects the text, and the program shows it after the run.
- No data comes in. A read of the data register is a fault.
- Interrupts are not emulated. A 1 in the interrupt enable register is a fault.
- A read of the interrupt clear register gives 0. The 1.50 IPL reads it. This is a `guess`.
- All registers are 0 at the start. This is a `guess`.

## Open questions

- **What does the interrupt clear register read?** Read it on a console.
- **Does a retail console have this signal on its board?** Find the pin and connect a serial adapter.

## Sources

1. [PSPTEK](https://uofw.github.io/upspd/docs/hardware/PSPTEK.htm), "PSP UART Ports"
2. iplsdk, [`src/uart`](https://github.com/DaveeFTW/iplsdk/tree/ca02f07c4e068fff84d3336d63d2db7b220e4bd5/src/uart). It uses the names of the ARM PL011
3. The 1.50 IPL, part 3. See [ipl-1.50.md](ipl-1.50.md#start-of-part-3)
