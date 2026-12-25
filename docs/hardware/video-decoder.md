# Video decoder

The PSP has a unit that decodes H.264 video. Only the Media Engine can use it, with the instructions of [Video registers](media-engine.md#video-registers). The unit decodes one macroblock (16 x 16 pixels) at a time, and the program of the Media Engine controls each step.

This page uses the video code of the Media Engine program in `mebooter.prx` 1.50. All facts are `inferred` from that code if there is no other label. The program of 2.50 uses the same register numbers: 234 for writes and 94 for reads. We compared only the numbers of 2.50, and did not read its code. No register was measured on a console.

We could not read the H.264 standard [1]. Thus each name from the standard on this page is a `guess`. Examples are "coded block pattern" and "CABAC".

## Registers

All numbers are hexadecimal.

### Groups

| Numbers | Group | Label |
|---|---|---|
| 0 | [Reset](media-engine.md#video-registers) | `inferred` |
| 2 | Position of the last complete macroblock. X is in bits 0 to 7, and Y is in bits 8 to 15 | `inferred` |
| EC to EF, FC | End of the picture, and the position that goes to the unit | `inferred` |
| 111, 112, 200 to 203 | Address and size of the input data | `guess` |
| 300 to 32F | [Entropy decoding](#entropy-decoding) | `inferred` |
| 330 to 33F | [Coefficients](#coefficients) | `inferred` |
| 350, 360 to 371 | [Bit reader](#bit-reader) | `inferred` |
| 400 to 41A | Size of the picture, weights, settings of the deblocking filter, and addresses of pictures | `inferred` |
| 430 to 482, 4FF | [Data of one macroblock](#data-of-one-macroblock) for the calculation of the pixels | `inferred` |
| 500 to 54F | [Motion vectors](#motion-vectors) | `inferred` |
| 580 to 58F | [Prediction modes](#prediction-modes) in a picture | `inferred` |

### Ready bits

Bit 0 of 14 registers is 1 when a part of the unit is ready. The program reads the register 4,096 times at most. If the bit stays 0, the program records an error with its own number.

| Register | Error | Register | Error |
|---|---|---|---|
| 200 | 13 | 360 | 7 |
| 300 | 1 | 361 | 8 |
| 301 | 3 | 370 | 9 |
| 330 | 2 | 400 | 10 |
| 331 | 4 | 500 | 14 |
| 350 | 6 | 502 | 16 |
| 580 | 11 | 581 | 12 |

The other errors do not come from a ready bit:

- 17: register 2 does not get to the last macroblock.
- 18: register 337 is not 0 after a macroblock.
- 19: a value in a header is out of its range.
- 21: the number of macroblocks does not agree with the size of the picture.

### Bit reader

| Number | Access | Function |
|---|---|---|
| 350 | R/W | Mode: 1 to read headers, 2 for the data of a slice, 0 for the end |
| 360 | R/W | Write N to read N bits |
| 361 | R | Bit 0 is 1 when the result is ready |
| 362 | R | The bits |
| 363 | R | An error, or the end of the data. We do not know which one |
| 370, 371 | R | Read one byte |

The program reads all headers with it. It calculates the values with a variable length itself.

### Entropy decoding

The program gives the data of the macroblocks on the left and above, and starts the unit with 0 in register 32F. Then it reads the results from the same numbers. The meaning of the fields comes from what the program does with the results. The names are a `guess`.

| Write | Contents |
|---|---|
| 302 | A counter of macroblocks |
| 303 | The field bit of the macroblock above, if the program does not write 304 and 305 |
| 304, 305 | The field bits of the macroblocks on the left and above |
| 306 to 30C | Macroblock on the left: bit 1 of its flags, skip bit, type (6 bits), coded block pattern (6 bits), prediction mode of the color (2 bits), and two values from 30A and 30B of its results |
| 30D to 313 | The same for the macroblock above |
| 314 to 318 | One more macroblock, probably the previous one: bit 1 of its flags, skip bit, type, coded block pattern, and change of the quantizer (6 bits with a sign) |
| 319 to 325 | Two more neighbors, only for pictures with pairs of macroblocks |
| 326 | 16 words, one after the other: 8 for the left and 8 for above. Probably the differences of motion vectors |
| 327 | The same for the two more neighbors |

| Read | Contents |
|---|---|
| 302 | Bit 0: skip. Bit 1: field |
| 303 | Type of the macroblock, 6 bits |
| 304 | Coded block pattern, 6 bits |
| 305 | Change of the quantizer, 6 bits with a sign. The program adds it to the last quantizer, and corrects the sum by 52 into the range 0 to 51 |
| 307, 308 | 64 bits for the [prediction modes](#prediction-modes) |
| 309 | Prediction mode of the color, 2 bits |
| 30A, 30B | 16 bits and 32 bits, which are inputs for the next neighbors. Probably reference indices |
| 311, 313, 316, 317, 319 to 31B, 321, 323, 326, 327, 329 to 32B | 32 bits each. Probably the differences of motion vectors. The program keeps two sets of 8 words for the neighbors |
| 32F | The program reads it last, and does not use the value |

If the skip bit is 1, the program does not read the numbers from 303 to 32B. It uses 0 for them.

The unit uses the differences of motion vectors, the change of the quantizer and the skip bits of neighbors. We think that only CABAC needs these values. `guess` The program also reads a header bit that selects one of two types of entropy decoding.

### Coefficients

- The program writes two words of the left neighbor to 330 and 331, and two words of the neighbor above to 332 and 333. For pairs of macroblocks, it also writes 334 to 337. A write of 0 to 33F starts the unit.
- After that, it reads two words from 332 and 333, and keeps them for the next neighbors. They are probably flags of the blocks with coefficients. `guess`
- A read of 336 gives 1 at the last macroblock of a slice.
- A read of 337 that is not 0 is error 18.
- The program puts the low 16 bits of 333 and four bits for each neighbor into 481. Then it writes 1 to 4FF.
- **The program never reads a coefficient.** They stay in the unit.

### Data of one macroblock

| Number | Contents |
|---|---|
| 430 | X in bits 0 to 7, Y from bit 8, and flags from bit 16 for the limits of the picture |
| 431 | Prediction mode or motion type of the macroblock. Bit 16 is a flag |
| 432 | Coded block pattern |
| 433 | Five quantizers of 6 bits: this macroblock in bits 0 to 5, and four neighbors |
| 434 | Bit 0 is the field bit of this macroblock. Bits 1 to 4 are those of four neighbors |
| 436, 437 | Results of the [prediction modes](#prediction-modes) |
| 440, 441 | Reference indices, probably one register for each direction |
| 442 to 449, 452 to 459, 462 to 469, 472 to 479 | Results of the [motion vectors](#motion-vectors), 32 words |
| 43F, 44A to 44C, 45A to 45C, 46A to 46C, 47A to 47C | Weights. Without weights, the value is `0x101` |
| 480 | Two flags for each of four neighbors |

### Motion vectors

- The program writes the type of the macroblock, the differences and the motion words of the neighbors to 501 to 523. For direct mode, it calculates 32 words itself and writes them to 524 to 543. 544 and 545 have maps of reference indices, and 546 has a mask of the blocks in direct mode.
- A write to 54F starts the unit. The values 0, 1 and 2 occur. We do not know the difference.
- The results are 32 words, from 503 to 522, and the reference indices, from 523 to 52D. The program copies them to the data of the macroblock.

### Prediction modes

The program writes the modes of the neighbors to 580 and 581, the 64 bits of the entropy decoding to 582 and 583, and flags to 584. A write of 0 to 585 starts the unit. The results go to 436 and 437.

## Behavior

| Work | Who does it | Label |
|---|---|---|
| Headers, order of the pictures and lists of reference pictures | Program | `inferred` |
| Entropy decoding, motion vectors and prediction modes | Unit, with the data of the neighbors from the program | `inferred` |
| Transform, prediction of the pixels and deblocking filter | Unit | `inferred`: the program reads no coefficient and no pixel, and does not use the [VME](vme.md) |

The program has code for pairs of macroblocks, for weights and for pictures that use two directions.

### Output

A decoded picture is in 8 buffers. `inferred` from `mpegbase.prx` 2.50, which examines the size of each one.

- Four buffers have 1/4 of the brightness each: 64 bytes for each macroblock.
- Four buffers have 1/4 of the color each: 32 bytes for each macroblock.

JPCSP also has 4 buffers for the brightness and 4 for the color. In its description, the even and odd lines are in different buffers, and also the left and right 16 pixels of each 32 pixels. The two color values of a pixel pair are adjacent. `documented` [2], but we did not examine this. The [color conversion](display.md#color-conversion) of the main CPU is a different unit.

### Errors

1. After an error of a ready bit, command 2 of the Media Engine gives -8. `inferred` from the program, and from a run of the emulator with error 13. The program can also give -3. We do not know when.
2. `videocodec.prx` changes the number: -1 is `0x806201FE`, -2 is `0x80620002`, -3 is `0x80628001`, and -4 or less is `0x80628002`. `inferred` from `videocodec.prx` 2.50
3. The function of the movie library that decodes a picture gives this error to its caller with no change. It does not convert the picture, and does not write the number of pictures. Thus the old pixels stay on the screen. `inferred` from `mpeg_vsh.prx` 2.50
4. The menu of 1.50 continues after such errors. `inferred` from a run of the emulator with the [option](media-engine.md#option-for-the-video-unit)

## What we do not emulate

The unit does no work. See the [option](media-engine.md#option-for-the-video-unit).

## Open questions

- **Are the names of the fields correct?** Read clauses 7 to 9 of the standard [1], and compare them with this page.
- **What do the registers contain after a macroblock?** Decode a video of our own on a console, and read all numbers after each start.
- **What are the addresses in 403 to 41A?** Decode two pictures of our own on a console. Change one register, and find the change in the memory.
- **Which pixels are in each of the 8 buffers?** Decode a picture on a console that has a different color in each line and column.
- **What do the values 0, 1 and 2 of 54F select?** Write each one on a console with the same inputs, and compare the results.
- **Does each write to 326 and 327 go to the next word?** Write 16 different words on a console, and compare the results with those of 16 equal words.
- **When does the program give -3?** Read its function after the last macroblock, or give it a video with a missing reference picture on a console.
- **What does a game do when each picture gives an error?** Start games in the emulator with the option `--video-never-ready`.

## Sources

1. ITU, [H.264](https://www.itu.int/rec/T-REC-H.264). We did not read it. The file did not load
2. JPCSP, [`sceVideocodec.java`](https://github.com/jpcsp/jpcsp/blob/master/src/jpcsp/HLE/modules/sceVideocodec.java)
