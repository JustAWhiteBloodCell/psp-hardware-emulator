# DMA controller for the audio

## Summary

This controller copies words between memory and a device. `audio.prx` uses it for the samples. The registers start at `0x1C900000`. They have the layout of the ARM PL080. A second controller of the same type starts at `0x1CA00000`. We did not verify these facts on our console.

The layout of the registers and bits is `documented` for the PL080 [1]. That the PSP has the same layout is `inferred` from `dmacman.prx` 1.50, which uses the registers of this page in this way. The other DMA parts are in [dma.md](dma.md).

## Registers

All addresses are physical. In the interrupt registers, bit N is channel N.

| Address | Name | Access |
|---|---|---|
| `0x1C900000` | Interrupts: an end or an error | R |
| `0x1C900004` | End | R |
| `0x1C900008` | Clear the end | W. 1 clears the bit |
| `0x1C90000C` | Error | R |
| `0x1C900010` | Clear the error | W. 1 clears the bit |
| `0x1C900014`, `0x1C900018` | End and error, without the mask of the channel | R |
| `0x1C90001C` | Channels that are on | R |
| `0x1C900020` to `0x1C90002C` | Requests from a program | R/W |
| `0x1C900030` | Configuration. Bit 0 switches the controller on | R/W |
| `0x1C900034` | Synchronization of the requests. The driver writes 0 | R/W |

The controller has 8 channels. Channel N starts at `0x1C900100` + `0x20` × N. Its first four registers have the function that is in [dma.md](dma.md#channel). The configuration is at the offset `0x10`:

| Bits | Function |
|---|---|
| 0 | 1 starts the channel. It becomes 0 at the end |
| 1 to 4 | The number of the source device |
| 6 to 9 | The number of the destination device |
| 11 to 13 | The direction. 1 is from memory to a device |
| 14, 15 | 1 lets the channel send the error interrupt and the end interrupt |
| 16 | Lock |
| 17 | 1 while the channel has data in its buffer |
| 18 | 1 makes the channel ignore new requests |
| 24 | Unknown. The PL080 does not have it. `audio.prx` always sets it |

The device numbers of `audio.prx` 1.50 are 5 for output 0, 6 for output 1 and 7 for the input. The numbers 6 and 7 come from a calculation in its code, and we did not see them in a run. `inferred`

## Behavior

The controller at `0x1C900000` uses interrupt 22. That `0x1CA00000` uses interrupt 23 is `inferred` from `dmacman.prx` 1.50.

### Output of samples

`inferred` from `audio.prx` 1.50, and from our run:

1. The driver writes a list of two parts. The first part has 60 words, and the second part has 4 words and bit 31.
2. It writes `0x0100C941` to the configuration.
3. The controller sends a word when the [audio output](audio.md#output) requests it.
4. After the second part, interrupt 22 occurs. The driver starts the next list.

### Stop

To stop a channel, the driver sets bit 18 of its configuration and waits until bit 17 is 0. Then it writes 0 to bit 0. `inferred` from `dmacman.prx` 1.50

## Emulation

The module is `crates/psp-core/src/dma_controller.rs`.

- Only the direction from memory to output 0 exists. All other devices and directions are faults.
- The controller sends one word in each step while the output requests data. See [design.md](../design.md#events). The time on a console is unknown.
- If more than one channel is on, the channel with the lowest number sends first. This is a `guess`.
- The channels have no buffer. Thus bit 17 is always 0.
- The burst size has no effect.
- These are faults: a unit that is not 32 bits, a bus bit, a protection bit, a destination address that increases, and a part with no words.
- A program can write a control value while the channel runs. The channel examines it before the next word, so a value with no words is a fault there. That a console does not send more words is a `guess`.
- An address with no memory is a fault. The error bits are thus always 0.
- The program requests at `0x1C900020`, and the controller at `0x1CA00000`, are faults.

## Open questions

- **What does bit 24 of the configuration do?** Start an output on a console with and without it.
- **How many words does one request move?** Read the number of units on a console while the output is on.
- **What does a running channel do if a program writes a control value with no words?** Write 0 to it on a console while the output is on. Then read the configuration and the source address.
- **Which devices use the controller at `0x1CA00000`?** Trace `mscm` and `wlan`.

## Sources

1. Linux 6.12, [`include/linux/amba/pl080.h`](https://github.com/torvalds/linux/blob/v6.12/include/linux/amba/pl080.h)
