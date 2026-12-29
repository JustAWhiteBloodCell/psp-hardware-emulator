# Audio

## Summary

This device sends samples to the audio codec, and receives samples from the microphone input. It has two outputs and one input. The start address is `0x1E000000`. PSPTEK does not describe it. We did not verify these facts on our console.

The codec is a different chip. The CPU controls it through the [I2C port](i2c.md).

## Registers

All addresses are physical. All functions are `inferred` from `audio.prx` of 1.50 [1], if the row gives no other label. The driver in uOFW is for a later firmware and uses the same registers. [2]

These registers have one bit for each channel:

| Bit | Channel |
|---|---|
| 0 | The output for the mixer of the driver |
| 1 | The output that can convert its sample rate. The driver calls it SRC |
| 2 | The input |

| Address | Name | Access | Function |
|---|---|---|---|
| `0x1E000000` | Power | W | The driver writes 1 before it uses the device. uOFW writes 0 when no channel is on [2] |
| `0x1E000004` | Run | W | A 1 starts the channel |
| `0x1E000008` | DMA request | W | A 1 probably lets the channel ask for DMA data. `guess` |
| `0x1E00000C` | Active | R | The bit stays 1 after a stop, until the channel is off |
| `0x1E000010` | Output select | W | Bits 0 and 1 for the outputs. Bit 2 is for a loopback test. `guess` |
| `0x1E000014` | Unknown | W | The driver always writes `0x1208` |
| `0x1E000018` | Unknown | W | The driver always writes 0 |
| `0x1E00001C` | Interrupt state | R | A channel has no more data |
| `0x1E000020` | Interrupt clear | W | A 1 clears the bit of the channel |
| `0x1E000024` | Interrupt enable | W | |
| `0x1E000028` | Queue state | R | Bit 4 for output 0, and bit 5 for output 1. 1 shows that the queue has space |
| `0x1E00002C` | Queue reset | W | A 1 removes all samples of the channel |
| `0x1E000038`, `0x1E00003C` | Sample rate | W | `0x80` for 44100 Hz, and `0x100` for 48000 Hz |
| `0x1E000040` | Rate conversion | R/W | 4 turns the conversion on. 1 and 5 are for output 1 [without a conversion](#output-1). The driver writes 1 at its start. Bit 1 is 1 during a change |
| `0x1E000044` | Converted rate | W | A [code](#codes-of-the-converted-rate) for the sample rate of output 1 |
| `0x1E000050` | Volume | R/W | The [volume of output 1](#output-1). Bit 16 is 1 during a change |
| `0x1E000060` | Queue of output 0 | W | |
| `0x1E000070` | Queue of output 1 | W | |
| `0x1E000080` | Queue of the input | R | `documented` [2] |

The audio device uses interrupt 10. See [interrupts.md](interrupts.md).

### Codes of the converted rate

`inferred` from the function at `0x880ACD64` of `audio.prx` 2.50 in the RAM. uOFW has the same codes. [2]

| Code | Rate | Code | Rate | Code | Rate |
|---|---|---|---|---|---|
| `0x01` | 8,000 Hz | `0x08` | 16,000 Hz | `0x40` | 32,000 Hz |
| `0x02` | 11,025 Hz | `0x10` | 22,050 Hz | `0x80` | 44,100 Hz |
| `0x04` | 12,000 Hz | `0x20` | 24,000 Hz | `0x100` | 48,000 Hz |

The driver does not use `0x80` here. This code is a `guess`, because the two registers for the sample rate use `0x80` and `0x100` for the same rates.

## Behavior

### Start sequence

`audio.prx` does these steps in its start function. `inferred` from [1]

1. It sets the clock and the I/O registers. It selects the source of the clock with bit 16 of [`0x1C100060`](sysreg.md#clock-select).
2. It writes 1 to Power, and 0 to Run.
3. It waits until bits 0 to 2 of Active are 0.
4. It writes 7 to Queue reset.
5. It waits until bits 4 and 5 of Queue state are 1.
6. It writes 0 to Interrupt enable, 7 to Interrupt clear and 7 to DMA request.
7. It writes `0x1208` to `0x1E000014`.
8. It waits until bit 16 of Volume is 0. Then it writes `0x8000`.
9. It writes 0 to `0x1E000018`, `0x80` to Sample rate and 1 to Rate conversion.

The three waits have no time limit. They end for these reasons:

| Wait | Reason |
|---|---|
| Active | The driver stopped all channels in step 2 |
| Queue state | An empty queue has space, and step 4 made the queues empty |
| Volume | No program changed the volume before |

These reasons explain the sequence of the driver, but we did not measure the bits. Thus they are `inferred`.

### Output

To start an output, the driver does these steps. `inferred` from [1]

1. It stops the channel, and waits until it is not active.
2. It resets the queue and clears the interrupt.
3. It writes 24 zeros to the queue. It waits for space before each one. Thus the queue can hold 24 words or more.
4. It starts the channel, and then the [DMA controller](dma-controller.md).

### End of the data

If an output needs a word and has none, its interrupt becomes active and the output goes off. Its bits in Run and in Active become 0. `inferred` from `audio.prx` 1.50:

- The interrupt function at `0x1784` removes the output from the variable for Run, but it does not write Run.
- The reservation of output 1 at `0x1CE0` waits until its bit in Active is 0, with no time limit. The driver of 6.61 has the same wait at `0x1F30`.

Thus a program could not use output 1 a second time if the output did not go off. We did not measure on a console which of the two registers changes.

### Output 1

This output can play a sound with a different sample rate. The driver of 2.50 plays the WAV files of the menu with it. `inferred` from `audio.prx` 2.50, if a line has no other label.

- **Rate.** If the sound has the rate of output 0, the driver writes 5 to Rate conversion. The driver of 1.50 writes 1 here. `inferred` from `audio.prx` 1.50 at `0x1D40` in the module. If the rate is different, the two drivers write 4, and then a code to Converted rate. They wait until bit 1 of Rate conversion is 0. Bit 0 thus probably turns the conversion off. This is a `guess`, and we do not know the function of bit 2.
- **Start.** The driver uses the same function as for output 0. It writes the 24 zeros to `0x1E000070`, and the DMA has the device number 6.
- **Volume.** The driver writes the volume of the program divided by 32. For programs, `0x8000` is the volume that does not change the sound, thus `0x400` in the register. At its start, the driver writes `0x8000` to the register and keeps `0x400` as the last value. It does not write an equal value again. Thus `0x8000` must have the effect of `0x400`. The largest volume of a program gives `0x7FFF`, which makes the sound 32 times larger.

### Lost buffer after a change of the rate

When the music player of 6.61 changes the rate of output 1, `audio.prx` and the player do these steps. `inferred` from the driver in the RAM, and from a record of its calls and registers:

1. The reservation at `0x8816F9E0` stops output 1 and sets the new rate. It then resets the queue and writes the last value of Run again. Thus output 1 starts with no words.
2. Output 1 has no word, so its interrupt becomes active. The interrupt function clears the two DMA blocks of output 1.
3. The player gives its first buffer of 1,024 samples. The driver starts output 1 again with 24 zeros and this buffer.

If step 3 comes before step 2, the driver believes that output 1 is on, and only adds the buffer to the DMA blocks. Then the interrupt removes it, and the sound starts with sample 1,024.

The emulator gives the interrupt after the time of one word: 91 µs at 11,025 Hz, and 23 µs at 44,100 Hz. This time is a `guess`. It was too long in [two of seven files](../targets.md#media-files-with-661). In a trial with an immediate interrupt, these two files and one with 44,100 Hz lost no sample at their start.

## Emulation

The module is `crates/psp-core/src/audio.rs`. The two outputs use their samples at the correct time, and the program `psp` can [play them](#sound-for-the-host).

- Output 0 removes 44,100 or 48,000 words from its queue each second. Output 1 has the rate of its code with the setting 4, and the rate of output 0 with the settings 1 and 5. A start of output 1 with no rate is a fault, and also a setting that gives no rate while it is on. This is `inferred`: the driver writes 1, 4 or 5 when a program reserves output 1.
- The rate of output 0 comes from `0x1E000038`. We do not know which output uses `0x1E00003C`, so this is a `guess`. A start with no rate is a fault.
- The queue of each output holds 24 words. This is the minimum that the driver needs, and the real size is unknown. A word for a full queue is a fault.
- If an output needs a word and its queue is empty, its bit of Interrupt state becomes 1 and it [goes off](#end-of-the-data).
- An output requests data from the [DMA controller](dma-controller.md) while it is on, its bit in DMA request is 1 and its queue has space. Each output has its own request line.
- After a stop, the channel is off immediately.
- The start of the input is a fault.
- A change of the volume or of the converted rate ends immediately. The real time is unknown.
- Volume accepts 0 to `0x8000`, because the driver gives no other value. A code of the converted rate that is not in the table is a fault.
- A value that is not on this page is a fault.
- A read of a setting gives the last value that a program wrote. This is a `guess`, because the driver does not read them.
- All registers are 0 at the start. This is a `guess`.

### Sound for the host

`Machine::take_sound` gives the sum of the words that a program or the DMA wrote to the queues of the two outputs since the last call. The sum has the rate of output 0, and a sample that is too large becomes the limit of 16 bits. This is maximally 24 words before the output uses them, thus less than 1 ms.

- Bits 0 to 15 of a word are the left channel, and bits 16 to 31 are the right one. `inferred` from the function `audioMixerThread` in [2]: it uses the left volume for the low half of a word, and sends the words with no more change. Our [program with two tones](../guest-programs.md#invented-tones) gives the same result on 1.50.
- Output 1 can have a different rate. We make a straight line between two of its words, with a delay of one word. This is a `guess`, and the start of such a sound gives a warning.
- The [volume of output 1](#output-1) changes only its words.
- If only one output is on, the host gets its words immediately. If the two are on, the words of one output wait for the same time of the other one. An output that starts later gets silence before its first word.
- The lists of the two outputs are not hardware. They are not in a saved state, and they do not change the run.
- Each list holds 8,192 words. If nobody takes them, the machine loses the subsequent words.
- `Machine::sound_levels` gives the levels of the speakers from the [audio codec](i2c.md#registers-for-the-sound). The host changes each level to a factor and multiplies the samples of its side. 0 dB is the factor 1, and each step is 1 dB.
- The host reads the levels at the end of a frame and uses them for all words of this frame. On a console, a change can come in the middle of a frame.

## Open questions

- **How many words can a queue hold?** Write to it on a console while the channel is off, until its bit is 0.
- **When does the interrupt come if output 1 starts with an empty queue?** Start it at 11,025 Hz and at 44,100 Hz, and measure the time to the interrupt. It decides if a track [loses its first buffer](#lost-buffer-after-a-change-of-the-rate).
- **How long is a change of the volume or of the rate?** Read the bit in a loop and count the CPU cycles.
- **How does a console convert the rate of output 1, and which delay does it have?** Play one pulse and then a sine wave at 8,000 Hz, and record the headphones.
- **What are the values at the start?** Read all registers on a console before the driver uses them.
- **What do `0x1E000010`, `0x1E000014` and `0x1E000018` do?** Change them during an output, and listen to the result.

## Sources

1. `audio.prx` of 1.50. See [kernel-start-1.50.md](kernel-start-1.50.md)
2. uOFW, [`src/kd/audio/audio.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/audio/audio.c)
