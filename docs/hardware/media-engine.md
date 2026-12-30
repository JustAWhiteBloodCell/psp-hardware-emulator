# Media Engine

## Summary

The Media Engine is the second CPU of the PSP, with a coprocessor for sound and video, the [VME](vme.md). The CPU is an Allegrex, as the main CPU. The kernel of 1.50 starts it and waits for its answer with no time limit. We did not verify these facts on our console.

[Design](../design.md#second-cpu) tells how the emulator runs this CPU.

The facts have these sources, if a row gives no other label:

- **Static.** `inferred` from the code of `mebooter.prx` and `me_wrapper.prx` of 1.50, and from the program for the Media Engine in `mebooter.prx` [1].
- **Run.** A temporary copy of the emulator with a second CPU ran this program. The copy is not in this repo. It used [invented answers](#invented-answers-in-the-run).

## Differences from the main CPU

- Coprocessor 0 register 22 reads 1. The main CPU reads 0. See [cpu.md](cpu.md).
- The CPU has an FPU, but no VFPU. PSPTEK gives a VFPU only for the main CPU. `documented` [2], "Processors" The program of 1.50 has no VFPU instruction.

The emulator stops at a VFPU instruction of the Media Engine.

## Memory

| Physical address | Contents | Shared with the main CPU |
|---|---|---|
| `0x00000000` to `0x001FFFFF` | Local RAM of 2 MiB. The program keeps its data and its stack here. `documented` [2] | No |
| `0x040FF000` | [DMA of the VME](#dma-of-the-vme). The main CPU has graphics memory at this address | No |
| `0x08000000` | Main RAM. The program runs from `0x08380000` | Yes |
| `0x1FC00000` | Shared RAM. The reset vector is here | Yes |

The main CPU has its scratchpad at `0x00010000`. For the Media Engine, this address is in the local RAM.

## Registers

| Address | Function | Shared with the main CPU |
|---|---|---|
| `0x1C000000` to `0x1C000044` | [Memory protection](memory-protection.md) | Probably not. See [Private registers](#private-registers) |
| `0x1C100040` | Memory size. The start code writes the two bits that the main CPU read there | Yes |
| `0x1C100044` | A write of 1 sends interrupt 31 to the other CPU | Yes |
| `0x1C100048` | Semaphore. The Media Engine uses bit 1. See [sysreg.md](sysreg.md#two-cpus) | Yes |
| `0x1C100050` | Clocks. The program writes `0x07` and `0x27` | Probably not. See [Private registers](#private-registers) |
| `0x1C200000` | [Clock ratio](#clock). 2.50 also writes it at the start of an exception | Probably not |
| `0x1C200004` | Ratio of the bus clock. The program reads it before it waits. 6.61 also [writes it](#clock) | Yes |
| `0x1C300000` to `0x1C300008` | [Interrupt controller](interrupts.md) | Probably not |
| `0x1CC00010` | VME reset. The start code writes 1 and waits until the register does not read 1. `documented` [2]: it reads `0xFFFFFFFF` during the reset, and then 0 | No. `documented` [2] |
| `0x1CC00030`, `0x1CC00040`, `0x1CC00070` | Unknown. The start code writes 8, 2 and 1 | No. `documented` [2] |

### Private registers

The Media Engine writes values to these registers that stop the main CPU, if the two CPUs share them:

- **Memory protection.** It writes 0 to `0x1C000000`. The kernel then cannot use its own memory.
- **Clocks.** It writes `0x07` to `0x1C100050`. The clocks of the NAND, KIRK and the display are then off. No module of the main CPU sets them again in our run.
- **Interrupts.** It writes 0 to the mask at `0x1C300008`. The main CPU then gets no interrupt.

Thus we think that each CPU has its own registers at these addresses. `inferred` from the program. A second possibility for `0x1C100050` is that a CPU can change only some bits.

### Memory of the VME

[VME](vme.md#memory) has the addresses of the buffers. The CPU reads and writes each word with 32 bits.

- The address of a word in the DMA is its offset from `0x04000000`, divided by 4. Thus `0x0000` to `0x1FFF` are the first four buffers, and `0x8000` to `0x9FFF` are the other four. `inferred` from the program: its copies use steps of `0x800` for the same data that the CPU then reads in steps of `0x2000` bytes
- The bits 24 to 31 of a read are the sign of the word. `guess` The tables of the program have this form, but no code shows the result of a read. Write `0x00800000` on a console, and read it

### DMA of the VME

The base address is `0x040FF000`. The program uses it through `0x440FF000`, with no cache. [VME](vme.md#dma-commands) has the commands that the sound decoder uses. This table has the values from the start of the program and from the sound decoder.

| Offset | Access | Values in the run | Function |
|---|---|---|---|
| `0x00` | R/W | `0x9B`, and in 6.61 also `0x82`, `0x88` and `0x90` | [Control](#control-register). The program waits until bit 9, 11 or 12 is 0 |
| `0x04` | W | `0x0001031B`, `0x0000031B` | Bit 16 is probably a time setting for the clocks. After a change of a clock, the program compares the clock of the bus with the one of the CPU, and selects one of the two values. `inferred` from `meimg.img` of 2.50 at `0x88300504` The setting changes no transfer in the emulator |
| `0x08` | W | `0x1D`, `0x21`. [VME](vme.md#dma-commands) has the other ones | Command. A write starts a transfer |
| `0x10` | W | `0x40177430` | An address in the local RAM or in the main RAM. The program sets bits 29 to 31 to 2, so the access has no cache |
| `0x14` | W | `0x7FF` | The number of units in a line, minus 1. The high 16 bits are the number of lines, minus 1 |
| `0x18` | W | 0 to `0x1800`, and `0x8000` to `0x9800`, in steps of `0x800` | The address of a [word](#memory-of-the-vme) in the VME |
| `0x1C` | W | 0, `0x0E`, `0xE0` | More buffers for a fill |
| `0x20` | W | 0, 4 | The bytes from the start of a line in the RAM to the start of the next line |
| `0x24` | W | 3, `0xFFFE` | The number of words in a row of the VME, minus 1 |
| `0x28` | W | 0, `0x00010800` | Bits 0 to 15: the step between two words of a row. Bits 16 to 31: the step between two rows |
| `0x2C` | W | `0x4000` | The value of a fill |

Offset `0x1C` has a value other than 0 only during a fill. Bits 1 to 3 are for the buffers 1 to 3 of the first group, and bits 5 to 7 for the ones of the second group. A fill then writes the same block in each selected buffer. `inferred` for `0x0E` from the [result of the unit for variable lengths](#unit-for-variable-lengths), and `guess` for the other values. In all 188 fills of the trial, the block was in buffer 0 of the group that the bits select. Do such a fill on a console, and read all buffers.

The end of a transfer sets bit 5 of `0x1C300004`. The program reads this bit in a loop.

#### Control register

The program of 1.50 writes only `0x9B`, at its start. The program of 6.61 also writes to this register after the end of a transfer. `inferred` from `meimg.img` of 6.61 at `0x88312A88`:

1. It switches interrupt 5 on in the mask, and stops the CPU with `halt` until the interrupt.
2. It waits until bit 9, 11 or 12 is 0. The type of the transfer selects the bit.
3. It writes `0x80` and the same bit, moved down by 8: `0x82`, `0x88` or `0x90`.

`0x9B` is `0x80` with the bits 0, 1, 3 and 4. Thus bits 1, 3 and 4 have a relation to the busy bits 9, 11 and 12. It is a `guess` that the last write tells the DMA that the program saw the end.

#### Copies with lines

The commands `0x50`, `0x58`, `0x5A` and `0x5B` have lines in the RAM and rows in the VME. The other registers have the same function as for command `0x40`.

- `0x50` copies to the VME. The program writes the data cache back to the RAM before it. `inferred` from the `cache` operation `0x1B` before each call that we read
- `0x58` copies from the VME. The program makes the data cache invalid after it. `inferred` from the `cache` operation `0x19` after each call that we read
- `0x5A` copies from the VME, and each unit in the RAM has 16 bits. `inferred`: the function multiplies the step between the lines by 2, and by 4 for `0x58`
- The address for `0x5A` can be a multiple of 2 that is not a multiple of 4. The second channel of the sound starts 2 bytes after the first one. `inferred` from the two addresses of a frame in the trial
- Bit 3 of these commands is 1 for a copy from the VME. `inferred` The commands `0x48`, `0x4C` and `0x52` also agree. The trial did not use them, but the MP3 decoder uses [`0x48`](vme.md#dma-commands)
- Word N of the copy has the address `start + (N % words) * step + (N / words) * step between rows`. N continues in the next line of the RAM. `inferred`: with 4 words, a step of `0x800` and a step of 1 between rows, the data uses the same part of four buffers. No other sequence of these values stays in the buffers
- With the two steps 0, the copy repeats one word. The program makes the RAM 0 in this manner, with the address `0x9C00`, which has a table that starts with 0. `inferred`
- The step between lines is from start to start. `inferred`: the output of the sound has lines of one sample with a step of 4 bytes, for two channels of 16 bits
- `0x5A` gives the low 16 bits of a word, with no saturation. `guess` Copy `0x7F8001` with `0x5A` on a console
- `0x5B` copies from the VME, and each unit in the RAM has 8 bits. `inferred` from two facts in the program of 1.50: its function does not multiply the step between the lines, and after a copy of 896 units, the program makes 896 bytes of the data cache invalid. The program of 6.61 gives a third fact. The menu entry "Internet Radio" copies 2,058 units to `0x001B6680`, and a different buffer of the same start is at `0x001B6F80`. Units of 16 bits would go into this buffer, and units of 8 bits do not
- `0x5B` gives the low 8 bits of a word. `guess` In the calls that we read in 1.50, and in the 4 calls of "Internet Radio" of 6.61, the program only fills the RAM with 0, so they do not show this. The emulator gives a warning if a word is not 0. Copy `0x123456` with `0x5B` on a console, and read the byte

### Video registers

Two instructions of the Media Engine use the registers of a video unit. The main CPU does not have them.

| Instruction | Bits | Function | Label |
|---|---|---|---|
| `mtvme` | `0xB0E00000`, with the register in bits 16 to 20 and the number in bits 0 to 15 | Write a CPU register to a video register | `documented` [3] |
| `mfvme` | `0x68E00000`, with the same fields | Read a video register | `documented` [3] |

A different source reads the fields differently: bits 16 to 20 select a bank, and are not a CPU register. `documented` [4] The program of 1.50 puts 1 or 0 into register 2 immediately before `mtvme` with register 2. Thus we use the first source, but the two do not agree. A test on a console must give the answer.

The program of 1.50 uses 244 numbers, from 0 to `0x585`. `inferred` No source gives their functions. The page [Video decoder](video-decoder.md) has what we know from the program.

- Number 0 is a reset. The program writes 1, waits, and writes 0. Between the two writes, it switches bit 7 of `0x1C100050` on and off, and sets and clears bit 1 of `0x1C100054`. `inferred`
- Command 9 uses only number 0. Command 2 uses all 244 numbers. No other command uses the unit through direct calls. We did not follow calls through a register. `inferred`
- The unit probably decodes video. `documented` [5], but that source also only thinks so.

### Unit for variable lengths

This unit reads the codes of the sound data, and writes the values into the VME. It has the base address `0x04100000`, and the program uses it through `0x44100000`. The program describes each code table with 20 bytes, and it copies these bytes to the registers.

| Offset | Access | Function | Label |
|---|---|---|---|
| `0x00` | R/W | A write starts the unit: `0x000105C1` or `0x000106C1`. For a read, bit 0 is 1 while it works, and bit 1 is 1 after an error. The program then writes the value that it read, without bit 1 | `inferred` |
| `0x04` | W | The number of values | `inferred` |
| `0x08` | W | The number of symbols in a group: 1, 2 or 4 | `inferred` from the tables |
| `0x0C` | W | The number of values in a symbol: 1, 2 or 4 | `inferred` from the tables |
| `0x10` | W | The bits of a value in the symbol: 1 to 6 | `inferred` from the tables |
| `0x14` | W | The bits of the longest code: 3 to 12 | `inferred` [7] |
| `0x18`, `0x2C` | W | Always 0 | Unknown |
| `0x1C` | W | The address of the data | `inferred` |
| `0x20` | R/W | The position of the next bit in the data. The unit changes it if there is no error | `inferred` |
| `0x24` | W | The address of the symbols, with one byte for each value of the longest code | `inferred` [7] |
| `0x28` | W | The address of the code lengths, with one byte for each symbol | `inferred` [7] |
| `0x30` | W | The address of the result: `0x44000000`, plus 4 for each value before it | `inferred` |
| `0x3C` | W | Always `0x2000`, which is the size of a buffer | `inferred` |

A source has names for most of these registers, but many have a question mark. `documented` [6]

**The codes**

1. A group with more than one symbol starts with one bit. If it is 0, all values of the group are 0, and the group has no symbols. A group with one symbol does not have this bit. `inferred` from the data format in [8]
2. A code starts at the highest bit of a byte. The unit uses the next bits, as many as the longest code has, as the index of the symbol. Then the length of this symbol tells how many bits the code has. `inferred` [7]
3. The first value is in the low bits of the symbol. `inferred` from the data format in [8]
4. With `0x000105C1`, the highest bit of each value is its sign. With `0x000106C1`, a value has no sign, and one more bit follows the symbol for each value that is not 0. If it is 1, the value is negative. The bits have the sequence of the values. `inferred` from the data format in [8]. The tables agree: only the ones for `0x000105C1` have symbols that need a sign

**The result.** Value N is in buffer `N % 4` of the first group, at the word `N / 4`. `inferred`: if a part of the sound has no codes, the program fills the same part of the four buffers with 0, and uses one quarter of the number of values.

All 112 tables of the program agree with this page: each symbol has the correct number of indexes for its length, and each symbol has sufficient bits for its values.

The program has no time limit for bit 0. After an error it gives -1, but the decoder of a sound frame continues with the next part.

## Behavior

### Start

1. The main CPU copies the start code to `0x1FC00040`. It writes the two lower bits of `0x1C100040` into this code.
2. It unpacks the data to `0x08300000` and the program to `0x08380000`. Each one is a gzip file in `mebooter.prx`.
3. It writes -3 to `0x1FC00700`.
4. It sets the reset bit of the Media Engine, switches its clock on, and then clears the reset bit.
5. The Media Engine starts at `0x1FC00000`. The code of `exceptionman` reads register 22 there. On the Media Engine, it jumps to `0x1FC00040`.
6. The start code clears the caches, resets the VME and jumps to the program.
7. The program copies its data to the local RAM at `0x00100000`. It prepares its registers.
8. It writes -4 to `0x1FC00700`. The main CPU then continues.
9. It prepares the VME with 9 transfers, and waits for commands.

In the run, the Media Engine wrote -4 approximately 747,600 steps after its start, with one instruction in each step. The two CPUs had the same speed.

### Start of 6.61

These facts are `inferred` from `me_wrapper.prx` and the three images of 6.61, and from a run of each image in a temporary copy of the emulator. The differences from 1.50 are:

- The program is in a file of its own. `me_wrapper.prx` selects it with a mode. For a PSP-1000, mode 1 is `me_sdimg.img`, mode 4 is `me_blimg.img`, and the modes 2 and 3 are `meimg.img`. The start of `me_wrapper.prx` uses mode 2.
- The [images](../formats/psp-module.md#images-of-the-media-engine) are compressed. The Media Engine unpacks its program to `0x08300000`, with code of the kernel in the main RAM. `meimg.img` and `me_blimg.img` have a second compressed part, with the data for the local RAM. The program unpacks it to `0x00101000`.
- The Media Engine first runs code of `me_wrapper.prx`. This code writes -4 to the word at `0x1FC00700`, and then unpacks the program. The main CPU waits only for the -4. If the program or its data cannot be unpacked, the Media Engine writes -5 and stops.
- The command loop uses the `cache` operations [`0x0A` and `0x1E`](cpu.md#cache) before each `halt`.
- After each transfer of the start, the program writes to the [control register](#control-register) of the DMA.

### Reset and clock

The Media Engine runs only if the two conditions are correct:

- Bit 2 of `0x1C10004C` is 0. `documented` [2]
- Bit 0 of `0x1C100050` is 1. `documented` [2]

The boot ROM and the IPL write 0 to bit 2 of the reset register, long before the program for the Media Engine is in the memory. The clock bit is 0 at that time. Thus the emulator must examine the clock bit also. We saw this in the run.

### Clock

The register at `0x1C200000` divides the clock of the Media Engine. Its format is the same as for the [main CPU](clock-ratio.md#registers): bits 0 to 8 are the denominator, and bits 16 to 24 are the numerator. The program has the same function as the driver of the main CPU, which refuses a numerator above the denominator. `inferred` from `meimg.img` of 6.61 at `0x88301B78`

The clock comes from the same PLL as the one of the main CPU. `inferred` from `meimg.img` of 6.61 at `0x883003C0`: before the program waits with `halt`, it makes its own clock as fast as the bus.

- It reads the ratio of the bus. The bus has PLL / 2 × numerator / denominator.
- If the numerator of the bus is 1, it writes a ratio of 1 / (2 × denominator) for itself. With the same PLL, this is exactly the frequency of the bus.
- If not, it writes 1/2, which is the frequency of a bus with the ratio 1.
- After the wait, it writes its old value.

The program of 6.61 also has a function that writes the ratio of the bus at `0x1C200004`. `inferred` from `meimg.img` of 6.61 at `0x88301BC4`. In our runs, it wrote the ratio 1/2 after the start of the menu. See [Speed of the bus](../unknown-behavior.md#speed-of-the-bus).

This is a conclusion from a calculation, and not a measurement. See the open questions.

### Commands

The two CPUs exchange commands in the shared RAM:

| Address | Contents |
|---|---|
| `0x1FC00600` | Command number, 0 to 399 |
| `0x1FC00608` to `0x1FC00624` | Eight parameters |
| `0x1FC00628` | Result |
| `0x1FC00700` | State: -3 before the start, -4 after the start, -2 before a sleep of the console, and 1 after an error |
| `0x1FC00704` to `0x1FC0070C` | The clock registers for a start after a sleep |

1. The main CPU writes the command and its parameters. Then it writes 1 to `0x1C100044`.
2. The Media Engine gets interrupt 31. Its handler ends the wait of the command loop.
3. The Media Engine runs the function for this number. The table of the functions is in the local RAM.
4. It writes the result, and then 1 to `0x1C100044`. The main CPU gets interrupt 31.

Between two commands, the Media Engine uses `halt`. In the run, the kernel sent no command before it stopped in its idle thread.

### Commands at the start of a disc

When the user starts a disc in the menu of 1.50, the firmware plays an animation with sound. We saw these commands in a run of the emulator and in a temporary copy of it. The facts are `inferred`, and the numbers are hexadecimal.

| Command | Function | Unit |
|---|---|---|
| 9 | Resets the [video unit](#video-registers) | Video registers |
| 27 | Prepares the sound decoder: 44,100 Hz, 2 channels, frames of 744 bytes | DMA of the VME |
| 20 | Decodes one ATRAC3plus frame | DMA of the VME, and a unit at `0x04100000` |
| 2 | Decodes one H.264 picture. The parameters have the address in the local RAM and the number of bytes | Video registers |

- The sound is first. The [VME](vme.md) does the commands 27 and 20 for the complete animation. Command 2 decodes a [video](video-decoder.md), or gives an error with the [option](#option-for-the-video-unit).
- The copy gave an error for each command 20 and 2, without any work. The firmware then showed a still logo and continued. It returned to the menu, because the disc had no program. Thus the decoders are not necessary to continue.
- A different copy gave an error for the commands 2, 20 and 27, and did not send them to the Media Engine. [Our own program](../guest-programs.md) then started from the Memory Stick.
- If the video unit is never ready, command 2 gives an error with no invented value: 34 pictures of the animation gave -8. The sound has no such simple error. With an error of the unit for variable lengths and a VME that does no work, 3 of 26 frames were "correct", 23 gave `0x80004005`, and then the Media Engine jumped to data.
- We do not know the registers for one complete picture. With invented answers, command 2 stopped with an error after a small number of registers. It first writes `0x112`, and reads `0x200` in a loop.

## Emulation

The module is `crates/psp-core/src/media_engine/`.

- The Media Engine has its own [speed](../design.md#ticks): the frequency of the PLL, multiplied by its own ratio. The ratio of the main CPU does not change it. One instruction for each cycle is a `guess`.
- A reset changes only the CPU. The local RAM and the private registers keep their values. This is a `guess`.
- After the reset, all registers of this CPU are as after power-on, thus usually 0. This is a `guess`. It is different from the [reset of the main CPU](cpu.md#reset), for which we have evidence.
- The registers with "Probably not" in the [table](#registers) are private. The main CPU cannot see them.
- `0x1C200000` is also private, and it is 0 at the start. This is a `guess`. The value 0 gives the ratio 1, which is also a `guess`. A console probably has a different start value, because the program writes it back after each wait. Another value with the numerator 0 or with a ratio above 1 gives a warning, and the CPU keeps its old speed. It has two fields, bits 0 to 8 and 16 to 24, because the program compares these fields. The exception handler of 2.50 writes the value `0xBC200020`, which has `0x20` in the two fields. `inferred` from `meimg.img` of 2.50 at `0x8830214C` For this value, the register keeps only the two fields. This is a `guess`. Each other value with more bits is a fault.
- The reset of the VME is complete immediately. This is a `guess`.
- `0x1CC00030`, `0x1CC00040` and `0x1CC00070` accept only the value of the start code. A read of them is a fault.
- The [DMA of the VME](#dma-of-the-vme) does the fills, the copies `0x40`, `0x48`, `0x50`, `0x58`, `0x5A` and `0x5B`, and the commands in the subsequent points. All other commands are a fault, and also each word outside the buffers and lines that overlap.
- Command `0x04` loads a [part of the configuration](vme.md#load-of-a-part), and command `0x05` loads the complete [configuration](vme.md#configurations). Command `0x18` [runs](vme.md#run) it. A field that we do not know is a fault.
- The commands `0x03` and `0x08` use the [two configurations](vme.md#two-configurations).
- Command `0x1D` loads its configuration, but it does no run. It changes all words of the buffers to unknown. It gives a warning, and the program `psp` shows it at the end of the run. A read, a copy or a run that uses an unknown word is a fault. Thus the start of the program continues, because it then clears all buffers, but no false data can go into a sound frame.
- The [unit for variable lengths](#unit-for-variable-lengths) accepts only the values that the tables of the program use. All other values are a fault.
- A symbol without a length, or with one that is longer than the longest code, gives the error bit and a warning. The position does not change. This is a `guess`, because no table of the program has such a symbol.
- The unit for variable lengths is ready immediately. This is a `guess`.
- The control register of the DMA accepts only the four values in the [table](#dma-of-the-vme). `0x82`, `0x88` and `0x90` have no effect, and interrupt 5 stays active after them. This is a `guess`.
- The Media Engine does the work of these two units at the end of the instruction that starts them, because a device cannot see the main RAM. The bits 9, 11 and 12 of the control register stay 0, and interrupt 5 stays active. This is a `guess`.
- The buffers of the VME have the first addresses of the graphics memory. The other addresses of the graphics memory, in its four ranges, are a fault, because we do not know if the Media Engine can use them.
- The video unit decodes complete pictures with a decoder of the host. See [Video decoder](video-decoder.md#what-we-emulate). An [option](#option-for-the-video-unit) changes this.
- All other addresses go to the devices of the main CPU.
- A fault of the Media Engine stops the machine.

### Option for the video unit

With `--video-never-ready`, the firmware continues without its videos. This is only for a video that the emulator [does not support](video-decoder.md#what-we-emulate). The option is off if the user does not give it. No console does this.

- Bit 0 of number `0x200` stays 0, so the unit is never ready. The program of 1.50 then makes its own error, and command 2 gives -8. The emulator invents no picture and no result.
- `mfvme` gives 0 for number `0x200`. `mtvme` accepts the numbers `0x111`, `0x112` and `0x200` to `0x203`, with no effect. Command 2 uses only these numbers until its error. `inferred` from a run with the firmware 1.50
- All other numbers stay a fault.
- Each use is a warning, and the program `psp` shows it at the end of the run.
- The option stays after a reset and after a sleep. It is not in a saved state, so give it again with `--load-state`.

We tried it with 1.50 and the preview of a disc in the menu. Without the option, the first picture stops the machine. With it, the program sent two pictures and read number `0x200` 4,096 times for each one. Then the sound of the preview stopped the machine, at register `0x1C` of the [DMA of the VME](#dma-of-the-vme). Thus a disc also needs the sound decoder.

With the sound decoder and this option, the animation at the start of a disc continues to its end. Some of its pictures have lines with colored noise. The firmware shows its picture buffers in turn, and one of them contains old data of its heap, because no decoder filled it. `inferred` from a run with the firmware 1.50

The logo before a program start of 2.50 has the same colored pixels, in rows 0 to 4. They are equal to the bytes that this RAM had 270 frames before, so the renderer does not make them. `inferred` from a run with the firmware 2.50

This option is not sufficient for each game. A game on 2.50 played a video before its first level, and then waited with no end. It first fills its buffers for the video and the sound. It tests the buttons that skip the video only after that. The packet buffer was full, the picture queue was full, and the library had no more sound data. Thus the phase did not end, and no button had an effect. `inferred` from the program of the game in a saved state, and from a trace of its calls. We do not know which calls filled the picture queue.

## Invented answers in the run

- `0x1CC00010` always reads 0.
- Bits 9, 11 and 12 of `0x040FF000` are always 0, and bit 5 of `0x1C300004` is always 1.
- `0x1C200000` reads 0 before the first write.
- The two CPUs did not share the registers with "Probably not". They shared `0x1C100050` and `0x1C200000`, but these had no effect in the copy.
- `cache` operation `0x0A` does nothing.

The state -4 needs only the first answer. The answer for the DMA is necessary for the command loop.

## Open questions

- **Which registers are private?** Start a program on the Media Engine of a console. Write a register on one CPU, and read it on the other one.
- **What does the DMA of the VME do?** Do each command on a console, and compare the local RAM before and after it.
- **Does the Media Engine see the graphics memory or other devices?** Read `0x04008000` on a console from the Media Engine.
- **When does the unit for variable lengths give an error?** Use an invented table on a console that has a symbol with the length 0. Read the error bit and the position.
- **What does a write of `0x82` to the control register of the DMA change?** Start a transfer, and read `0x1C300004` and the control register before and after the write.
- **What is the speed of the two CPUs?** Read the Count register of each CPU at the same time. Do this for two indexes of the PLL and for two ratios of each CPU. This tells if the clock of the Media Engine comes from the same PLL.
- **What is the clock ratio of the Media Engine at the start?** Read `0x1C200000` in the first instructions of a program on the Media Engine.
- **What do the video registers do?** See the questions of [Video decoder](video-decoder.md#open-questions).
- **Do bits 16 to 20 of `mtvme` select a CPU register or a bank?** Write two different values from two CPU registers to one number on a console, and read them.

## Sources

1. `mebooter.prx` and `me_wrapper.prx` of 1.50. See [kernel-start-1.50.md](kernel-start-1.50.md)
2. [PSPTEK](https://uofw.github.io/upspd/docs/hardware/PSPTEK.htm), memory map, "PSP VirtualMobileEngine Controller" and "System Config"
3. ghidra-allegrex, [issue 56](https://github.com/kotcrab/ghidra-allegrex/issues/56)
4. psp-media-engine-cracking-the-unknown, [`mt-mf-vme.md`](https://github.com/mcidclan/psp-media-engine-cracking-the-unknown/blob/f921778663f0c72d929006bacba9f7d0390de49f/mt-mf-vme.md#L43-L56). The author measured on a PSP Slim and calls the result a work in progress
5. uOFW wiki, [ME](https://github.com/uofw/upspd/wiki/ME)
6. psp-media-engine-reload, [`README.md`](https://github.com/mcidclan/psp-media-engine-reload). The license is MIT
7. The software decoder in the same program (`mebooter.prx` of 1.50, the function at `0x883B7AC4`), which uses the same tables
8. FFmpeg, [`atrac3plus.c`](https://github.com/FFmpeg/FFmpeg/blob/65a7c554fe200af5911f90c19c1ee06717434cf1/libavcodec/atrac3plus.c#L721-L750), a decoder in software. We used only these facts. It does not describe the hardware
