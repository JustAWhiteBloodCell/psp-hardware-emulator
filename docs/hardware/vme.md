# VME

## Summary

The VME (Virtual Mobile Engine) is the coprocessor of the [Media Engine](media-engine.md). A program loads small configurations into it, and the VME then processes blocks of data. The sound decoder of 1.50 uses it for ATRAC3plus. We did not verify these facts on our console.

The facts have these sources, if they give no other label:

- **Static.** `inferred` from the program for the Media Engine in 1.50 [1].
- **Trial.** `inferred` from two sound frames in a temporary copy of the emulator. The copy is not in this repo.

**The trial had false data.** The unit for variable lengths always gave an error, and the VME did no work. Thus a correct frame can have different counts and can use different configurations. The sizes and the addresses do not depend on this.

## Memory

| Physical address | Contents |
|---|---|
| `0x04000000` to `0x04007FFF` | Local buffers. The program reads and writes them directly |
| `0x04020000` to `0x04027FFF` | More local buffers. The program writes them, and reads some words |
| `0x040F8000` to `0x040F81A3` | The loaded configuration. The program changes single words of it |
| `0x040FF000` | [DMA](media-engine.md#dma-of-the-vme) |
| `0x04100000` | [Unit for variable lengths](media-engine.md#unit-for-variable-lengths) |

- Each buffer has 8 KiB, and there are 4 + 4 of them. A word has 24 bits of data. `documented` [2] [3]
- The DMA uses the addresses of words. See [Media Engine](media-engine.md#memory-of-the-vme).

## DMA commands

A write to offset `0x08` of the DMA starts one of these operations. One sound frame made 859 of these writes, and the other one 963.

| Value | Registers before it | Function | Label |
|---|---|---|---|
| `0x04` | `0x10`, `0x14`, `0x18` | Load a [part of a configuration](#load-of-a-part) from the local RAM. The MP3 decoder uses it | `inferred` |
| `0x05` | `0x10` | Load a configuration from the local RAM | `inferred` |
| `0x18` | None | Run the configuration | `inferred` |
| `0x1D` | `0x10` | Load and run. It has the bits of `0x05` and `0x18` | `inferred` |
| `0x1C` | `0x10` | Load and run | `documented` [3], but 1.50 does not use it in the trial |
| `0x20` | `0x14`, `0x18`, `0x2C` | Fill the VME memory with the value from `0x2C` | `inferred` |
| `0x21` | `0x14`, `0x18` | Fill the VME memory with 0 | `inferred` |
| `0x40` | `0x10`, `0x14`, `0x18` | Copy from the local RAM to the VME | `inferred` |
| `0x48` | `0x10`, `0x14`, `0x18` | Copy from the VME to the local RAM. The MP3 decoder uses it, and then makes the data cache invalid for this block | `inferred` |
| `0x50` | `0x10` to `0x18`, and `0x20` to `0x28` | Copy to the VME, [with lines and rows](media-engine.md#copies-with-lines) | `inferred` |
| `0x58` | The same | Copy from the VME, with lines and rows | `inferred` |
| `0x5A` | The same | The same as `0x58`, but each unit in the RAM has 16 bits | `inferred` |
| `0x5B` | The same | The same as `0x58`, but each unit in the RAM has 8 bits. The MP3 decoder uses it | `inferred` |
| `0x03` | None | [Copy the other configuration](#two-configurations) to the selected one | `inferred` |
| `0x08` | None | [Select the other configuration](#two-configurations) | `inferred` |

The program writes `0x0E` or `0xE0` to offset `0x1C` before a fill, and 0 after it. See [Media Engine](media-engine.md#dma-of-the-vme).

## Configurations

- The program has 40 configurations for ATRAC3plus in the local RAM, from `0x0014CE78`. Each one has 105 words of 32 bits, and all are different.
- A source gives 106 words, with the start value in the last one. `documented` [3] This agrees with 105 words and a separate start.
- The two frames used 37 configurations: 32 in the first frame, and 34 in the second one. They made 282 and 286 loads, and 433 and 499 runs.
- The VME has 4 processing elements. `documented` [2] The first four words of a configuration probably have one operation for each element. `inferred` from [3]
- If this is correct, the 37 configurations use only 11 operation codes, and all 40 use 13.

We compared the 11 codes with the tables of [2]:

| Codes | What the source tells |
|---|---|
| 1 | It copies its input |
| 5 | They multiply, multiply and negate, or make a sum of products. The source is not sure |
| 1 | The source knows its high bit only as a bit for the routing |
| 4 | Nothing. One of them is code 0 |

We did not compare the two codes that only the other three configurations use.

### Load of a part

Command `0x04` loads some words of the selected configuration. Offset `0x10` of the DMA has the address in the RAM, `0x14` has the number of words minus 1, and `0x18` has the number of the first word. The label is `inferred` from the program of 1.50:

- Almost all calls that we read load 105 words from word 0, which is a complete configuration.
- Two calls load 30 words from word 75. The sum is also 105, so these parts end with the last word.

It is a `guess` that the other words keep their values. If the end of the part is after word 104, the emulator stops, because no program that we know does this. To measure the two facts, load a complete configuration on a console, and then a part. Read all words at `0x040F8000`.

### Two configurations

The VME has two configurations, and one of them is selected. A load, the CPU and a run use the selected one. After a run, the other one is selected. Thus the program can prepare the next run while the VME works. The label is `inferred`:

- The program loads configurations 37 and 38 with `0x08` between them. Then it changes words before each run, and these changes belong to 37 and 38 alternately.
- We decoded the 932 runs of the trial with this rule. In each run, all inputs have a generator, and all generators have the same number of turns. With only one configuration, 82 of these runs do not agree.
- After `0x03`, the program changes only some words of a configuration that it loaded before `0x08`.

It is a `guess` that `0x1D` also selects the other configuration.

### Command `0x1D`

The program uses `0x1D` one time, when it starts. Its next 8 commands are `0x21`, and they clear all 8 buffers. `inferred` from the programs of 1.50 and 6.61 Thus nothing reads the words that this run wrote, and [our limit](media-engine.md#emulation) has no known effect on the sound. We do not know if the run changes a state that is not in the buffers.

A game on 6.61 gives the warning two times: at the start of the firmware, and when the kernel starts again for the game.

## Fields

The offsets start at `0x040F8000`. We read the 40 configurations of the program and compared them with [2]. A label is for the full row.

| Offset | Function | Label |
|---|---|---|
| `0x00` to `0x0C` | One word for each element | `inferred` |
| `0x10` to `0x1C` | Four [more elements](#fields-that-only-this-decoder-uses) | `inferred` |
| `0x20` to `0x5C` | Two [constants](#fields-that-only-this-decoder-uses) for each element | `inferred` |
| `0x6C` | Unknown. All configurations have 0 | |
| `0x60` to `0x68` | [Sums of the elements](#sums-of-the-elements) | `inferred` |
| `0x70`, `0x74`, `0x78` | The generator for each front input, back input and output. There are 4 bits for each buffer: 0 selects the generator of buffer 0, and `3210` selects the one of the same buffer | `inferred` |
| `0x7C`, `0x80` | Unknown. All 40 configurations have 0 and `0x06880688` | |
| `0x84` to `0x1A0` | 12 address generators, with 6 words each. Each buffer has one for its front input, one for its back input and one for its output | `inferred` |

The front inputs are the buffers from `0x8000`. The back inputs and the outputs are the buffers from `0x0000`.

This is the word of an element:

| Bits | Function | Label |
|---|---|---|
| 0 to 5 | Shift to the right | `documented` [2] |
| 6 | Rounding | `guess` |
| 7 to 11 | Number of bits of the result: 24, 16, or 0 for no limit. The last run before the copy of the samples has 16 | `inferred` |
| 12 to 21 | [Operation](#operations) | `documented` [2] |
| 23 to 24 | Buffer of the back input | `inferred` |
| 25 to 26 | [Source](#fields-that-only-this-decoder-uses) of the back input | `inferred` |
| 28 to 29 | Buffer of the front input | `inferred` |
| 30 to 31 | [Source](#fields-that-only-this-decoder-uses) of the front input | `inferred` |

### Address generators

| Word | Contents |
|---|---|
| 0 | Bit 31: the generator operates. Without it, the other words have no function. Bits 24, 25 and 26: the outer, middle and inner loop change the address. Bits 16 to 19: the [data](#chains). They are 0 for the inputs, if the element does not use the result of a different one. For an output they are 6 for an element or a sum of two elements, and 7 for the sum of all. Bits 0 to 10: the first address |
| 1, 2, 3 | The inner, middle and outer loop. The high half is the step, and bits 0 to 13 are the last offset. Bits 14 and 15 are 0, 2 and 3. An outer loop with 2 adds a [second step](#fields-that-only-this-decoder-uses) to the middle loop |
| 4 | Bits 0 to 10: an offset for the address. Bits 25 and 26: the end of a sum. Only bit 26: after the inner loop. The two bits: after the middle loop. Bits 28, 29 and 30: the inner, middle and outer loop go backward |
| 5 | Bits 19 to 21: one bit that the program sets together with an offset. Its function is unknown. The value `0x20030006` reverses the 6 bits of the index of the inner loop. The value `0x00630000` makes a [ring](#ring-of-the-filter-bank) |

The inputs and the outputs of a run can have different loops, but the number of turns is the same.

The label of this table is `inferred` from the configurations and from the tables that they read. For the bits 25, 26 and 28 to 30 of word 4, we calculated configurations 31, 32, 34 and 36 with these rules. The result is a filter bank with 16 bands in the correct order, and [4] tells of 16 subbands. It is orthogonal with an error of less than 10^-6, and an incorrect address or sign does not give this.

### Operations

| Code | Function | Label |
|---|---|---|
| `0x000` | None. The element has no output | `inferred` |
| `0x008` | The back input | `documented` [2] |
| `0x10C` | The largest magnitude of the back input in the inner loop | `guess`. [2] tells only that this group finds extreme values |
| `0x200` | Front input multiplied by the back input | `documented` [2] |
| `0x208` | The same product with the other sign | `documented` [2] |
| `0x240` | Sum of these products in the inner loop | `documented` [2] |
| `0x020` | Sum of the two inputs. Only the [MP3 decoder](#what-the-uses-tell-about-the-operations) uses it | `inferred` |
| `0x0AC` | The back input, shifted to the right by the second constant. Only the [MP3 decoder](#what-the-uses-tell-about-the-operations) uses it | `inferred` |
| `0x0A0`, `0x0A8`, `0x0C0`, `0x0D0`, `0x0E0`, `0x0FC`, `0x148`, `0x1C4` | See [the operations that are a guess](#operations-that-are-a-guess) | `guess` |

### Sums of the elements

An output can have the sum of the results A to D of the elements 0 to 3. We know only these full values of the three words. We do not know their fields.

| `0x60` | `0x64` | `0x68` | Buffers 0 and 1 | Buffers 2 and 3 |
|---|---|---|---|---|
| 0 | 0 | 0 | The own element | The own element |
| `0x00600844` | `0x00600100` | 0 | A - B | C + D |
| `0x00600811` | `0x00600100` | 0 | A + B | C - D |
| `0x00600188` | `0x00600100` | `0x00600100` | A + B + C + D | A + B + C + D |
| `0x00600170` | `0x00600100` | `0x00602000` | A + B, C + D | None |
| `0x00600109` | `0x00600800` | `0x00602000` | None | A + B, C + D |
| `0x00600810` | `0x00008000` | `0x00602000` or 0 | None, A + B | None |
| `0x00600890` | `0x00600800` | `0x00603000` | C - D, A + B | None |
| `0xC0600100` | `0x00008050` | 0 | None | C + D, C - D |
| `0xC0600100` | `0xC0600155` | 0 | A + B, A - B | C, D |
| `0x000080BB` | `0x00008000` | `0x00002000` | A, C | A, C |
| `0x20600155` | `0x20600100` | `0x30600450` | [Transform](#transform) | [Transform](#transform) |

The label is `inferred`. The three rows for the [sine waves](#sine-waves) have their own evidence there, and also the rows for the [alias reduction](#alias-reduction) and for [stereo](#stereo-of-the-mp3-decoder). The row `0x00600810` adds the two shifted values of the inverse quantization, and only a sum gives the correct result there. For the other ones, we calculated the configurations 21, 23, 25, 26 and 27 with the tables of the program and with each possible combination of signs. Only this combination gives the inverse MDCT of [4], and its largest error is 3 × 10^-6. The next one has an error of 4.8.

An output also has a value for its data in its generator. It is 7 for the sum of all, and 6 for the other sums. For the sine waves, the values are 6 and 7, then 7 and 6, and then 7 for the buffers 0 and 1 and 4 for the buffers 2 and 3. For the alias reduction, they are 7 and 6.

### Sine waves

Group C makes sine waves. Configurations 11 and 12 calculate two waves with `y[n + 2] = 2 * cos * y[n + 1] - y[n]`, for 62 results. Configurations 9 and 10 multiply the two waves by a factor and add them to the sum of the earlier waves. The label is `inferred` from these facts:

- The program writes the first two values of each wave to the buffers 2 and 3, and one factor for the sum of products. In the trial, this factor is 0.99998. The other factor is -0.5, and the shift multiplies the two by 2.
- The start of the wave in buffer 3 is halfway between the first two values in buffer 2. Thus the buffers have the even and the odd samples of one wave.
- The program copies the first two values also to the buffers 0 and 1. The run must thus write each result to two buffers.
- The factor for the earlier sum is 1.0.

The signs in configurations 9 and 10 are a `guess`: a sum with a minus gives the same waves with the opposite sign.

### Transform

Configuration 25 makes a Fourier transform with 64 complex values and 6 stages. The label is `inferred` from the same calculation.

- The input has the order of the reversed bits. The real parts are in the buffers 0 and 1, and the imaginary parts are in the buffers 2 and 3. The buffers 0 and 2 have the even addresses, and the buffers 1 and 3 have the odd ones.
- The elements multiply the second value of each pair by its factor: A - B is the real part, and C + D is the imaginary part. The outputs are the sum and the difference of the pair.
- The result is in the same words, in the usual order. The program reads no other words. We do not know if the VME changes them, so they become unknown.

## Run

- Each turn of the loops reads the inputs, does the operation of each element, and writes the outputs. An output that does not move in the inner loop keeps the last result.
- The VME has delays of some cycles between an input and an output. `documented` [2] That source thinks of approximately 10 stages, from one test. We do not know the exact numbers. Thus a read of a word that the same run wrote less than 5 turns before is a fault. Configurations 11 and 12 read such a word after 5 turns. It is `inferred` that they get the new value, because they make no sine wave with the old one.
- A generator with more than 9,216 turns is a fault. This is a limit of the emulator, and not of the VME. The product of the three loops can be 2^42, and the largest configuration of the program has 9,216 turns: the filter bank of the [MP3 decoder](#mp3-decoder).

## Arithmetic

All of these rules are a `guess`. They are in one file, `arithmetic.rs`, so that a measurement can correct them.

- Rounding adds half of the last bit before the shift. The shift goes to the smaller value.
- A result with a limit of 24 bits stays between -2^23 and 2^23 - 1, and one with 16 bits between -2^15 and 2^15 - 1. A result without a limit loses its high bits.
- Each element shifts and limits its result before a sum of elements. The sum has a limit of 24 bits.
- The accumulator has 64 bits. The shift and the limit change only the output, and not the accumulator.

## Sequence of a sound frame

Command 27 (hexadecimal) prepares the decoder. It fills `0x800` words at `0x0000` and at `0x8000` with 0. Then it copies four tables of 1,032, 1,032, 960 and 1,024 words to `0x83F8`, `0x8BF8`, `0x9440` and `0x9C00`. Approximately 40 % of the values are sines with the scale 2^22. The others are probably windows and filter values, which is a `guess`.

Command 20 (hexadecimal) decodes one frame. Slot 0 is the configuration at `0x0014CE78`.

| Group | Slots | Use in the trial | Function, `guess` |
|---|---|---|---|
| A | 0, 1, 2, 37, 38, 39 | Before the subbands | Inverse quantization, power compensation and stereo |
| B | 21 to 30, 6, 5, and one time 3 and 4 | A chain of 10 configurations for each subband. It ran 11 times for each channel. Two pairs of slots alternate | Inverse MDCT with its window and overlap |
| C | 9 to 12, 14 to 18 | Three times for each channel. Two slots run alternately, 30, 22 and 6 times together | [Sine waves](#sine-waves), with a window in 16 to 18 |
| D | 19, 20 | Only in the second frame, with 32 runs for each channel | Noise. Slot 19 multiplies a table of small values without a visible pattern by a factor |
| E | 31 to 36 | The last group for each channel | The filter that joins the subbands. See [Address generators](#address-generators) |

We compared the sequence with a public description of ATRAC3plus. It has 16 subbands, 2,048 samples in a frame, and an MDCT of 128 points. `documented` [4] Group B is its inverse MDCT: configurations 21 to 24 do the first rotation, 25 does the transform, and 26 and 27 do the second rotation. See [Sums of the elements](#sums-of-the-elements).

### Comparison of groups B and E

We calculated these configurations outside the emulator, with real numbers and with the rules of this page. The factors came from the RAM of the trial. This examines the addresses, the signs and the sums, but not the rounding and the limits.

| Configurations | Comparison | Largest error |
|---|---|---|
| 21 to 27 | The formula of an inverse MDCT with 128 values, and its opposite sequence for the odd subbands | 3 × 10^-6 |
| 28 to 30 | The window and the overlap: a forward transform of a noise signal and then these configurations give the signal again | 1.2 × 10^-6 |
| 31, 32, 34, 36 | The filter bank is orthogonal, for 16 bands and all distances that are multiples of 16 samples | 6 × 10^-7 |

The table of windows has four forms for the first and the second half of a frame. Each form joins without an error only with the forms that have the same half. The first form is a sine window.

We did not compare configurations 5 and 6, which do the scale and the addition of the overlap. We also did not compare the groups A, C and D.

## MP3 decoder

The MP3 decoder of 1.50 loads 42 configurations with [command `0x04`](#load-of-a-part). The first nine are together, from `0x00163F00` in the local RAM. The label is `inferred` from the program of 1.50 [1] and from a [run with a silent MP3](../targets.md#media-files-with-150).

**What works.** The emulator plays a [silent MP3](../formats/silent-mp3.md) to its end with 1.50, and all values of the sound are 0. On 2.50, an MP3, a WAV file and a second MP3 also play in this sequence. This is weak evidence, because a decoder that always gives 0 does the same. We have no MP3 with tones, so we do not know if they are correct. Eight of the operations are a [guess](#operations-that-are-a-guess), and the emulator stops if this can change a result.

**2.50 has the same 42 configurations.** Each one is 740 bytes lower in the local RAM, and all bytes are equal. `inferred` from the program of 2.50 in a saved state, and from a [run](../targets.md#media-files-with-250). We did not compare the code that uses the configurations.

**6.61 has 41 equal configurations.** Each one is `0xC780` bytes higher than on 1.50. The one at `0x001737B8` (`0x00167038` on 1.50) differs in 21 words from offset `0x60`, but its operations are the same. We do not know the cause. Its words for the sums are not in our [table](#sums-of-the-elements), so the emulator stops there. `inferred` from the program of 6.61 in a saved state, and from a [run](../targets.md#media-files-with-661). A configuration that is only in 6.61 can be absent here, because we did not read the code that uses them.

### Steps of the nine configurations

A granule has 576 values for each channel: 18 values for each of 32 subbands. `documented` [6] The table has the sequence of the program. The label is `inferred` from the addresses, the counts and the tables that the program reads.

| Configuration | Operations | Step |
|---|---|---|
| `0x001643EC` | `0x1C4` | Inverse quantization: it makes an index from each value of the bitstream |
| `0x00164590` | `0x200` | The product of two factors, with a shift of 15 and rounding |
| `0x00164C20` | `0x0D0` | It moves the exponents from a front buffer to a back buffer |
| `0x00164734` | `0x1C4`, `0x148`, `0x0A8`, `0x0A0` | It shifts each product by its exponent, one time to the right and one time to the left |
| `0x001648D8` | `0x0AC`, `0x0FC`, `0x008`, `0x0C0` | It selects one of the two results with the sign of the exponent |
| `0x00164A7C` | `0x0AC`, `0x0E0`, `0x0C0` | It gives the sign of the value to the result |
| `0x00163F00` | `0x200` | After the inverse transform: the odd samples of the odd subbands, multiplied by -1 |
| `0x001640A4` | `0x008` | It puts the 32 subbands of each time together, for the filter bank |
| `0x00164248` | `0x008` | The same for the samples with the other sign |

Between the first two runs, the CPU uses the index to read two tables. One has the fraction of `n^(4/3)`, and the other one has its exponent. The CPU also writes one of seven factors for the gain, from `2^(-3/4)` to `2^(3/4)`. Before the shift, it writes the constant 22, and before the last run it writes the constant 1.

### Fields that only this decoder uses

These fields are `inferred` from the 42 configurations, and all 42 agree with them. The emulator does them. Each other value is a fault.

- **Source of the front input.** Bits 30 and 31 of the word of an element select it: 0 is a front buffer, 1 is a back buffer, and 2 is the result of a different element. Then bits 27 to 29 give the element: bit 27 is the lowest bit of its number, and the bits 28 and 29 are the other two.
- **Source of the back input.** Bits 25 and 26 select it: 1 is a back buffer, and 2 is the result of an element with an even number. This number is two times the value of bits 23 and 24.
- **More elements.** The words `0x10` to `0x1C` are the elements 4 to 7. They have the same format, but no output.
- **Constants.** The words `0x20` to `0x5C` are two constants for each of the 8 elements. [3] tells the same for the first four elements. The decoder uses only the second constant, and only for `0x0AC`. All others are 0.
- **Two steps of one loop.** In `0x00164248`, the word of the outer loop has the mark of the middle loop. The two steps of 32 then add to 64. This gives the necessary addresses and the correct 144 turns.

### Chains

The data field of a generator is the number of cycles from the start of the run to its first access. `inferred` from the 42 configurations, which all agree with these rules:

- The first element of a chain gets its inputs at 0.
- Each element needs 3 cycles, so the next element of the chain gets its inputs at 3, and then at 6.
- An output comes 6 cycles after the inputs of its element, and 7 cycles for some of the [sums](#sums-of-the-elements). Thus a chain of three elements has its output at 12.

The emulator calculates these numbers and compares them with the data fields. A different value is a fault.

### Alias reduction

The two configurations `0x0016E468` and `0x0016E954` rotate two values, one on each side of the border between two subbands. The [sums](#sums-of-the-elements) of the row `0x00600890` are `inferred` from these facts:

- The program has eight factors with the scale 2^19 for front buffer 2, and eight with the scale 2^23 for front buffer 3. The elements shift their products by 19 and 23. The ratios of the factors are the eight coefficients of [6].
- Buffer 0 gets the value that came from buffer 2, and buffer 1 the one that came from buffer 3. The addresses of the copies before and after the run show this.
- With these addresses, the formula of [6] is C - D for buffer 0 and A + B for buffer 1.
- We calculated the factor that best removes the alias of a tone, with a filter of our own. For all eight pairs, the sign agrees with this formula.

### Stereo of the MP3 decoder

The configurations `0x00166E94` and `0x00167038` make the left and the right channel from the middle and the side. The [sums](#sums-of-the-elements) of the two rows `0xC0600100` are `inferred` from these facts:

- The program writes `0x5A827A` into the word that the elements read. This is 2^23 multiplied by the root of 1/2.
- The program copies the results of buffers 0 and 2 to the left channel, and the results of buffers 1 and 3 to the right one.
- The left channel is the sum, and the right one is the difference. `documented` [7], but only in words, and with a different sequence of the steps. If the side is 0, the two channels must be equal. Thus the right channel is the middle minus the side.
- The second configuration also multiplies one channel by two factors. The program has a different configuration that does only this step, with no sum.

No file has shown this step in the emulator, because a [silent MP3](../formats/silent-mp3.md) has no joint stereo.

### Ring of the filter bank

The filter bank keeps the last 16 time slots in each buffer, with 16 words for each slot. The start of the newest slot goes back by 16 each time, modulo 256.

For the window, the program writes `0x00630000` to word 5 of the four back generators. It writes `0xFF` in the place of the first address, and the start of the newest slot as the offset. The function is `inferred`: the address is `(offset + steps) AND 0xFF`.

We calculated the complete filter bank with the tables that the program puts into the VME. We used an impulse in the slots 0, 5 and 11:

| Rule | Largest error of the orthogonality |
|---|---|
| A ring of 256 words from 0 | 5 × 10^-6 in all slots |
| A ring of 256 words, with `0xFF` as the first address | 0.14 in all slots |
| No ring, or a ring of 512 words | 5 × 10^-6 in slot 0, 0.02 in slot 5 and 0.59 in slot 11 |
| A ring of 128 words | No sound in slots 0 and 5, and 0.07 in slot 11 |

The emulator accepts only this value of word 5 and only the ring of 256 words.

### Operations that are a guess

For eight operations, [more than one function agrees](#what-the-uses-tell-about-the-operations) with the program. The emulator calculates each function of that table that agrees:

- If all of them give the same result, the run uses it.
- If not, the emulator stops, and tells the operation, the two inputs and what we do not know.
- At its end, `psp` shows one warning for each of these operations, with the number of the runs.

Thus an unknown rounding or limit cannot change a sound without a message. Real sound can stop at these inputs:

| Code | The emulator stops |
|---|---|
| `0x1C4` | For -2^23 |
| `0x148` | If the front input is not the smaller one, with and without the sign |
| `0x0A8` | If the highest bit that the shift removes is 1, if the back input is negative, or if a rotation gives a different result |
| `0x0A0` | If the result does not fit in 24 bits |
| `0x0C0`, `0x0D0`, `0x0E0`, `0x0FC` | If no input is a mask, and the functions differ |

### What the uses tell about the operations

We calculated the inverse quantization outside the emulator, with whole numbers of 24 bits, the rules of this page and the tables of the program. We used 882 values and all 256 gains. The result agrees with `x^(4/3) * 2^((gain - 210) / 4) * 2^20`, with a maximum error of 1 or 0.02 %. We did not compare the results that are too large for 24 bits. Then we changed one function at a time:

| Code | Function that agrees | Other functions that also agree | Functions that do not agree | Label |
|---|---|---|---|---|
| `0x0AC` | The back input, shifted to the right by a constant. The sign fills the high bits, and the result goes to the smaller value | None that we know | A shift without the sign, with rounding, or to 0 | `inferred` |
| `0x020` | The sum of the two inputs. See the text after the table | None that we know | The difference | `inferred` |
| `0x1C4` | The magnitude of the back input | The magnitude of the sum or the difference with a constant, because the constants are 0 | The value with its sign, and a sum of magnitudes | `guess` |
| `0x148` | The smaller input | Signed or not signed. The front input alone changes only results that are too large | The larger input, AND, and the difference | `guess` |
| `0x0A8` | The back input, shifted to the right by the front input | With rounding, with or without the sign, and a rotation of 64 bits | A shift to the left | `guess` |
| `0x0A0` | The back input, shifted to the left by the front input | Each rule for a result that is too large | A shift to the right | `guess` |
| `0x0C0` | AND | The smaller input without a sign | OR, and the smaller input with a sign | `guess` |
| `0x0D0` | OR | The sum, XOR, the front input, the front minus the back, and the larger input without a sign | AND, the back minus the front, and the larger or smaller input with a sign | `guess` |
| `0x0E0` | XOR | The magnitude of the difference without a sign | The sum, OR, and the differences with a sign | `guess` |
| `0x0FC` | NOT | All bits 1 if the input is 0, and if not, 0 | The negative value, and 1 if the input is 0 | `guess` |

- **The uses are narrow.** `0x0D0` always has 0 as its back input. One input of `0x0C0` and `0x0E0` is always 0 or has all bits 1, and `0x0FC` gets only these two values. Thus the other functions of these four rows give equal results in this decoder.
- **Open for this decoder.** We do not know the rounding of `0x0A8`, and the result of `0x0A0` if it is too large. A loud or damaged file can show the second one.
- **`0x1C4` and the tables.** The two tables have 8,208 entries for the magnitudes, and nothing for negative indexes. The largest value of the format is 8,206.
- **`0x020` is not in the nine configurations.** Four others use it to add the overlap of the inverse transform: `0x001652B0`, `0x00165454`, `0x00165AE4` and `0x00165C88`. We calculated the transform and its window with the cosine table of the program. With the sum, a signal comes back with an error of 10^-6. With the difference, the error is 3.9.

**What [2] tells.** It gives the same function for `0x0A0`, `0x0AC`, `0x0D0`, `0x0E0` and `0x0FC`. For `0x0A8`, it gives a rotation of 64 bits, and for `0x0C0` the smaller input. It thinks that `0x020` is the same as `0x010`, which is a sum. It does not list `0x148` and `0x1C4`. The authors measured on a different model, so a console must give the answer.

## Differences between models

The authors of [2] and [3] measured on a PSP Slim. `documented` [2] Our first target is the PSP-1001.

An option of a different project uses a different code for the addition on the first model. `documented` [5] Thus the tables of [2] can be incorrect for the PSP-1001. A test on a console must give the answer.

## What we do not emulate

The emulator does the [operations](#operations) of the table. Each other operation, field or value is a fault that tells its offset. [Media Engine](media-engine.md#emulation) tells which commands of the DMA it accepts. All others are a fault.

## Open questions

For each test, use a PSP-1001 and invented data. Load an invented configuration from the Media Engine, run it, and read the buffers.

- **What does each operation code do?** Run each code with known inputs. Do the same test on a Slim, if there is one.
- **What do the operations of the [MP3 decoder](#mp3-decoder) do?** Use one element, one turn, no shift and no limit. The [subsequent table](#smallest-tests-for-the-mp3-decoder) has the inputs.
- **What are the delays of the VME?** Let a run read a word that it wrote some turns before. Do this for each distance from 1 to 16.
- **When does the accumulator start again?** Run a sum of products with three loops, and with each value of the bits 24 to 26 of word 4 of the back generator.
- **What is the function of bits 19 to 21 of word 5 of a generator?** Use an offset with each of the bits, and with none of them.
- **What does operation `0x10C` give?** Use inputs of the two signs, and also -2^23.
- **What are the fields of the words `0x60` to `0x68`?** Use one turn with the results 1, 10, 100 and 1000, and change one bit at a time.
- **Which words does the transform change?** Fill all buffers with a pattern before it.
- **Does a sum of elements round one time or four times?** Use four products with a half of the last bit each.
- **Which signs do the words `0x00600170` and `0x00600109` give?** Use one turn with the results 1, 10, 100 and 1000.
- **How does the VME round?** Multiply values whose exact product is half of the last bit, with positive and negative signs.
- **When does a result saturate?** Use inputs immediately below and above each limit.
- **How many bits does the accumulator have?** Add the largest product again and again, until the result is incorrect.
- **What does the unit for variable lengths do at the end of its data?** Give it less data than it needs. Read all registers and the output.
- **What does this unit do after an error?** Use a code that is not in the table. Read the registers, and then start it again with correct data.
- **Does the VME have two configurations?** Load two different ones with `0x08` between the loads. Read a word at `0x040F8000` after each of the commands `0x03`, `0x08`, `0x18` and `0x1D`.

### Smallest tests for the MP3 decoder

Each row selects one of the functions that [agree with the uses](#what-the-uses-tell-about-the-operations). If the result is a different number, the function is not in our list.

| Code | Back input | Front input | Results |
|---|---|---|---|
| `0x1C4` | -3, with the constants 0 and 0, then 10 and 0, then 0 and 10 | None | Always 3: magnitude. 7 or 13: magnitude with a constant |
| `0x1C4` | -2^23 | None | The limit of the magnitude |
| `0x148` | 22 | 3 | 3: the smaller input, or only the front input |
| `0x148` | 22 | 30 | 22: the smaller input. 30: only the front input |
| `0x148` | 22 | -1 | -1: signed. 22: not signed |
| `0x0A8` | 7 | 1 | 3: no rounding. 4: rounding |
| `0x0A8` | -8 | 1 | -4: with the sign. `0x7FFFFC`: without it |
| `0x0A8` | 1 | 48 | `0x010000`: rotation of 64 bits. 0: shift |
| `0x0A0` | 2^22 | 2 | 0: the high bits are lost. 2^23 - 1: limit |
| `0x0C0` | 5 | 3 | 1: AND. 3: the smaller input |
| `0x0D0` | 5 | 3 | 7: OR. 8: sum. 6: XOR. 3: front input. -2: difference. 5: the larger input |
| `0x0E0` | 5 | 3 | 6: XOR. 2: difference |
| `0x0FC` | 5 | None | -6: NOT. 0: a comparison with 0 |
| `0x0AC` | -5, with the constant 1 as the second one | None | -3: our function. -2: rounding, or to 0 |
| `0x020` | 5 | 3 | 8: sum |
| `0x020`, with a limit of 24 bits | 2^23 - 1 | 1 | 2^23 - 1: limit. -2^23: the high bits are lost |

## Sources

The licenses are those of the projects. We used only facts, and no code.

1. `mebooter.prx` of 1.50. See [kernel-start-1.50.md](kernel-start-1.50.md)
2. psp-media-engine-cracking-the-unknown, [`the-vme-bitstream-and-datapath.md`](https://github.com/mcidclan/psp-media-engine-cracking-the-unknown/blob/f921778663f0c72d929006bacba9f7d0390de49f/the-psp-virtual-mobile-engine/the-vme-bitstream-and-datapath.md). The license is MIT. The author marks many entries as not sure
3. The same project, [`vme-bitstream-v0.2.md`](https://github.com/mcidclan/psp-media-engine-cracking-the-unknown/blob/f921778663f0c72d929006bacba9f7d0390de49f/the-psp-virtual-mobile-engine/bitstream/vme-bitstream-v0.2.md#L5-L19) and [`vme-bitstream-v0.3.md`](https://github.com/mcidclan/psp-media-engine-cracking-the-unknown/blob/f921778663f0c72d929006bacba9f7d0390de49f/the-psp-virtual-mobile-engine/bitstream/vme-bitstream-v0.3.md#L15-L220)
4. MultimediaWiki, [ATRAC3plus](https://wiki.multimedia.cx/index.php/ATRAC3plus)
5. vme2-next-level, [`running.md`](https://github.com/Th6uD1nk/vme2-next-level/blob/26802c1daf943b57caf23328e183d41157e0f05f/doc/vmee/running.md#L166). The license is MIT. We read only its documents
6. M. Sieler and R. Sperschneider, [MPEG-Layer3, Bitstream Syntax and Decoding](https://mp3guessenc.sourceforge.io/MPEG%20Layer3%20Bitstream%20Syntax%20and%20Decoding.pdf), issue 1.2, 1997. Sections 4.3.11 and 4.3.12 have the stereo, the alias reduction and the filter bank
7. US patent 8,064,608, [Audio decoding techniques for mid-side stereo](https://patents.google.com/patent/US8064608B2/en). It tells the sum and the difference in the background and in the text about figure 2
