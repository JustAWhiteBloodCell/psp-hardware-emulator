# USB

## Summary

The PSP has a USB controller that makes the console a device of a computer. The 1.50 menu uses it for the entry "USB Connection". The emulator has no cable and no controller yet, so the menu waits for the cable.

All facts on this page are `inferred` from `usb.prx` and `sysreg.prx` of 1.50, if there is no other label.

## Registers

The registers of the controller start at `0x1D800000`. The driver uses offsets from `0x00` to `0x504`. We do not describe them here, because the driver does not use them before a cable is connected.

### Connection

`0x1C100080` of the [system registers](sysreg.md) shows the connection:

| Bit | Function | Interrupt line |
|---|---|---|
| 0 | 1 if a cable is connected | |
| 1 | A cable was connected | 58 |
| 2 | A cable was disconnected | 59 |
| 3 | The computer is ready for the console | 57 |
| 4 | The computer continues after a pause | 56 |

The names of the interrupt lines are in the error messages of the driver: `USBCON`, `USBDIS`, `USBREADY` and `USBRESUME`. Line 26 is the interrupt of the controller. The text for bits 3 and 4 is a `guess` from these names.

The driver clears one change: it writes 1 to its bit and 0 to all other bits.

## Behavior

### Start of the driver

1. The driver clears the changes in `0x1C100080`.
2. It sets bit 17 of `0x1C000050`. We do not know the function of this bit.
3. It sets the USB bit of the [I/O enable](sysreg.md#io-enable) register.
4. It clears the changes again, and reads the cable bit.
5. It switches the interrupt lines 58 and 59 on, and waits.

When the menu activates the driver, the driver also sets bits 4 and 7 of `0x1C100054`, which is a register of [device clocks](sysreg.md#device-clock). It gives the number 9 to a function of `sysreg.prx`, which sets the bits of this number in bits 4 to 7.

When the user goes back in the menu, the driver clears the I/O enable bit and the two clock bits. We saw these steps in the emulator.

## What we do not emulate

- **No cable is connected.** `0x1C100080` has no USB bit and gives no interrupt. This is correct for a console with no cable.
- **The controller.** An access to `0x1D800000` stops the machine.
- Bit 17 of `0x1C000050` and bits 4 and 7 of `0x1C100054` keep their values and have no effect.

To connect a cable, the emulator needs the controller, its DMA and a program that has the function of the computer.

## Open questions

- **What does bit 17 of `0x1C000050` do?** See [memory-protection.md](memory-protection.md#open-questions).
- **What are bits 4 to 7 of `0x1C100054`?** Clear each one on a console while the console is connected, and look for a change.
- **What do bits 3 and 4 of `0x1C100080` show?** Record the register on a console during a connection, a pause and a removal.

## Sources

There are no outside sources.

1. `usb.prx` of 1.50: the registers, the interrupts and the names in its error messages
2. `sysreg.prx` of 1.50: the bits in the system registers
3. Runs of the firmware 1.50 in the emulator: what the menu does without a cable
