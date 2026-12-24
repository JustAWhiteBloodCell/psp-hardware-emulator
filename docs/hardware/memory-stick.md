# Memory Stick

## Summary

The Memory Stick controller starts at `0x1D200000`. Its registers have 16 bits, but `0x1D200040` has 32 bits. The system registers tell if there is a stick. This page tells what the driver uses when there is no stick. We did not verify these facts on our console.

All facts on this page are `inferred` from `mscm.prx` and `sysreg.prx` of 1.50, if the text gives no other label.

## Registers

All addresses are physical. The names are a `guess`, but the reset bits are `inferred`.

| Address | Name | Known bits |
|---|---|---|
| `0x1D200000` | Transfer | The driver sets bit 0 after it writes `0x1D200002`. The bit is 1 while a transfer runs. The driver also sets bit 3 and reads bit 2, and we do not know their functions. The start does not use the register |
| `0x1D200002` | Unknown | Write only in the driver. The start does not use it |
| `0x1D200004` | Status and setup | Bit 0 is a reset. The start then sets bits 2, 3, 4, 6 and 9 |
| `0x1D200020` | Unknown | Write only in the driver. The start does not use it |
| `0x1D200038` | Result | Read only in the driver. Bit 8 gives the error `0x80220089`, and bit 9 gives `0x80220088`. The driver waits for bits 12 and 5 before it sends a command. It also reads bits 13 and 14 |
| `0x1D20003C` | Control | Bits 0 to 2 are one field, and the start writes 7. Bit 13 is 1 after the start. Bit 15 is a reset. The driver also changes bits 4, 11 and 14 after the start |
| `0x1D200040` | Request | 32 bits, write only in the driver. See [Restart](#restart) |

## Behavior

### Connection

The system registers have the state of the stick. See [sysreg.md](sysreg.md#memory-stick-connection).

### Start

1. The driver clears the changes of the stick in `0x1C100080`.
2. It sets bit 0 of `0x1C100074`.
3. It sets bit 15 of the control register and waits until the bit is 0. Then it writes 7 to bits 0 to 2 and sets bit 13.
4. It sets bit 0 of the register at `0x04` and waits until the bit is 0. Then it sets the bits of `0x025C`.
5. It reads the state of the stick.

Each wait has a time limit. If the bit stays 1, the driver returns the error `0x80220087`.

### Restart

The VSH can start the system again. For example, it does this after it repairs the settings. `mscm` then stops the controller. The function starts at `0x0ADC`, and it does not examine if there is a stick:

1. It stops its DMA operations, if there are any.
2. It reads bit 0 of `0x1D200000`. If no transfer runs, it reads bit 8 of `0x1D200038` for an error. It ignores the result.
3. It writes 0 to `0x1D200040` with 32 bits. Before a transfer, the driver writes `0x00010000` and one more bit there.
4. It resets the interface through the [system registers](sysreg.md), sets its two [connection bits](sysreg.md#memory-stick-connection), and stops its clocks. If syscon tells that the stick has power, it stops the power.

## Emulation

The module is `crates/psp-core/src/memory_stick.rs`.

- There is no stick, so the state in the system registers is always 0.
- A reset is complete immediately, and makes its register 0. This is a `guess`.
- The two registers only keep the known bits of the start. No other part of the emulator uses these values.
- Each register is 0 at the start of the machine. This is a `guess`.
- No transfer can start, so `0x1D200000` and `0x1D200038` are always 0. For bits 5 and 12 of `0x1D200038`, this is a `guess`: a console with no stick possibly has different values. A driver that waits for them gets its time limit.
- A write to these two registers is a fault. `0x1D200040` accepts only 0.
- An unknown register, an unknown bit or an access that does not have the width of its register is a fault.
- The controller gives no interrupt. The driver uses interrupt 7. See [kernel-start-1.50.md](kernel-start-1.50.md).

A stick needs the commands of the controller, its transfers and a source of data. These parts do not exist yet.

## Open questions

- **What is `0x1D200038` with no stick?** Read it on a console after the start, with and without a stick.
- **What does a reset do to the other bits?** Read `0x1D200004` and `0x1D20003C` on a console, before and after each reset.
- **How long is a reset?** Measure the time on a console until the bit is 0.
