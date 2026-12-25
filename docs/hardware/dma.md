# DMA copy channel

## Summary

DMACplus has a channel that copies memory to memory. The kernel function `sceDmacMemcpy` uses it. Its registers start at `0x1C8001C0`. They have the layout of a channel of the ARM PL080, but the PSP adds larger units. We did not verify these facts on our console. The other parts of DMACplus are in [display.md](display.md).

The layout of the registers and bits is `documented` for the PL080 [1]. That the PSP has the same layout is `inferred` from `dmacplus.prx` 1.50, which uses all the bits in this way. The manual of ARM is [2], but we did not compare it.

## Channels of DMACplus

Interrupt 21 and its registers are for all channels. Bit N is for channel N.

| Channel | Registers | Use |
|---|---|---|
| 0 | `0x1C800100` to `0x1C800110` | The [scanout](display.md#scanout). The number is a `guess` from the address, because the driver ignores this bit |
| 1 | `0x1C800120` to `0x1C800160` | The [color conversion](display.md#color-conversion) |
| 2 | `0x1C800180` to `0x1C800190` | A copy with a constant control value. It is probably from the main CPU to the Media Engine, which is a `guess` |
| 3 | `0x1C8001A0` to `0x1C8001B0` | A copy with a constant control value, or a list. It is probably from the Media Engine to the main CPU, which is a `guess` |
| 4 | `0x1C8001C0` to `0x1C8001D0` | The copy channel of this page |

All other facts of the table are `inferred` from `dmacplus.prx` 1.50. The emulator can only stop channels 2 and 3.

## Registers

All addresses are physical.

### Interrupts

Bit 4 is this channel in each register. This is `inferred`: the driver connects its handlers to the numbers 8 and 9 of interrupt 21, and uses half of the number as the bit.

| Address | Name | Access |
|---|---|---|
| `0x1C800004` | End of a copy | R |
| `0x1C800008` | Clear the end | W. 1 clears the bit |
| `0x1C80000C` | Error | R |
| `0x1C800010` | Clear the error | W. 1 clears the bit |
| `0x1C800014` | End, without the mask of the channel | R |
| `0x1C800018` | Error, without the mask of the channel | R |

The driver of the PSP uses all of them. Interrupt 21 is active while an end or an error is not cleared.

### Channel

| Address | Name | Function |
|---|---|---|
| `0x1C8001C0` | Source | A physical address |
| `0x1C8001C4` | Destination | A physical address |
| `0x1C8001C8` | Next | The physical address of the next descriptor. 0 is the end |
| `0x1C8001CC` | Control | See the next table |
| `0x1C8001D0` | Configuration | Bit 0 starts the channel. Bit 14 lets it send the error interrupt, and bit 15 the interrupt at the end. Bits 11 to 13 are 0 for a copy from memory to memory |

| Bits of the control register | Function |
|---|---|
| 0 to 11 | The number of units |
| 12 to 14, 15 to 17 | The burst size of the source and of the destination. It changes only the speed |
| 18 to 20, 21 to 23 | The unit of the source and of the destination: 1 byte shifted left by this number |
| 24, 25 | The bus of the source and of the destination |
| 26, 27 | 1 increases the address of the source and of the destination after each unit |
| 28 to 30 | Protection |
| 31 | 1 gives an interrupt after this descriptor |

The PL080 has units of 1, 2 and 4 bytes. The PSP driver also uses 8 and 16 bytes. `inferred` from `dmacplus.prx` 1.50

## Behavior

A descriptor has four words: source, destination, next and control. After each part, the channel loads its registers from the next descriptor. The driver uses as many as 64 descriptors in one list.

1. The driver writes the source, the destination, the next descriptor and the control value.
2. It writes `0xC001` to the configuration.
3. It waits for interrupt 21. Only the last descriptor has bit 31.
4. The handler reads the bit in `0x1C800004` and clears it.

The handler examines the channels 0 to 4 in this sequence. For each channel, it does the end first, and then the error. One function of the driver waits without interrupts: it reads the bits without the mask, and then clears the bit. `inferred` from `dmacplus.prx` 1.50

### Addresses

The driver removes bits 28 to 31 of the source and of the destination. Then it sets bit 30 if bit 31 of the original address was 0. Thus bit 30 marks an address of a user program. `inferred` from `dmacplus.prx` 1.50. It probably makes the memory protection use the permissions of user programs, which is a `guess`. The driver does not set this bit in the address of a descriptor.

A size of less than 257 bytes does not use the channel. The CPU copies it.

## Emulation

The module is `crates/psp-core/src/dma_copy.rs`.

- The full list is complete immediately after the start. The time on a console is unknown.
- After the copy, the start bit is 0, the number of units is 0 and the addresses are after the data. This is a `guess`.
- We called the copy function of `dmacplus.prx` 1.50 in a test run. It returned success and all bytes were correct, with kernel and user addresses, and with a list.
- The burst size has no effect.
- Bit 30 of the source and of the destination has no effect. The channel does not examine the [memory protection](memory-protection.md).
- These are faults: a bus bit, a protection bit, a constant address, two different units, a unit larger than 16 bytes, an address that is not aligned to its unit, a next address that is not aligned to 4, and a configuration that is not `0xC001` or 0.
- A list with more than 65,536 descriptors is a fault, because a list can have no end.
- An access to an address with no memory is a fault. The error bits are thus always 0.
- The interrupt registers know only bit 4.

### Channels 2 and 3

The module is `crates/psp-core/src/dma_idle.rs`. When the system stops, the driver writes 0 to the configuration of channel 3, and then to that of channel 2. `inferred` from `dmacplus.prx` 1.50

- The configuration accepts only 0, and it reads as 0. A start is a fault.
- The other registers of these channels are faults.

When a game starts, 1.50 uses channel 2 for the first time. We saw these facts in a run, and in the code of `dmacplus.prx` 1.50. They are `inferred`:

- The destination is `0x0004A000`, and bit 25 of the control value is 1. Thus this bit probably selects the bus of the Media Engine, and the destination is its local RAM.
- One function puts a size of less than 4,096 directly into the bits 0 to 11, but the units are 16 bytes. Thus the channel probably counts bytes and not units.
- The source was not aligned to 16 bytes.
- The transfer is a list, and only bit 27 or no bit of 26 and 27 is 1. We do not know what this means here.

## Open questions

- **How long is a copy?** Copy 64 KiB on a console and measure the time to the interrupt.
- **What do the registers contain after a copy?** Read them on a console.
- **What does the channel do with an address that is not aligned?** Test it on a console.

## Sources

1. Linux 6.12, [`include/linux/amba/pl080.h`](https://github.com/torvalds/linux/blob/v6.12/include/linux/amba/pl080.h)
2. [ARM PrimeCell DMA Controller PL080](https://developer.arm.com/documentation/ddi0196/latest/), technical reference manual
