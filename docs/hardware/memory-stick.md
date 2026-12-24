# Memory Stick

## Summary

The Memory Stick controller starts at `0x1D200000`. Its registers have 16 bits. The system registers tell if there is a stick. This page tells what the driver uses when there is no stick. We did not verify these facts on our console.

All facts on this page are `inferred` from `mscm.prx` and `sysreg.prx` of 1.50, if the text gives no other label.

## Registers

All addresses are physical. The names are a `guess`, but the reset bits are `inferred`.

| Address | Name | Known bits |
|---|---|---|
| `0x1D200000` | Unknown | The driver sets bits 0 and 3. The start does not use the register |
| `0x1D200002` | Unknown | Write only in the driver. The start does not use it |
| `0x1D200004` | Status and setup | Bit 0 is a reset. The start then sets bits 2, 3, 4, 6 and 9 |
| `0x1D200020` | Unknown | Write only in the driver. The start does not use it |
| `0x1D20003C` | Control | Bits 0 to 2 are one field, and the start writes 7. Bit 13 is 1 after the start. Bit 15 is a reset. The driver also changes bits 4, 11 and 14 after the start |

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

## Emulation

The module is `crates/psp-core/src/memory_stick.rs`.

- There is no stick, so the state in the system registers is always 0.
- A reset is complete immediately, and makes its register 0. This is a `guess`.
- The two registers only keep the known bits of the start. No other part of the emulator uses these values.
- Each register is 0 at the start of the machine. This is a `guess`.
- An unknown register, an unknown bit or an access that does not have 16 bits is a fault.
- The controller gives no interrupt. The driver uses interrupt 7. See [kernel-start-1.50.md](kernel-start-1.50.md).

A stick needs the commands of the controller, its transfers and a source of data. These parts do not exist yet.

## Open questions

- **What does a reset do to the other bits?** Read `0x1D200004` and `0x1D20003C` on a console, before and after each reset.
- **How long is a reset?** Measure the time on a console until the bit is 0.
