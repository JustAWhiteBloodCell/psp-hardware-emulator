# Wake-up of the 1.50 kernel

After a [sleep](syscon.md#sleep), the CPU starts at the boot ROM, and the boot ROM starts the IPL. The IPL must then continue the kernel, which is still in the main RAM. This page tells what the kernel leaves for the IPL, and what it expects from it.

All facts are `inferred` from the kernel modules of 1.50, if they have no other label. We did not read the IPL for this page. We [compared](#comparison-with-a-run) the main facts with a sleep in the emulator. All offsets of `power.prx` are for a module that starts at 0.

## Before the sleep

`power.prx` does this in the code from `0x1048` to `0x11D8`:

1. It reads 8 bytes from the syscon [scratchpad](syscon.md#scratchpad), from byte 16.
2. It makes the SHA-1 of the 8 bytes. The result has 5 words.
3. It changes words 0 and 1 with an exclusive or: word 0 with the low half of the [fuse ID](sysreg.md#fuse-id), and word 1 with the high half.
4. It makes the SHA-1 of the 20 bytes. We call the result `w0` to `w4`, with the low byte first in each word.
5. It selects an address for the wake-up from the time and from `w0`, `w1` and `w3`: `0x89000000`, with a different value in bits 3 to 23. We call it the hidden address.
6. It keeps the two words at this address. Then it writes a `jal` to its function at `0x21B0` there, and the word 0 after it.
7. It writes `address ^ w0 ^ w1 ^ w2 ^ w3 ^ w4` to the syscon scratchpad, 4 bytes from byte 12.
8. It keeps the index of the [PLL](sysreg.md#clock-select), a value of the memory controller, the 16 KB of the CPU scratchpad, and 4 KB from `0xBFC00000`.

## What the IPL must do

1. Find the hidden address again. The IPL can read the two parts of the syscon scratchpad and the fuse ID, so it can do the same calculation.
2. Jump to the hidden address, with the address of a [structure](#structure) in `$a0`. The IPL must not call `0x21B0` itself, because `power.prx` finds the two words that it must restore with `$ra`. Only the `jal` gives the correct `$ra`.

The function at `0x21B0` does these steps:

1. It copies the structure to its own memory, at `0x5200` in its data segment. The first word tells the number of bytes. The module has 84 bytes for the copy, so the size must not be larger.
2. It restores the two words at the hidden address.
3. It calls the function of the structure, and gives it the old index of the PLL.
4. It restores the 4 KB at `0xBFC00000`. `sysmem.prx` then restores the registers of the CPU, and the kernel continues after the sleep.

The kernel then restores the CPU scratchpad and the value of the memory controller itself. Thus the IPL can use the CPU scratchpad for its stack. It must not change any other part of the main RAM.

## Structure

`power.prx` gives the address of its copy to all drivers. We looked for each read in the handlers of the kernel modules that have one. We did not find the handler of `wlan.prx`.

| Offset | Reader | Contents |
|---|---|---|
| `0x00` | `power.prx` at `0x21C8` | The size of the structure |
| `0x04` | `umdman.prx` at `0xA240` | The start reason of command `0x0E`. The driver examines only bit 6. If it is 0, the driver starts more work for the disc |
| `0x08` | None found | Probably the answer of command `0x0F`. This is a `guess` from its value |
| `0x14` | `power.prx` at `0x220C` | The address of a function of the IPL. Its argument is the index of the PLL from before the sleep, so it probably sets this index again. This is a `guess` |
| `0x18` | `syscon.prx` at `0x33C`, `power.prx` at `0x240` | The [status byte](syscon.md#answer) of a syscon answer. Bits 0, 1, 2 and 5 have the same use as there |
| `0x1C` | `power.prx` at `0x1300` | The [clock](syscon.md#clock-and-alarm) of syscon after the wake-up, from command `0x09`. The driver calculates a time from it: it subtracts an older count, and multiplies the result by 500,000 |
| `0x20` | `syscon.prx` at `0x330` | The [buttons](syscon.md#buttons) of command `0x07`. The driver uses bits 13, 14, 15, 20 and 21, and it inverts bits 13 and 14 |
| `0x24` | `power.prx` at `0x3164` | The status of the power supply, from command `0x0B`. Bit 1 is 1 if there is a battery |
| `0x28` | `power.prx` at `0x31D8` | The status byte of the battery, from command `0x61` |
| `0x2C` | `power.prx` at `0x31E0` | The capacity of the battery, from command `0x61` |
| `0x30` | `power.prx` at `0x31F0` | The full capacity of the battery, from command `0x67` |
| Others | None found | Unknown |

If bit 1 at `0x24` is 0, `power.prx` does not read the three battery values.

The names of the last five values come from a comparison. The drivers use the bits in the same way as the bits of the syscon answers, or they put the value in the same variable.

After the copy, `power.prx` writes 0 to the word at `0x14` of its own copy.

## Comparison with a run

We saved the state of the emulator in a sleep of the menu, and one after the wake-up. The run used the official 1.50, an invented console, and a short press of the power switch for each of the two.

| Fact | Result |
|---|---|
| Hidden address | The calculation with the scratchpad of syscon and the fuse ID gave an address. The `jal` to `0x21B0` was there, and then the word 0 |
| Size | 84 bytes |
| `0x04` | `0x80`, which is the start reason in the emulator after a sleep |
| `0x08` | `0xFF`, which is the answer of the emulator to `0x0F` |
| `0x1C` | `0x3C`, thus 30 seconds. This is possible for the clock, but we did not compare it with the state of syscon |
| `0x20` | `0x020F7FFF`, which agrees with the buttons |
| `0x18`, and `0x24` to `0x30` | 0. The emulator has no battery, so this does not examine the names |
| `0x0C`, and `0x48` to `0x50` | Addresses in the memory of the IPL. We found no reader, so our IPL gives 0 |
| Others | 0 |

## What we do not know

- **Are the names of the battery values correct?** Do the comparison again when the emulator has a battery.
- **What does bit 6 of the start reason tell?** `umdman.prx` uses it, but the emulator always gives 0 there.
- **What does the function at `0x14` do?** The kernel only calls it. Only a measurement on a console can show if a function that sets the index is sufficient.
- **How does the main RAM continue on a console?** The RAM keeps its data without a clock during the sleep. The sequence for a cold start can be wrong for it. Only a measurement on a console can give the answer. The emulator does not show an error, because its RAM needs no controller.

## Sources

There are no outside sources for this page.

1. `power.prx` 1.50: the steps before the sleep and after it, and the structure
2. `sysmem.prx`, `syscon.prx` and `umdman.prx` of 1.50: the registers of the CPU, and the readers of the structure
