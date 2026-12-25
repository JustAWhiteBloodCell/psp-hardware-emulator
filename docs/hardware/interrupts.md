# Interrupt controller

## Summary

Each device of the PSP has one or more interrupt lines. The interrupt controller joins them into one signal for the main CPU. The registers start at `0x1C300000`.

We did not verify these facts on our console.

## Registers

The registers have two banks of 32 interrupts, and a small third bank. Bit N of the first bank is interrupt N. Bit N of the second bank is interrupt 32 + N.

| Address | Name | Access | Function | Evidence |
|---|---|---|---|---|
| `0x1C300000`, `0x1C300010` | Active | R/W | The interrupts that occur and that the mask permits. See [Held interrupts](#held-interrupts) for a write | `inferred` from [2] and [3] |
| `0x1C300004`, `0x1C300014` | Flags | R | The interrupts that occur, with no effect of the mask | `documented` [1] and `inferred` from [3] |
| `0x1C300008`, `0x1C300018` | Mask | R/W | 1 permits the interrupt | `documented` [1] and `inferred` from [3] |
| `0x1C300020`, `0x1C300024`, `0x1C300028` | Third bank | R/W | Active, flags and mask for four interrupts. See [Third bank](#third-bank) | `documented` [1] and `inferred` from [4] |

## Behavior

### Interrupts 0 to 3

These four bits are groups: all UARTs, all SPI ports, all peripheral timers and all USB interrupts. `documented` [1] The kernel always sets their mask bits. When it reads the active interrupts, it ignores these bits. `inferred` from [3] Our `guess` is that they show the interrupts of the second bank.

### Held interrupts

Most interrupts are active only while the device keeps its line active. A program clears the cause in the device.

Interrupts 30 (vertical blank) and 31 (system registers) are different. Before the kernel calls a handler, it writes a 1 to the bit of that interrupt in `0x1C300000`. It does this only for 30 and 31. `inferred` from [3] Thus the controller holds these two, and the write clears them. We think that the start of the signal sets the bit again. This is a `guess`.

### Third bank

The bits 0 to 3 are the interrupts 38, 39, 46 and 47. PSPTEK is not sure of this. `documented` [1] The kernel of 6.61 uses the same numbers: it puts these four bits in the place of the bits 6, 7, 14 and 15 of the second bank when it reads the active interrupts, the flags and the mask. `inferred` from [4]

The mask is separate from the mask of the second bank. The kernel always writes 0 to the four bits of the second bank, and in one function it does this after the write to the third bank. With one common mask, this would forbid the four interrupts again. `inferred` from [4]

We do not know which devices use these interrupts.

## Emulation

The module is `crates/psp-core/src/interrupt_controller.rs`.

- After each step, the machine gives the lines of all devices to the controller. It then gives `is_active` to the CPU.
- The bits 0 to 3 are always 0.
- A write of a different bit to an active register is a fault.
- The kernel of 1.50 does not use the third bank. `inferred` from [3] No device that we emulate uses its four interrupts. The flags of the second bank also show them, which is a `guess`.
- A mask of the third bank with more than four bits is a fault.
- All registers are 0 at the start. This is a `guess`.

## Open questions

- **What do the bits 0 to 3 show?** Enable one UART interrupt on a console, and read the active register.
- **Does the start or the level of the signal set a held interrupt?** Clear interrupt 30 during the vertical blank, and read the flags again.
- **Do the four interrupts of the third bank also show in the second bank?** Find a device that uses one of them, and read the two flag registers on a console.

## Sources

1. [PSPTEK](https://uofw.github.io/upspd/docs/hardware/PSPTEK.htm), "PSP Interrupt Management Controller"
2. uOFW, [`src/kd/interruptman/start.S`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/interruptman/start.S)
3. The module `interruptman.prx` of firmware 1.50
4. The module `interruptman.prx` of firmware 6.61
