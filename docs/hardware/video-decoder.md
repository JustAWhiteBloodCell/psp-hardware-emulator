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
| 111, 112, 200 to 203 | [Address and size of the input data](#input-data) | `inferred` |
| 300 to 32F | [Entropy decoding](#entropy-decoding) | `inferred` |
| 330 to 33F | [Coefficients](#coefficients) | `inferred` |
| 350, 360 to 371 | [Bit reader](#bit-reader) | `inferred` |
| 400, 401 | [Size and layout of the picture](#size-and-layout) | `inferred` |
| 402 to 416 | Weights, settings of the deblocking filter, and addresses of older pictures | `inferred` |
| 417 to 41A | [Addresses of the new picture](#output) | `inferred` |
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

### Size and layout

| Number | Contents |
|---|---|
| 400 | A write gives the width in macroblocks in bits 0 to 7, and the height in bits 8 to 15. A read gives the ready bit |
| 401 | Bit 0: one field. Bit 1: the second field. Bit 2: pairs of macroblocks |

### Input data

The unit reads the stream from the memory itself. The program sends an address and a size, and the unit finds the parts of the stream in it.

| Number | Contents | Label |
|---|---|---|
| 111 | Bits 16 to 22 are bits 22 to 28 of the address of a memory window. The window has 4 MiB | `inferred` from `0x841B0` and `0x83FFC` |
| 112 | 1.50 writes 1, and 2.50 writes 0. The program uses the same value to calculate the addresses of pictures, but not the address of the stream | `inferred` from `0x84098` |
| 200 | Address of the stream. A read gives the ready bit | `inferred` from `0x841C4` |
| 201 | Number of blocks of 16 bytes. The program adds 8 to it, and then makes it a multiple of 8 | `inferred` from `0x83784` |
| 202 | Always 1 | `inferred` from `0x8379C` |
| 203 | Always 0. We think that this write starts the unit | `guess` |

The register for the address has its bits in a different sequence. `inferred` from the calculation at `0x8404C`

| Bits of register 200 | Bits of the address |
|---|---|
| 0 to 4 | 4 to 8 |
| 5 | 19 |
| 6 to 15 | 9 to 18 |
| 16, 17 | 20, 21 |
| 18 | 1 for the window, 0 for the local RAM of 2 MiB |

A real stream shows that this is correct: with these rules, all fields of the headers of a game on 2.50 have usual values. `inferred` from our run

### Bit reader

| Number | Access | Function |
|---|---|---|
| 350 | R/W | Mode: 0 finds the next part of the stream, 1 reads its header, 2 is for the data of a slice |
| 360 | R/W | Write N to read N bits. The program writes 0 after each header. We do not know why |
| 361 | R | Bit 0 is 1 when the result is ready |
| 362 | R | The bits |
| 363 | R | An error, or the end of the data. We do not know which one |
| 370 | R | Bit 0 is 1 when the unit found a part |
| 371 | R | The first byte of this part. Its low 5 bits are the type |

The program reads all headers with it. It calculates the values with a variable length itself.

- **Start of a part.** The program never looks for it. Thus the unit finds it. `inferred` from `0x84678` Each part in the stream of the game starts after the bytes 0, 0 and 1. `inferred` from our run
- **Additional bytes.** The unit removes a byte with the value 3 after two bytes with the value 0. The program has no code for this. The headers of the game contain one such byte. Without it, all fields have usual values. `inferred` from our run
- **End of a part.** Two bytes with the value 0 and then a byte below 3 are not in a part, so the emulator stops there. The next bits are 0, 363 gives 1, and there is a warning for each read and each write of 0 to 360 after that. This is a `guess`.

The first video of the game has these values: profile 77, level 21, 480 x 272 pixels, one reference picture, and no pairs of macroblocks. The bit for the type of entropy decoding is 1. `inferred` from our run

#### Reads after the end of a part

`P` reads 363 in only one function, which reads a number of variable length. It does this only after 25 bits with the value 0, and 1 then gives error 19. `inferred` from `0x84120` of 2.50 and `0x8833BE64` of 6.61

A game on 6.61 read after the end of a part two times, each time after the user stopped a video. This gave 6 warnings. All facts here are `inferred` from the code of 6.61 and from this run:

1. The function at `0x883399E4` stops the decoder. It also clears a flag at `0x0018BDC0` in the local RAM. This flag tells that the stream has two delays in each part of type 6.
2. The main CPU sends one more picture of the old video. `P` reads its part of type 6 without the two delays, so each later field starts 14 bits too early.
3. The incorrect fields select more data than the part has. `P` reads up to 23 bits after the end.
4. `P` stores the bits only as the time of the picture. It does not read 363, and it finds no error. Then it decodes the picture from the next part, which is complete.

Thus the firmware causes these reads, and the zeros change no pixel. A console can give different bits here, and then the time of this one picture is different.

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

The program writes four addresses for each picture, in the [form of the unit](#input-data). Each one is for two buffers. The second buffer is 512 KiB after the first one. `inferred` from the addresses that the driver of 2.50 gives to the color conversion for the same picture

| Number | Contents of the two buffers |
|---|---|
| 417 | Brightness of the even lines |
| 418 | Brightness of the odd lines |
| 419 | Color of the even lines |
| 41A | Color of the odd lines |

- The first buffer has the left 16 pixels of each 32 pixels, and the second one has the right 16 pixels.
- A buffer has columns with a width of 16 bytes. All lines of one column come before the next column.
- The two color values of a pixel pair are adjacent. The blue value is the first one.

`inferred` from our run: a game on 2.50 shows its video correctly with these rules. JPCSP describes the same division for the brightness. `documented` [2] For the color, it disagrees: there, the two buffers of a pair have the same half and different lines. See [Picture buffers](display.md#picture-buffers). The [color conversion](display.md#color-conversion) of the main CPU reads these buffers.

### Errors

1. After an error of a ready bit, command 2 of the Media Engine gives -8. `inferred` from the program, and from a run of the emulator with error 13. The program can also give -3. We do not know when.
2. `videocodec.prx` changes the number: -1 is `0x806201FE`, -2 is `0x80620002`, -3 is `0x80628001`, and -4 or less is `0x80628002`. `inferred` from `videocodec.prx` 2.50
3. The function of the movie library that decodes a picture gives this error to its caller with no change. It does not convert the picture, and does not write the number of pictures. Thus the old pixels stay on the screen. `inferred` from `mpeg_vsh.prx` 2.50
4. The menu of 1.50 continues after such errors. `inferred` from a run of the emulator with the [option](media-engine.md#option-for-the-video-unit)

## What we emulate

- The input data and the bit reader for headers. All parts are ready immediately.
- A reset removes the input data. This is a `guess`. It does not remove the older pictures. `P` of 2.50 writes 1 and 0 to number 0 after each picture, also in the middle of a video, and the next picture uses the older ones. `inferred` from a run with 3,220 pictures
- The unit reads each byte of the stream when it needs it. The hardware possibly reads more bytes earlier. This is important only if a program changes the stream at that time.
- Pictures, with a [decoder of the host](#decoder-of-the-host). Without one, the first picture stops the machine.
- The [output](#output) into the 8 buffers.
- An interlaced picture and an unknown number stop the machine.
- With the [option](media-engine.md#option-for-the-video-unit), the unit does no work.

## Decoder of the host

`P` is the program of the Media Engine. It controls the unit one macroblock at a time. But it uses only a small number of the values that it reads, and the bytes of the stream are in the memory. Thus a decoder for complete pictures can do the work. `psp-core` has no decoder, and it only has the interface `VideoDecoder`. The program `psp` uses a [library](../design.md#video-library).

- The decoder gets the bytes of one picture with all its headers. It gives the brightness and the two colors of this picture immediately.
- A decoder that gives its pictures later, or in the order of the display, must solve this itself. If it cannot, it tells the unit, and the machine stops.
- An error in the stream is not a stop. The unit gives it to `P`.
- **No key picture.** A picture before the first key picture is an error, because it refers to older pictures that nobody has. A stream that starts with a different picture has errors until its first key picture. We do not know what the hardware does. `guess`
- **Hidden errors.** The library does not find each error in a damaged stream, and the unit then tells `P` that the picture is good. This is probably different from the hardware. `guess`

### Emulation with a decoder

When `P` starts the data of a slice, the unit takes all bytes from the end of the last picture to the end of this slice.

- **No decoder.** The first picture stops the machine.
- **One slice.** `P` permits only one slice for each picture. `inferred` from `0x87090` A slice that does not start at macroblock 0, and a later slice behind the first one, stop the machine.
- **Old data.** The end of an older and larger picture can be behind the slice, in the same data. The unit does not use it. `inferred` from our run of a game on 2.50
- The limit of 1 MiB for one picture is our own.

The program then starts each macroblock with a write to 33F, and the unit counts these writes. At the last one, the decoder makes the complete picture, and the unit writes it into the 8 buffers.

| Number | The unit gives |
|---|---|
| 2 | The position of the last macroblock |
| 336 | 1 after the last macroblock |
| 337 | 1 after an error of the decoder. The buffers then do not change |

- The hardware writes each macroblock when it is ready, and the emulator writes all of them at the end. A program that reads the picture earlier sees old pixels.
- The hardware probably gives an error at the macroblock that has it. The emulator gives it at the last one. `guess`
- A picture that is not complete stops the machine, because later pictures can refer to it.

### Values that are not real

`P` reads the types, the data for the neighbors, the motion vectors and the prediction modes of each macroblock. A decoder for complete pictures does not give them. The unit gives 0 for 302 to 32F, 332, 333, 33F, 503 to 52F, 582 to 585 and 58F.

- `P` uses these values to calculate other inputs for the unit, and to select which inputs it writes. `inferred` from its code, and from a run of 643 pictures in which each value was 0
- No decision with these values goes to an error of `P`. `inferred` from the program of 6.61. In a trial, we followed the values through its registers and its memory for 271 pictures of a game. The [errors](#ready-bits) 17 to 21 do not use them. The trial did not follow copies by DMA.
- The unit ignores the numbers that `P` calculates from them.
- There is one warning for each picture. A different program that uses the values does not operate correctly.

### Saved state of a video

A decoder of the host has its own state, and a [saved state](../design.md#saved-states) cannot contain it. Thus the unit keeps the bytes of all pictures since the last key picture (type 5), and the state contains them. A key picture refers to no earlier picture.

- After a load, or after a failure of the decoder, the decoder forgets all pictures. At the next picture, it decodes the kept ones again, and then the new one. In a trial with a video of a game, this needed 32 ms at most, for 17 pictures and 137 KiB.
- The unit also keeps the parameters (types 7 and 8) that came before the key picture, because a stream can have them only once.
- The limit is 4 MiB. After that, the video continues with a warning. A state of this time stops the machine at the next picture that is not a key picture.
- A [reset](#what-we-emulate) of the unit does not change these bytes. After a sleep of the console, the unit is new, and it has no pictures.

## Open questions

- **Which errors does the hardware find in a damaged stream?** Change one byte of a stream of our own on a console, and read number 337 after each macroblock.
- **Can a program decode two videos at the same time?** The unit gives all pictures to one decoder, so the two videos would use the wrong older pictures. Look for a program that changes between two streams, and compare the addresses in 403 to 416 for each picture.

- **What is behind the last byte of a slice?** The size of the data is a multiple of 128 bytes, so there can be old bytes with no start code. The decoder gets them as a part of the slice. Compare the size of the stream with the size in 201.
- **What does a write of 0 to 360 do?** Read a header on a console with it and without it, and compare the results and number 363.
- **What does 363 contain at the end of the data?** Read more bits than a part has on a console.
- **What does 112 change?** Decode the same picture with 0 and 1 on a console, and compare the memory.
- **Are the names of the fields correct?** Read clauses 7 to 9 of the standard [1], and compare them with this page.
- **What do the registers contain after a macroblock?** Decode a video of our own on a console, and read all numbers after each start.
- **What are the addresses in 403 to 416?** Decode two pictures of our own on a console. Change one register, and find the change in the memory.
- **Is the layout of the 8 buffers correct in all details?** Decode a picture on a console that has a different value in each pixel, and compare the memory.
- **When does the unit write a macroblock?** Read the buffers on a console after each macroblock.
- **What do the values 0, 1 and 2 of 54F select?** Write each one on a console with the same inputs, and compare the results.
- **Does each write to 326 and 327 go to the next word?** Write 16 different words on a console, and compare the results with those of 16 equal words.
- **When does the program give -3?** Read its function after the last macroblock, or give it a video with a missing reference picture on a console.
- **What does a game do when each picture gives an error?** Start games in the emulator with the option `--video-never-ready`.

## Sources

1. ITU, [H.264](https://www.itu.int/rec/T-REC-H.264). We did not read it. The file did not load
2. JPCSP, [`sceVideocodec.java`](https://github.com/jpcsp/jpcsp/blob/00ac4d6daedd89c0492093ae83fb0d3d819af414/src/jpcsp/HLE/modules/sceVideocodec.java#L303-L412)
