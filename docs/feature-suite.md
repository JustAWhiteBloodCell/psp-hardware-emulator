# Feature suite

The feature suite tells a person which features operate on a firmware image. The person can be the developer of a custom firmware (CFW) who wants to know if games will load.

**A part of this page is a design.** The [command](#command) and the programs `module`, `threads`, `clock`, `exit`, `sleep`, `vfpu`, `save-data`, `sound`, `memory`, `files-stick`, `files-disc`, `graphics`, `display`, `buttons`, `shading`, `vertices`, `texels`, `buffers` and `dialogs` exist now. The other programs do not. The label `guess` shows which parts need a trial first.

The suite has small programs of our own. Each program examines one feature and writes its result. The same programs run in the emulator and on a console.

## Command

```bash
guest/test.sh
python3 -I tools/feature_suite.py --console firmware/consoles/my-psp
```

The first command builds the programs. It needs the PSP toolchain.

The folder is a [console folder](playing.md#files-of-a-console) with any firmware. The suite copies the files that it needs, and does not change the folder. Close a program that uses the same folder first. Each program gets a new Memory Stick image, so the stick of the user is not in use.

The result is a table with one line for each program, and one column for each way to start it:

```
firmware: devkit version 01050001

feature        stick        disc         iso
module         REFUSED      PASS         NOT RUN
threads        PASS         FAIL         NOT RUN
files-stick    PASS         NO RESULT    NOT RUN
sound          REFUSED      REFUSED      NOT RUN
video          NOT RUN      NOT RUN      NOT RUN

module, stick: load 80020148
threads, disc: sema-timeout expected 800201a8 got 00000000
files-stick, disc: the last line is "ok rename"
video: no program exists
iso: this needs a custom firmware and --presses
```

The table does not show the hash of the NAND image, because the image can have data that identifies a console.

| Result | Meaning |
|---|---|
| `PASS` | All checks of the program ran, and all are correct |
| `FAIL` | A check is not correct. The table shows the first one, and the file has all of them |
| `NO RESULT` | The program started, but its last line is absent. This is a failure |
| `NOT STARTED` | No start line exists, and we do not know the reason. This is a failure |
| `REFUSED` | The firmware read the program and did not accept it. See [Refusal](#refusal) |
| `NOT RUN` | The suite did not start the program, or the firmware does not have the library that the program examines. The table gives the reason |

The exit code is `0` if each line is `PASS`. It is `1` for a failure. It is `2` if no program failed, but a program did not run or the firmware refused it. A refusal is not a pass.

`--ways stick,disc` selects the columns, for example for a firmware that cannot start an ISO from the stick. Without it, the table has all three.

`--only NAME` runs one program. The exit code is then never `0`, as in the [firmware suite](testing.md#tier-3-firmware-suite).

## Programs

Each program is in `guest/suite/NAME/`, and `guest/suite/common/` has the code that all of them use. Git has only the source, as for [our other programs](guest-programs.md).

One source gives two forms:

| Form | How we make it | Evidence that 1.50 starts it |
|---|---|---|
| `EBOOT.PBP` for the stick | The [two folders](guest-programs.md#form-for-150) for 1.50, and one folder with a usual package for CFW | A run of `colors`, for the two folders. The usual package operates on 6.61 with ARK-4. `inferred` from the run of `threads` |
| ISO for the disc drive | The option `--program` of [`tools/invented_disc.py`](formats/invented-disc.md#use) | A run of `colors`. See [Trials](#trials) |

Each program has its own disc and its own run. Thus a program that stops the machine does not prevent the others.

## Result of a program

### File on the stick

The program writes `ms0:/SUITE/NAME-WAY.TXT`. `WAY` is `stick`, `disc` or `iso`. This is the only way that operates in the emulator and also on a console with no computer.

```
start threads disc 01050001
checks 3
ok sema-signal
fail sema-timeout expected 800201a8 got 00000000
measure switch-time 00000011
ok event-flag
FAIL
```

- The first line has the name, the way and the devkit version. It has no data that identifies the console.
- The second line has the number of `ok` and `fail` lines. If the number is different, the result is `NO RESULT`.
- Each check has one line with its name. The last line is `PASS` or `FAIL`.
- `measure` shows a value that has no evidence yet. It has no effect on the result. See [Expected results](#expected-results).
- `iso` is a start from an ISO on the stick. The program sees the same disc in the two ways, so it looks for `ms0:/ISO/NAME.ISO`. The ISO must thus have the name of the program.
- `refused` has the name of a function and the error with which the firmware refuses our program. The last line is then `REFUSED`, if no check failed before.
- `absent` has the name of a function that the firmware does not have, and the error of its call. The last line is then `NOT RUN`, if no check failed before.
- The program opens, writes and closes the file for each line. Thus the lines before a stop stay on the stick.
- The program replaces an old file at its start. An old result can thus not look like a new one.

The suite reads the files from the stick image and its [changes](formats/stick-image.md#changes). This command does the same after a run that a person started:

```bash
python3 -I tools/feature_suite.py --stick stick.img stick.changes
```

A person with a console copies the folder `SUITE` to the computer. This command then shows the same table. It needs no emulator:

```bash
python3 -I tools/feature_suite.py --results FOLDER
```

The tool refuses a folder with files of two firmware versions, or with a file that is not a result. It ignores the folder `SUITE/WORK`, because a program that does not finish can leave files there. Thus an old result cannot get into the table of a different firmware.

### Picture

The second way is the screen, for a firmware that cannot write to the stick. At its end, the program draws one cell for each check: green for `ok`, red for `fail` and gray for a check that did not run. The border is green for `PASS`, red for `FAIL` and yellow for `REFUSED`.

This picture shows the end of `graphics` on 1.50. Each check has the result `ok`, so all cells and the border are green:

![Four rows of green cells in a green border](pictures/suite-cells.png)

This command makes the picture again:

```sh
python3 -I tools/doc_pictures.py --console FOLDER --only suite-cells
```

The script reads the cells from a picture of the emulator. A person can see them on a console. The picture has no values, so the file stays the primary result.

### Serial port

The [debug port](hardware/uart.md) is not a good way for these programs:

- We do not know if a console has the signal on its board. This is an open question of that page.
- A program in user mode cannot use the registers of the port. On 1.50, it wrote a line to its standard output. The function told no error, but the line did not come to the debug port. `inferred` from a [run](#trials)

The programs of tier 2 have no firmware below them, so they still use this port.

## Start on any firmware

The suite must not know the menu of a firmware. The positions, the buttons and the times are different in each version.

### Disc

A console with completed settings starts a disc by itself, without a button. We saw this on 1.50 with our own program, and on 2.50 with a game. `inferred` from the runs

1. The suite puts the disc into the drive before the start.
2. It runs 1300 frames. On 1.50, `colors` showed its picture before frame 900.
3. It reads the result from the stick.

If the console has no settings, the firmware first asks its questions, and the disc does not start by itself. Thus the user must do the [first start](playing.md) with a window. The suite does not press buttons that it does not know.

### Stick

No way that we know is correct for each firmware:

- A disc program that starts the program of the stick does not operate. We tried it on 1.50, and the menu showed "The game could not be started. (80020146)". See [Trials](#trials).
- On 1.50, a stick with only one program always has the same place in the menu.

Thus the way is a list of buttons: `--presses FILE`, with one button and one frame in each line. The run ends 1000 frames after the last button. For 1.50, use [`tools/feature_suite/150-presses.txt`](../tools/feature_suite/150-presses.txt).

For 6.61 with ARK-4, use [`tools/feature_suite/661-ark-presses.txt`](../tools/feature_suite/661-ark-presses.txt).

For each other firmware, the user makes this file. The developer of a CFW knows its menu, and the suite does not. Without this file, the columns `stick` and `iso` show `NOT RUN`, and the column `disc` still has its results.

`--stick-files FOLDER` puts the files of that folder on each stick, in addition to the program. ARK-4 needs its folder in `PSP/SAVEDATA`. Without it, the menu shows the error 80020148 and does not start our program. `inferred` from two runs with the same console. The folder must not have old results in `SUITE`.

### ISO on the stick

A CFW starts a game from an ISO file on the stick, with its own disc driver. This is the usual way for a player of a CFW. It thus answers the question of its developer: do games load? It examines the CFW and not our drive.

The suite puts the ISO into the folder `ISO` of a stick, and no other game. It needs the menu of the CFW, so it needs `--presses`. With ARK-4, the ISO has the same place in the menu as a program of the stick, so the same file operates for the two ways.

Official firmware does not show an ISO. Use `--ways stick,disc` for it.

### Console

- Each program is in the menu, and a person starts it. Official firmware shows 80020148 or a different error if it refuses the program.
- A console has no way to read our ISO from a disc. The ISO operates there only with a CFW.

## What runs where

| Firmware | Stick | Disc | Evidence |
|---|---|---|---|
| Official 1.50 | Yes, with two folders | Yes | `inferred` from our runs |
| Official 2.50 | `REFUSED` (80020148) | `REFUSED` (80020148) | `inferred` from our runs |
| Other official versions from 2.00 | Probably `REFUSED` | Probably `REFUSED` | `guess` |
| 6.61 with ARK-4 | Yes, with the folder of ARK-4 on the stick | Yes | `inferred` from our runs. It also starts an ISO on the stick. See [Results on 6.61](#results-on-661-with-ark-4) |
| PRO | Probably yes | Probably yes | `guess`. We have no image with PRO |

### Refusal

We do not go around the check of a firmware. A program that started can tell a refusal itself, with the error of the function. If the firmware refuses the program, the suite tells `REFUSED` only if these three facts are true:

1. The firmware read the complete program from the disc or the stick.
2. The program wrote no start line and drew no picture.
3. The machine did not stop, and the firmware still draws new pictures.

If only one of them is not true, the result is `NOT STARTED`. The option [`--show-reads`](design.md#sectors-that-the-guest-read) of the emulator tells the first fact. The suite keeps the last picture, because the code of the error is only on the screen.

### Signed programs

The suite runs on 1.50 and on custom firmware. The owner decided this. For official firmware from 2.00, the result stays `REFUSED`, and this is correct. For these versions we have the firmware suite, and a real game of the user.

Signed programs are a possible later step, and we do not know if they are possible. A module of Sony has a [header with signatures and encrypted keys](formats/psp-module.md). A valid one needs secrets that this repo does not have and must not contain. Do not look for keys or methods, and do not run the programs of the toolchain that make such files, without a new decision of the owner.

## Features

The sequence is the sequence of the work. The first group has what the first game used on its way to its menu, its save data and its first level.

"Emulator" in the last column tells that the check needs a new output of the emulator.

### First group

| Name | What it examines | Program | Notes |
|---|---|---|---|
| `module` | Load, relocation, start with arguments, stop and unload of a second module | `guest/suite/module` | See [Modules](#modules) |
| `threads` | Priorities, sleep and wake-up, semaphores, event flags, message pipes, callbacks and alarms | `guest/suite/threads` | See [Threads](#threads). Lightweight mutexes are not in 1.50, so they need a firmware check first |
| `memory` | Size and start of the user partition, blocks from the two ends, alignment, fixed and variable pools | `guest/suite/memory` | See [Memory](#memory) |
| `files-stick` | Create, read, write, seek, rename, delete and folders, also asynchronous | `guest/suite/files-stick` | See [Files on the stick](#files-on-the-stick) |
| `files-disc` | Read by path and by sector number, seek, folders, also asynchronous | `guest/suite/files-disc` | See [Files on the disc](#files-on-the-disc) |
| `graphics` | Areas of the [page](hardware/graphics-engine.md): lists, shapes, transformation, textures, blending, pixel tests and copies | `guest/suite/graphics` | It reads the pixels from the graphics memory. See [Graphics](#graphics) |
| `shading` | Light, powers, the second color, lines with light, fog, smooth colors and linear filters | `guest/suite/shading` | See [Shading](#shading) |
| `vertices` | Morphing, bones, curved surfaces and the limits of a shape | `guest/suite/vertices` | See [Vertices](#vertices) |
| `texels` | Texture levels, the filter for a smaller picture, compressed textures and dithering | `guest/suite/texels` | See [Texels](#texels) |
| `buffers` | Drawn buffers that the GE or the CPU uses again: as a texture, a copy, a palette, vertices, or with a different format | `guest/suite/buffers` | See [Buffers](#buffers) |
| `display` | Vertical blank, pixel formats, change of the buffer, and the frame time | `guest/suite/display` | See [Display](#display) |
| `buttons` | Each button and the analog stick | `guest/suite/buttons` | See [Buttons](#buttons) |
| `sound` | Output 0 with its channels and volumes, and output 1 with other sample rates | `guest/suite/sound` | See [Sound](#sound). `tones` plays, but examines nothing. Emulator: write the words of the output to a file |
| `save-data` | Save and load with the functions of the firmware, two saves, damaged data and the necessary space | `guest/suite/save-data` | See [Save data](#save-data) |
| `video` | A video with sound from the disc | To write, later | It needs a video of our own, and thus an encoder. An installation needs the permission of the owner |
| `atrac` | ATRAC3plus from memory and as a stream | None | We know no free encoder that makes such a file. A file of a game or of Sony is not permitted. The animation of the firmware and a game of the user use this decoder |

### Second group

| Name | What it examines | Program | Notes |
|---|---|---|---|
| `vfpu` | Selected lines of our recording from a console | `guest/suite/vfpu` | See [VFPU](#vfpu). The values are `verified` on a PSP-1001 |
| `sound-synthesis` | The voices, envelopes and limits of the library `sceSas` | `guest/suite/sound-synthesis` | 1.50 gives `NOT RUN`, because it does not have this library. See [Sound synthesis](#sound-synthesis) |
| `clock` | Real-time clock, system time, time zone and calendar calculations | `guest/suite/clock` | See [Clock](#clock). It compares the clocks with each other, because the correct time is not known |
| `sleep` | The callback before a sleep, the wake-up, and open files after it | `guest/suite/sleep` | See [Sleep](#sleep). The suite presses the power switch. On a console, a person does this |
| `exit` | The callback for the exit, and the start of a second program | `guest/suite/exit` | See [Exit](#exit). The second start writes the last line. The suite does not press HOME |
| `dialogs` | Messages of the system and the keyboard on the screen | `guest/suite/dialogs` | See [Dialogs](#dialogs). The suite closes them. On a console, a person does this |
| `fonts` | The font library with the fonts of the firmware | Not possible on 1.50 | See [Fonts](#fonts) |

### Not in the suite

| Feature | Reason |
|---|---|
| Network and USB | The emulator does not have them |
| The instructions of the CPU and the FPU | Tier 1 examines them. A program of the suite cannot run if they are wrong |
| MP3, JPEG and other later libraries | 1.50 does not have all of them. We add them when a game needs them |

### Modules

`PART.PRX` is a second module of our own, in the folder of the program or in `PSP_GAME/USRDIR` of the disc. The loader selects its address, so the loader must correct its code and data. The program has 16 checks:

- The start gets its argument, and the stop function runs.
- A direct call, a table of functions and a pointer to data are correct after the relocation.
- The data without a value is zero, also after a second load.
- The load of an absent file gives an error.

The meaning of the results is `documented` in [PSPSDK](https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/user/pspmodulemgr.h). The exact error codes and the address are only a `measure`.

These are the results on 1.50. They are `inferred` from the runs in the emulator:

| Way | Result |
|---|---|
| Disc | `PASS`, all 16 checks |
| Stick | `REFUSED`, with the error 80020148 |

`sceKernelLoadModule` gives 80020146 for a file on the stick. The name of this error in PSPSDK is `PROHIBIT_LOADMODULE_DEVICE`. The program then uses `sceKernelLoadModuleMs`, the function for the stick, which refuses our module without a signature. Thus official 1.50 starts our program from the stick, but the program cannot load a second module from there.

It does not examine a module that imports the functions of a different one.

### Threads

The program has 20 checks. The expected values are `documented` in the headers of [PSPSDK](https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/user/pspthreadman.h).

On 1.50, all 20 checks passed from the disc and from the stick. With the deliberate error, the first check failed and the last line was `FAIL`. `inferred` from three runs in the emulator. We did not run the program on a console. See also the [results on 6.61](#results-on-661-with-ark-4).

It does not examine the virtual timers, the mailboxes and a change of the priority of a different thread. The program for the [memory](#memory) examines the pools.

### Memory

The program has 42 checks. The meaning of the functions and the errors are `documented` in PSPSDK: [pspsysmem.h](https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/user/pspsysmem.h) and [pspthreadman.h](https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/user/pspthreadman.h). These facts have a different source:

- **Limits.** Each block must be between `0x08800000` and `0x0A000000`. The first 8 MiB of the [main memory](hardware/memory.md) are for the kernel, and the PSP-1000 has 32 MiB. `inferred` from the registers for the [protection](hardware/memory-protection.md) of the first 8 MiB
- **Unit.** The size and the address of a block are multiples of `0x100`. `documented` in the function `_allocSysMemory` of [uOFW](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/sysmem/memory.c)

The program fills the largest free block and reads it again. Each word contains its own address, so two addresses for one place give an error.

On 1.50, all 42 checks passed from the disc and from the stick. With the deliberate error, the first check failed and the last line was `FAIL`. `inferred` from three runs in the emulator. We did not run the program on a console. See also the [results on 6.61](#results-on-661-with-ark-4). These are the values that the program only measures:

| Value | Result on 1.50 |
|---|---|
| Free memory at the start of the program | `017f6100` bytes. The largest block has `017b6100` |
| First free address from the start, for this program | `08805f00` |
| Error for a block that is too large, or whose address is in use | `800200d9` |
| Type 3, which puts a block at a multiple of a number | Error `800200d8`. 1.50 does not have this type |
| Error of an empty pool | `80020190`, for the two types of pool |
| Free size of a new variable pool of `1000` bytes | `0fe0` |

It does not examine the partitions of the kernel, the volatile memory and a change of the size of a block.

### Sound

The program has 31 checks. The meaning of the functions and the errors are `documented` in [pspaudio.h](https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/audio/pspaudio.h) of PSPSDK. These facts have a different source:

- **Rate of output 0.** It uses 44,100 samples each second, because no function of the program changes this rate. `documented` in the start function of [uOFW](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/audio/audio.c)
- **Limits.** The number of samples in a block is a multiple of 64. A volume of `0x10000` is too large. `documented` in the same file

The program measures the time from the end of one block to the end of a later one. It compares this time with the number of samples divided by the rate, and permits an error of 1/32. It does this for stereo, mono, a different block size and two channels, and for output 1 with 44,100, 48,000, 22,050 and 8,000 Hz. The value 1/32 is a `guess`, because we did not measure the error on a console.

On 1.50, all 31 checks passed from the disc and from the stick. The error of each time was less than 10 microseconds. With the deliberate error, the first check failed and the last line was `FAIL`. `inferred` from three runs in the emulator. We did not run the program on a console. See also the [results on 6.61](#results-on-661-with-ark-4). These are the values that the program only measures:

| Value | Result on 1.50 |
|---|---|
| Error for a channel that is in use | `80260003` |
| Error when all channels are in use | `80260005` |

The program found two errors of the emulator for output 1. See the [rate](hardware/audio.md#output-1) and the [end of the data](hardware/audio.md#end-of-the-data).

It does not examine the sound itself: a person must listen, or the emulator must write the words to a file. It also does not examine the input, `sceAudioOutput2` and a rate of 48,000 Hz for output 0. 1.50 does not have the functions of `sceAudioOutput2`.

### Save data

The program has 26 checks. It uses the modes of the save-data function that have no dialog, with invented data and the invented game number `SUIT00001`. The modes are `documented` in [psputility_savedata.h](https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/utility/psputility_savedata.h) of PSPSDK. The errors are `documented` in [utility_savedata.h](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/include/utility/utility_savedata.h) and [utility_common.h](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/include/utility/utility_common.h) of uOFW.

1.50 accepts these modes from our unsigned program:

| Mode | Function | Result on 1.50 |
|---|---|---|
| 0 | Load | Operates |
| 1 | Save | Operates. The file does not show the data, so the firmware encrypts it |
| 8 | Give the free space and the size of a save | Operates |
| 9 | Delete | It starts, but it does not end in 3 seconds |
| 11 | Give a list of the saves | It starts, but it does not end in 1.5 seconds |

This table is `inferred` from our runs in the emulator. PSPSDK shows the data for mode 11 only for 2.00 and later. The modes 9 and 11 possibly show a dialog on 1.50, which is a `guess`. To examine it, start mode 9 and look at the picture. The program does not use them, and it removes its files with the functions for files. **A list, a delete and a save without encryption thus have no check.** The header has a key for the encryption only for 2.00 and later.

A new mode can start only when the status is 0 again. Before this, the start gives the error `80110001`.

On 1.50, all 26 checks passed from the disc and from the stick. With the deliberate error, the first check failed and the last line was `FAIL`. `inferred` from three runs in the emulator. We did not run the program on a console. See also the [results on 6.61](#results-on-661-with-ark-4). These are the values that the program only measures:

| Value | Result on 1.50 |
|---|---|
| Size of the file for 1,000 bytes of data | 1,016 bytes |
| Size of a cluster | `4000` bytes |
| Clusters that a save uses and needs | 3 |

It does not examine the modes with a dialog, the pictures and the sound of a save, a full stick and a stick that a person removes.

The firmware encrypts a save with [KIRK command 5](hardware/kirk.md), which uses a key of the console. `inferred` from the KIRK commands of these runs. The emulated console has an invented key. Thus it probably cannot read a save of a real console, and a real console cannot read its saves. This is a `guess`.

### Sound synthesis

The library `sceSas` mixes up to 32 voices, and many games use it. It writes its samples to the RAM. The program has 97 checks, and it compares these samples without a person who listens.

**Which firmware has it.** 1.50 does not have this library. We looked in the decrypted modules of its flash memory, and no module contains the name `sceSasCore`. 2.71 and 6.61 have the file `flash0:/kd/sc_sascore.prx`. `inferred` from these files

**Start.** The program calls `sceUtilityLoadAvModule` for `AVCODEC` and then for `SASCORE`, and then `__sceSasInit`. The first function is in 2.00 and later. `documented` in [psputility_avmodules.h](https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/utility/psputility_avmodules.h) If the version is older than 2.00, the program gives `NOT RUN` and does no check. On 1.50, a call of an absent function of a library that exists gives a random number and no error, so the program compares the version. `inferred` from a run

| Area | Checks |
|---|---|
| Keys and pause | Silence without a voice, key on, key off, and a second key on. A paused voice is silent, and then continues with the next sample |
| Data | A constant level, a wave and the four filters of [ADPCM](formats/adpcm.md) give the same output as PCM data with the same samples |
| Pitch | An ADPCM voice at 1, 2 and 4 times its speed, and at the half |
| End | The end of ADPCM and PCM data with its flag, and loops of the two types |
| Volumes and sum | Left and right, the sum of 2 and of 32 voices |
| Output | Stereo, the four separate sides, and the size of a block |
| Envelope | The two linear curves in all four phases, the top, the sustain level and the end of the release |
| Limits | The error codes for values outside the limits |

The functions, limits, errors and the linear curves are `documented` in [pspsascore.h](https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/sascore/pspsascore.h) of PSPSDK. No source gives the delay before the first sample, so each check starts at the first sound.

**Results.** On 6.61 with ARK-4, all 97 checks passed from the disc and from the stick, and the results were equal. On 1.50, the result was `NOT RUN` in the two ways. The emulator did not stop, and gave no warning that the other programs do not give. `inferred` from runs in the emulator of `8e6d02c`. We did not run the program on a console.

These values have no source, so they are only a `measure`. They come from 6.61 in the emulator:

| Value | Result |
|---|---|
| Samples of silence before the first sound | 33, for PCM and ADPCM |
| Output of the PCM sample `0x1000` at the volume `0x1000`, `0x800` and `0x400` | `0x1000`, `0x800` and `0x400` |
| Sum that is too large for 16 bits | `0x7FFF` |
| Samples with a sound after the start of a pause | 14, with decreasing values |
| Curves that the library accepts, by their numbers in PSPSDK | Attack 0, 2 and 4. Decay and release 1, 3 and 5. Sustain all |
| `__sceSasGetGrain` before `__sceSasInit` | 0, and no error |

**Two differences from PSPSDK.** They are `inferred` from the runs, and from the code of `sc_sascore.prx` and of `meimg.img` of 6.61:

- PSPSDK tells that the smallest pitch is 1. The library also accepts 0.
- PSPSDK gives the same rule of the pitch for each voice, but PCM voices are different. If the program tells no SDK version, or 6.02 or an older one, `__sceSasSetPitch` changes a pitch above `0x1000` to `0x1000` for PCM. Below `0x1000`, the loop for PCM uses an old sample after each step. With half of the pitch, a ramp thus gives 1.5, 1, 2.5 and 2, and not 0.5, 1, 1.5 and 2. The checks of the pitch use ADPCM for this reason.

**Where the samples come from.** The mixer is a function at `0x88313500` of the Media Engine program. It is usual code of the CPU and does not use the [VME](hardware/vme.md). `inferred` from this code. So these checks do not examine the VME.

**Deliberate errors.** A private form of the emulator changed one register of the mixer after one instruction, on 6.61 from the disc. We made 22 such runs, with one error in each run. All of them gave `FAIL`, and 48 of the 97 checks failed with one or more of the errors. The same emulator without an error gave `PASS`. These are examples:

| Error in the mixer | Checks that fail |
|---|---|
| The pitch is always `0x1000` | `pitch-2`, `pitch-4`, `pitch-half` |
| The first factor of the filter is 0 | `adpcm-filter-2`, `adpcm-filter-3`, `adpcm-filter-4` |
| The data has no sign | 4, for example `adpcm-wave` |
| The flags of the blocks are ignored | `loop-adpcm`, `loop-adpcm-level` |
| The end of the ADPCM data is ignored | `end-adpcm`, `loop-off` |
| A PCM loop always goes to the first sample | `loop-pcm`, `loop-pcm-start` |
| The left volume is 0 | 12, for example `volume-left` |
| The right volume is always the half | 5, for example `volume-equal` |
| The left volume of the effects is 0 | `planes-send-left` |
| The end flag is never set | 5, for example `key-off-ends` |
| The pause is ignored | 33, for example `pause-continues` |
| The highest height of the envelope is 0 | 18, for example `attack-top` |

The other 49 checks examine the start, the limits, the settings and silence, and these errors do not reach them. An earlier form of the program did its checks on 1.50 without the library. There, 44 of these 49 checks failed. We saw no failure of `load-sascore`, `grain-limit`, `grain-not-64`, `heights-other-voice` and `mix-keeps-buffer`, so there is no evidence that these five find an error.

**Not examined.** The program does not examine the noise and the other generated waves, the sound of the effects, ATRAC3 voices, the function `__sceSasSetSimpleADSR` and the curves that are not linear. For these, PSPSDK gives no rule for the samples.

### Fonts

There is no program for `sceLibFont`, because 1.50 does not have this library. Its flash memory has 17 font files in `flash0:/font`, but no module for a program that reads them. `inferred` from these trials:

- We looked in all 122 decrypted modules of the flash memory for the library and for the numbers of its 29 functions. [pspfont.h](https://github.com/pspdev/pspsdk/blob/7e849948b1877b350d6a2957454ba7886018329b/src/font/pspfont.h) of PSPSDK describes these functions. No module contains one of the numbers. The same search finds all 29 in `libfont_hv.prx` of 6.61.
- `utility.prx` 1.50 does not have `sceUtilityLoadModule` or `sceUtilityLoadAvModule`, which load a library from the flash memory.
- The dialogs and the menu draw their text with `scePaf`. We found no use of `sceLibFont` in them.

The first version with the file `libfont_hv.prx` is 2.00. It is in the folder `vsh/module`, and its library has the name `sceLibFont_HV`. We do not know if a program can use it.

A game for 1.50 possibly has its own copy of the library on the disc. This is a `guess`. We do not use such a copy, because it is Sony code.

A program thus needs a newer firmware that accepts our programs. First examine if that firmware gives `sceLibFont` to a program. The program must compare sizes and not pixels, because the fonts are data of Sony.

### Clock

The program has 56 checks. The meaning of the functions is `documented` in [psprtc.h](https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/rtc/psprtc.h) and [pspthreadman.h](https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/user/pspthreadman.h) of PSPSDK. These facts have a different source:

- **Calendar.** The leap years and the days of each month are those of the Gregorian calendar. `documented` in [RFC 3339](https://www.rfc-editor.org/rfc/rfc3339), appendix C and section 5.7. The program calculates all differences between two dates from this rule
- **Ticks.** One second has 1,000,000 ticks. `documented` in the function `sceRtcGetTickResolution` of [uOFW](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/rtc/rtc.c)
- **Text.** The form of a date with a time zone is `documented` in RFC 3339, section 5.6

The program waits for 0.2 s and compares the system time with the real-time clock. It permits a difference of 1 ms. This limit is a `guess`, because we did not measure a console.

These are the values that the program only measures:

| Value | Result on 1.50 |
|---|---|
| Error for the month 13 in the days of a month | `800001ff` |
| Number of a Saturday | 6 |
| First tick | 0001-01-01 is 0 |
| One month after 31 January 2005, and one year after 29 February 2004 | 28 February 2005 for the two dates |
| Time for a wait of 200,000 microseconds | 200,007 or 200,008 |
| Result of `sceKernelSysClock2USecWide` for 1,234,567 | 1 in the first value, and 234,567 in the second one |

In three places, 1.50 does not agree with PSPSDK. The program only measures these values:

| Fact | PSPSDK | 1.50 |
|---|---|---|
| Error for an incorrect minute, second and microsecond in `sceRtcCheckValid` | -5, -6 and -7 | -4, -5 and -6. `inferred` from `rtc.prx` 1.50 at `0xEC4` |
| Number of the first day of the week | 0 is a Monday | 0 is a Sunday. `inferred` from our run |
| The two values of `sceKernelSysClock2USecWide` | The low part and the high part | Seconds and microseconds. `inferred` from our run |

It does not examine the date that the user set, the alarm, the DOS time and the functions with `time_t`. In our compiler, `time_t` has 64 bits, and we do not know if the firmware expects 32 bits.

### Exit

The program has 8 checks. It registers a callback for the exit, calls this callback itself, and then starts its own file a second time with `sceKernelLoadExec`. The first start gives its values to the second one in the argument, and the second start makes all checks:

- The argument of the second start is complete.
- The callback ran one time, with the correct argument.
- The variables have the values of the file, and not those of the first start.

The meaning of the functions is `documented` in [psploadexec.h](https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/user/psploadexec.h) and [pspthreadman.h](https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/user/pspthreadman.h) of PSPSDK. The free memory is only a `measure`.

These are the results on 1.50. They are `inferred` from the runs in the emulator:

| Way | Result |
|---|---|
| Disc | `PASS`, all 8 checks. The two starts have the same free memory |
| Stick | `NO RESULT`. The menu shows "The game could not be started. (80020146)" |

PSPSDK gives the name `PROHIBIT_LOADMODULE_DEVICE` to this error. The firmware stops the first start before it refuses the second one, so the program cannot write `REFUSED`. The last line of the file is then `measure start-of-second`. Thus this last line tells that the firmware did not do the second start. The picture shows the error.

With the deliberate error, the first check failed and the last line was `FAIL`. We did not run the program on a console. See also the [results on 6.61](#results-on-661-with-ark-4).

**HOME.** The suite does not press this button. We tried it one time on 1.50 in the emulator, after the end of the disc program. The firmware asked "Do you want to quit the game?" with "No" selected. After "Yes", the program ended through its callback and the menu came back. `inferred` from the pictures of this run. These options do the same:

```
--press home 1150 1154 --press left 1230 1234 --press cross 1260 1264
```

### Sleep

The program has 12 checks. It starts a sleep with `scePowerRequestSuspend`, and a press of the power switch ends it. The suite presses the switch 800 frames after the last button for the menu. For a disc, it does this 800 frames after the usual start of the program. On a console, a person presses it. After the wake-up, the program examines these parts:

- The callback tells the start of the sleep, the start of the wake-up and its end, in this sequence.
- The main memory and the graphics memory keep their data.
- A second thread continues.
- The program can open and read a file on the stick again.

The function and the bits of the callback are `documented` in [psppower.h](https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/power/psppower.h) of PSPSDK. The main RAM keeps its power during a sleep, and the IPL continues the firmware from it. See [syscon](hardware/syscon.md#sleep). Thus the main memory and the threads must continue. `ge.prx` 1.50 [copies the graphics memory](hardware/graphics-memory.md) to the main RAM before a sleep, and back after it. The two facts are `inferred` from this code.

On 1.50, all 12 checks passed from the stick and from the disc. `inferred` from the runs in the emulator. A temporary message in the emulator showed one command `0x36` and one loss of the power in each run. 1.50 cannot start the ISO. With the deliberate error, the first check failed and the last line was `FAIL`. We did not run the program on a console. See also the [results on 6.61](#results-on-661-with-ark-4).

These are the values that the program only measures:

| Value | Result on 1.50 |
|---|---|
| Registration of the callback with the automatic slot -1 | `80000102`. The header describes this slot, but `power.prx` 1.50 refuses each negative number. `inferred` from its code at `0x2E0`. The program uses slot 0 |
| Read from a file that was open before the sleep | `80010013`. The program must open its files again |
| Tries to open a file on the stick after the wake-up | 5, with 10 ms between them |
| Real-time clock, from the request to the end of the wake-up | 4.8 seconds from the stick and 14.3 seconds from the disc. It continues during the sleep, and the press of the switch comes at a different time |
| System time, from the request to the end of the wake-up | 0.4 seconds. It does not count the sleep |

**The function without a sleep.** `scePowerRequestSuspendTouchAndGo` does not examine a sleep. Our first program used it, and all checks passed with no loss of the power. The function stops the drivers and continues them, but it does not send the sleep command to syscon. `documented` in [powerSwitch.c](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/power/powerSwitch.c) of uOFW. For 1.50, it is `inferred` from our runs.

If the console does not wake up, the last line of the file is `measure request`, and the result is `NO RESULT`. The file `ms0:/SLEEP.BIN` then stays on the stick.

The program does not examine a sleep that a person starts, the disc after a sleep and the sound after a sleep. It also does not check the clocks, because we have no source for their values.

### VFPU

The program does 355 calculations of our [recording](../tools/vfpu_record/README.md) from a PSP-1001 and compares all bits of the results. The expected values are thus `verified`. There are 33 checks: one for each instruction, and one with the name `prefix-t`.

An `ok` line shows the last result of the instruction. A `fail` line shows the first wrong result. Three more lines then give the number of wrong calculations, the first one of them and its lane. The number of a calculation is its place in `guest/suite/vfpu/lines.def`. The two numbers start at 0.

`select_lines.py` selects the calculations. This command makes the file again:

```bash
python3 tools/vfpu_record/select_lines.py firmware/vfpu/vfpu.bin guest/suite/vfpu/lines.def
```

| Instructions | Selected calculations |
|---|---|
| `vlgb`, `vsbz`, `vwbn`, `vrcp`, `vsqrt`, `vrsq`, `vlog2`, `vexp2`, `vsin`, `vasin`, `vcos`, `vnrcp`, `vnsin`, `vrexp2` | The two zeros, the smallest number, 1, -1, the largest number, the two infinities, two NaNs, and 2 or 3 random numbers |
| `vadd`, `vsub`, `vmul`, `vdiv`, `vsbn` | The first four calculations. Then the first one with a NaN, with a very small operand, with a result that becomes infinity or zero, and with a result that is not the nearest number. The recording does not have each case for each instruction |
| `vdot`, `vrot`, `vcst` | The first four calculations, one for each of four rotations, and 15 constants |
| `vcmovt`, `vcmovf`, `vmmul`, `vmscl`, `vmmov`, `vmidt`, `vtfm4`, `vcrsp`, `vqmul` | No prefix, and nine prefixes: a negative lane and a different sequence for S and T, and three masks and two limits for D. If possible, the prefix changes the result |
| `vmov` | A pair with a prefix that selects lanes outside the pair |

These are the results on 1.50. They are `inferred` from the runs in the emulator:

| Way | Result |
|---|---|
| Stick and disc | `PASS`, all 33 checks |
| Disc, with the deliberate error | `FAIL`. The first check failed |

**The check `prefix-t`** has four calculations of `vcrsp` and `vqmul` with a prefix T. On the console, a negative lane `y` and a different sequence of the lanes had [no effect](hardware/vfpu.md#prefix-t-of-vcrsp-and-vqmul). An emulator can stop at such a prefix. The check is the last one, so all others then still have a result.

The program does not examine the instructions that the recording does not have, for example the comparisons, the conversions, `vmin`, `vmax` and `vsrt`. It also has no zero and no infinity as an operand of the instructions with two operands. For these calculations, we need a new recording. We did not run the program on a console or with a different firmware.

### Dialogs

The program has 44 checks. It draws a background with the graphics engine, and the firmware draws each dialog on it. It shows these dialogs, one after the other:

| Name | Dialog | How it closes |
|---|---|---|
| `text` | A message with only a text | "Back" |
| `error` | A message for an error number | "Back" |
| `yes` | A question with "Yes" selected | "Enter" |
| `no` | A question with "No" selected | "Enter" |
| `back` | A question | "Back" |
| `keep` | The keyboard with the text `ab` | START |
| `type` | The keyboard with the text `ab`. Square removes the `b`, and triangle adds a space | Square, triangle, START |

The program examines these parts of each dialog:

- The start gives no error, and the result is 0.
- The states are "start", "visible", "quit" and "none", in this sequence.
- The dialog changes the picture.
- After the end, the program draws 10 pictures without an error.

It also examines the answer to each question, the text from the keyboard, and a start with an incorrect size.

The functions, states and answers are `documented` in [psputility.h](https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/utility/psputility.h), [psputility_msgdialog.h](https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/utility/psputility_msgdialog.h) and [psputility_osk.h](https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/utility/psputility_osk.h) of PSPSDK. 1.50 has all functions that the program uses. It does not have `sceUtilityMsgDialogAbort`, which closes a message without the user. `inferred` from the export table of `utility.prx`.

**The button.** The setting `button_assign` of the firmware tells which button accepts, the cross or the circle. The program reads it with `sceUtilityGetSystemParamInt` and gives it to each dialog. The other button is then "Back". The program compares the answer with the button that the user pressed, so the same presses are correct for the two settings. In the keyboard, the other button opens a question about Cancel. Thus the program uses square, triangle and START there, which have the same function for the two settings. A message with only a text or an error has only "Back", thus the suite presses the two buttons for it.

These facts about 1.50 are `inferred` from the code of `utility.prx` and `osk_plugin.prx`:

| Fact | Location |
|---|---|
| A message has a size of 572 or 580 bytes, and the keyboard has a size of 64 bytes. A different size gives the error `80110004` | `utility.prx`, `0x8BC` to `0x998` |
| The keyboard gives "changed" after each Enter, also when the text is the same. It never gives "unchanged" | `osk_plugin.prx`, `0x5D90` |
| After Cancel, the keyboard gives "cancelled" and an empty text | `osk_plugin.prx`, `0x5DEC` and `0x5E00` |

On 1.50, all 44 checks passed from the stick and from the disc. With the deliberate error, the first check failed and the last line was `FAIL`. The console of these runs has the cross as the button that accepts. In a trial from the disc, we changed the program so that it gives the circle to the dialogs, and all checks passed too. This is `inferred` from the runs in the emulator. 1.50 cannot start the ISO. We did not run the program on a console or with a different firmware.

These are the values that the program only measures:

| Value | Result on 1.50 |
|---|---|
| Answer of `text` and `error` | 0 |
| Result of the keyboard for `keep` | 2, "changed" |
| Changed pixels, from 2,040 examined ones | All for a message, because it also changes the color of the background. 1,350 for `keep` and 1,368 for `type` |

If the user does not close a dialog in approximately one minute, its checks fail. A press at the wrong time changes a later answer, so the suite waits 180 frames between two steps.

The program does not examine Cancel, the movement between "Yes" and "No", the other keys and languages of the keyboard, the sound of a dialog, or the dialogs for saves and for the network. A person must look at the pictures, because they show graphics of Sony and the program cannot have a copy.

### Files on the stick

The program has 35 checks. It makes a folder in `ms0:/SUITE` and removes it at the end. The file has a known pattern and is longer than one cluster. The checks compare the contents, also at the limit of a cluster.

On 1.50, all 35 checks passed from the disc and from the stick. `inferred` from the runs in the emulator

It does not examine the free space, a full stick, two open files and a removal of the stick. The command for the free space has no `documented` source yet.

### Files on the disc

The program has 26 checks. The disc has the file `PATTERN.BIN` with a known pattern. The program waits a maximum of 10 seconds for a disc, connects it, and then reads it.

For the way `stick`, the suite puts the disc into the drive 150 frames after the last button. A disc that is inside at the start could start by itself. This also examines the insertion.

On 1.50, all 26 checks passed from the disc and from the stick. `inferred` from the runs in the emulator. These are the limits that 1.50 showed, and the program only measures them:

| Action | Result |
|---|---|
| Read to an address that is not a multiple of four, for 10 bytes across two sectors | Error `8001000e` |
| Open `disc0:/sce_lbn0x1f_size0x1388`, which is a range of sectors | The file opens, and its data is correct |
| Open a range with eight digits in each number, so the name has 32 characters | Error `80010016` |
| Open a range with eight digits in only one number, so the name has 27 or 28 characters | The file opens |
| Open a file of the disc to write | Error `8001b004` |

The limit is thus between 28 and 32 characters. We did not find the exact number.

The field `st_private[0]` of the status had the first sector of the file. The program uses it to make the range.

### Graphics

- The program draws with display lists, waits for the end, and reads the pixels with the CPU.
- It uses the functions of the firmware for the graphics engine, and makes the lists itself. Thus a fault of a library cannot hide a fault of the firmware.
- It examines values that the page gives with evidence: a filled rectangle, a corner, the winner of a depth test. A calculation with an open question of the page is only a `measure`.
- The renderer of the host must write the pixels back to the memory of the guest. This examines that way too.

The program has 63 checks:

| Area | Checks |
|---|---|
| Lists | The queue, the callback at the end, the stall address, a jump and two calls |
| Shapes | Clear mode, rectangles, triangles, strips, fans, indices, points, culling and the scissor area |
| Transformation | A rectangle with matrices and a viewport, also with a moved world matrix |
| Pixels | Six operations of the blending, the tests of alpha, color, stencil and depth, the logic operation, the mask and RGB565 |
| Textures | RGBA8888, RGB565, indices of 8 and 4 bits, a swizzled texture, the effect modulate, repeat and clamp |
| Copy | 8 x 8 pixels from the memory to the graphics memory |

On 1.50, all 63 checks passed from the disc and from the stick. With the deliberate error, the result was `FAIL`. `inferred` from three runs in the emulator, with the software driver for the GPU of the host. The expected values are `documented` on the page of the graphics engine, and no console verified them with this program.

It only measures the number of pixels of a line and of a triangle with centers on its side. [Shading](#shading) has light, lines with light, fog, smooth colors and linear filters. [Vertices](#vertices) has curved surfaces, bones and morphing. [Texels](#texels) has levels, compressed textures and dithering.

### Display

The program has 25 checks. Its times come from the [timing of the LCD](hardware/display.md#timing-of-the-lcd): 9 MHz, 525 pixels in a line, 286 lines in a frame, and 14 of them without a picture.

- The tolerance of a time is two lines, 117 microseconds. The timer counts complete lines, so each end of a measurement can be one line late.
- 60 frames must have 1,001,000 microseconds. The program measured 1,001,000.
- A new buffer for the next frame waits for the vertical blank. A new buffer for the next line is active two lines later.
- On 1.50, all 25 checks passed from the disc and from the stick. `inferred` from the runs in the emulator

It reads the state of the driver. It does not know which picture the screen shows, so it does not examine the colors of the four formats. It also does not examine the change of the format without a wait.

### Buttons

The program has 23 checks. It waits for 12 buttons and for four directions of the stick, in any sequence. Each button must be alone, so a wrong bit cannot pass. The suite presses all buttons two times. On a console, a person has one minute.

- The stick must be in the outer quarter. The position of the center is only a `measure`, because it is different for each console.
- Without the analog mode, the driver gives the center `0x80`. `inferred`, see [Syscon](hardware/syscon.md)
- On 1.50, all 23 checks passed from the disc and from the stick. `inferred` from the runs in the emulator
- It does not examine HOME, the buttons for the volume, the display and the sound, HOLD, and the time between two samples.

If a button never comes, the program waits for the full minute. The run ends before that, and the result is `NO RESULT`.

### Shading

The program has 39 checks. It uses the code of `graphics` for its lists.

| Area | Checks |
|---|---|
| Light | Emission, ambient, diffuse and specular light, the angle, a light behind the surface, the color of the vertex as the diffuse and as the ambient material, the distance and the spot |
| More than one light | Four different lights together, only the second and the fourth, and two lights with a sum of more than 255 |
| Powers | Specular light with the powers 1, 2, 2.2 and 0, a spot with 2 and 2.2, and powered diffuse light with 2 |
| Second color | Off, added after the texture, two times with a texture that doubles the color, and a sum of more than 255 |
| Lines with light | All pixels of a flat line, and of a smooth line along X and along Y |
| Fog | Four levels, and one of them comes from the depth |
| Smooth colors | All pixels in a triangle, but not the ones with a center on its side |
| Filters | The nearest and the linear filter for a larger picture |

- The expected values are `documented` on the page of the graphics engine. The program calculates them with integers, as the page tells.
- All lengths, areas and scales are powers of 2 or simple ratios. Thus the open questions of the page about the precision have no effect.
- **Powers.** The cosine is 0.8 in each of these checks. By the rule of the page for a [power](hardware/graphics-engine.md#light), 0.8 ^ 2 is 0.6. An exact power gives 0.64, which is a different color. The GE keeps 5 bits of a power, so 2.2 must act as 2.125.
- **Lines.** A line has a length of 32 pixels, so the change of its color is exact. The step for 1 / length that is only `inferred` has no effect.
- On 1.50, all 39 checks passed from the disc and from the stick, with the software driver. They also passed from the disc on the [real GPU](#results-on-a-real-gpu), and the result file was equal. `inferred` from the runs in the emulator of `8e6d02c`
- We put twelve errors into the emulator, one at a time. Each of the 17 new checks failed with one or more of them, and no other check failed:

| Error in the emulator | Checks that failed |
|---|---|
| Only the first light that is on | `lights-four`, `lights-second-and-fourth`, `lights-limit` |
| The sum of the lights has no limit | `lights-limit` |
| An exact power | `power-specular`, `power-specular-bits`, `power-spot`, `power-spot-bits`, `power-diffuse` |
| A power keeps all its bits | `power-specular-bits`, `power-spot-bits` |
| A power of 0 gives the base | `power-specular-zero` |
| The vector between the light and the viewer does not get the length 1 | `power-specular-one`, `power-specular`, `power-specular-bits` |
| The second color is always in the first one | `second-color`, `second-color-double`, `second-color-limit` |
| The second color is always separate | `second-color-off` |
| The second color is never doubled | `second-color-double` |
| The sum with the second color has no limit | `second-color-limit` |
| A flat line has the color of its first vertex | `line-light-flat` |
| The colors of a line start at its last vertex | `line-light-smooth`, `line-light-smooth-along-y` |

- It does not examine a light exactly at the vertex, because the rule is only a `guess`. It also does not examine a power of 512 or more, a second color that changes in a shape, a second color with fog, and smooth lines. [Texels](#texels) has the levels and the smaller picture.

### Vertices

The program has 54 checks. It uses the code of `graphics` for its lists. Most checks compare all 4096 pixels of the buffer, so a pixel outside the figure is also a failure.

| Area | Checks |
|---|---|
| Morphing | The position with 2 and 8 morph vertices, one morph vertex, an index, and the color with its limit and with 16 bits |
| Bones | The second, third and eighth bone, two bones together, 7 weights, a sum of 2, a turned normal, and vertices without weights |
| Bezier surfaces | The area, two patches, 0 divisions, 2 lines of points, the colors of the two triangles, a curve, points and lines |
| Splines | No open edge, all edges open, and only the first edge of U open |
| Surfaces with matrices | The area, the normal with its two signs, and the texture coordinates that the GE makes |
| Limits of a shape | X, Y and Z exactly at W and at -W, and one step outside. Triangles exactly on Z = -W, and one step outside. A position and a sum with 17 bits at the limit |

- The expected values are `documented` on the page of the graphics engine. All weights are powers of 2, and all sides are far from the centers of the pixels. Thus the open questions of the page have no effect.
- Two sources disagree about the bone weights of morph vertices. The program shows the pixels for each of the two rules as a `measure`. A console can give the answer. See [Morphing](hardware/graphics-engine.md#morphing).
- **Limits.** The rules are on the page of the graphics engine, in [Clipping](hardware/graphics-engine.md#clipping) and [Precision of the matrices](hardware/graphics-engine.md#precision-of-the-matrices). W is 1, and one step is 1/32768, the smallest step above 1 with 16 bits. The checks for X, Y and Z draw a rectangle without the clamp of the depth and with it, and add the correct pixels of the two pictures. Thus the correct number is `0x2000`. The page does not name points in these rules, so the program does not use them.
- On 1.50, all 54 checks passed from the disc and from the stick, with the software driver. They also passed from the disc on the [real GPU](#results-on-a-real-gpu), and the result file was equal. `inferred` from the runs in the emulator of `bd3d87c`
- With the deliberate error of the first check, the form with 37 checks gave `FAIL`. For the limits, we put six errors into the shaders of the emulator, one at a time. Each of the 17 checks failed with one or more of them, and no other check failed:

| Error in the shader | Checks that failed |
|---|---|
| A vertex at W is outside | `limit-x-high`, `limit-y-high`, `limit-z-high`, `limit-position-17-bits`, `limit-sum-17-bits` |
| A vertex at -W is outside | `limit-x-low`, `limit-y-low`, `limit-z-low`, `limit-near-triangles` |
| All limits are too large by 1/16384 | The six checks for X, Y and Z with `-outside`, `limit-near-triangles-outside`, `limit-sum-outside` |
| A triangle on Z = -W is clipped | `limit-near-triangles` |
| A sum keeps 17 bits | `limit-sum-17-bits` |
| A position is rounded to the nearest number | `limit-position-17-bits` |

- It does not examine a surface with morph vertices, bones or indices, the lines of a surface with more than one division, the culling of a surface, and points or lines at the limits.

### Texels

The program has 35 checks. It uses the code of `graphics` for its lists, and all its rectangles are in through mode.

| Area | Checks |
|---|---|
| Constant level | Levels 0 to 2, the limits, the nearest level, and the switch for the levels |
| Mixture of two levels | One quarter and one half |
| Level from the size and from the slope | Three sizes, three slopes, and the bias for each of the two |
| Texels of a level | The location of all texels of level 1, and one palette for each level |
| Smaller picture | The nearest and the linear filter with two texels for each pixel |
| Compressed textures | The colors of DXT1 and its alpha, the location of the blocks, and the alpha of DXT3 and DXT5 |
| Dithering | All 16 numbers of the matrix, the limits 0 and 255, RGB565 and clear mode |

- The expected values are `documented` on the page of the graphics engine. The steps between two colors or two values of alpha have no fraction. Thus the open questions about the rounding have no effect.
- On 1.50, all 35 checks passed from the disc and from the stick. With the deliberate error, the result was `FAIL`. `inferred` from the runs in the emulator, with the software driver
- It does not examine levels with perspective, a level that changes in one shape, and many transparent layers with dithering.

### Buffers

A game draws into more than one buffer, and then uses the pixels again. An emulator that keeps the buffers on the GPU of the host must give each new pixel to the memory in time. This program examines that. It has 48 checks and uses the code of `graphics` for its lists.

Each buffer has 64 x 64 pixels, and a line has space for 128. The program puts them one after the other in the graphics memory.

| Area | Checks |
|---|---|
| Buffers in turn | Six frames in two color buffers with one depth buffer. All pixels and all depths agree with a simple model |
| Drawn texture | A buffer as a texture for a second one. A new draw into the first one does not change the copy, and the next use shows the new pixels. A drawn buffer as a swizzled texture, with a different color for each pixel |
| Writes of the CPU | A word, a byte, and the bytes between the drawn pixels and the stride, before a draw and between two draws. The next draw keeps them |
| Reads of the CPU | One buffer while a different one has newer pixels |
| Copy | Between two drawn buffers, from the main memory, and to the main memory |
| Drawn sources | Vertices and a palette that the GE drew as pixels in an earlier list |
| Many buffers | 12 color buffers and 12 depth buffers |
| Second form | A part of a buffer as RGB565, RGBA5551 and RGBA4444, and a buffer with half of the stride |
| Address ranges | Words, half words and bytes that the CPU writes through each of the four [ranges](hardware/graphics-memory.md#second-range) and reads through all of them. All other bytes stay. A picture of the GE, read through the second and the fourth range |

- **Depths.** A console has a [different sequence](hardware/graphics-memory.md#sequence-of-the-depths) for the bytes of a depth buffer, and it depends on the firmware. Our emulator does not have it yet. Thus the checks use the depth test: a draw with "equal" shows which pixels have a depth. The line `turns-depths-for-cpu` only measures how many depths the CPU finds at their place. On a console, the number is probably less than 4096. `inferred` from that rule
- **The end of a list.** The program waits for it before the CPU reads or writes, and the CPU uses addresses without its cache. The vertices and the palette are always from an earlier list, because we do not know if the GE can use its new pixels as commands immediately.
- **Expected values.** They come from the rules on the page of the [graphics engine](hardware/graphics-engine.md). All colors are flat, and all shapes are rectangles in through mode.
- **The width of the ranges.** The rule of the ranges depends on the [width](hardware/graphics-memory.md#address-translation) that the firmware selects. A user program can only change it, and this program does not. Thus it compares 64 KiB with the rule for each of the five widths. The check `ranges-one-width-fits` is correct only if exactly one width explains all words, and the line `ranges-width` tells which one.
- **Depths through the ranges.** The line `turns-depths-fourth-range` measures how many depths the CPU finds at their place through the fourth range. By the rule, a console gives 4096. Our emulator gives less, because it does not have the sequence of the depths. Do not use this line as a fault of a firmware.
- **Alpha.** The checks of RGBA5551 and RGBA4444 use a color where all bits of alpha are 1. Thus they do not need the rule for the bits that the format does not have.
- On 1.50, all 48 checks passed from the disc and from the stick, and the CPU found all 4096 depths at their place. The width was 0, and the CPU found 3362 depths through the fourth range. With the deliberate error, the first check failed and the last line was `FAIL`. `inferred` from the runs in the emulator of `df65e5a`, with the software driver
- We also tried the checks of the ranges with two errors. A program with an incorrect rule gave `FAIL`: no width was correct, and 9 of the 10 checks failed. The emulator of `f0f442e` has only the first range, and it stopped with a message at the first address of the fourth range.
- From commit `0e23a0e`, the emulator keeps 8 color buffers and 8 depth buffers on the GPU. We compared a build with this change and a build without it, and the result files of the first form were equal. The build with the change was from its branch, before the rebase.
- It does not examine depth buffers as a texture, or a picture on the screen.

## Results on 1.50

On 2026-12-29 and 2026-12-30 we ran 19 programs again on 1.50, from the disc and from the stick, with the emulator of `4e55b12` and the software driver. `sound-synthesis` is not one of them. The boot ROM was our own one of that commit, thus before it got the start sequence of the real boot ROM. 36 of the 38 runs gave `PASS`. The two others gave the known results of `module` and `exit` from the stick:

- `module` gave `REFUSED`, with the error `80020148`. See [Modules](#modules).
- `exit` gave `NO RESULT`, because the firmware refused its second start. See [Exit](#exit).

No result was different from the section of its program, and the 38 result files were equal to the last known ones. This is `inferred` from the runs in the emulator.

## Results on a real GPU

Each GPU can round differently, so the suite uses only the software driver. On 2026-12-29 we ran the programs with pictures also on a real GPU, with 1.50, from the disc. It is the AMD Radeon 780M of the host of our virtual machine, through the driver Venus (Mesa 25.0.7). The emulator is from `ca0e015`, and from `8e6d02c` for `shading` and `vertices`.

| Program | Checks | Real GPU | Software driver | Result files |
|---|---|---|---|---|
| `graphics` | 63 | `PASS` | `PASS` | Equal |
| `shading` | 39 | `PASS` | `PASS` | Equal |
| `vertices` | 54 | `PASS` | `PASS` | Equal |
| `texels` | 35 | `PASS` | `PASS` | Equal |
| `buffers` | 48 | `PASS` | `PASS` | Equal |
| `display` | 25 | `PASS` | `PASS` | Equal |
| `dialogs` | 44 | `PASS` | `PASS` | Equal |

These results are `inferred` from the runs. The files are equal also in the `measure` lines. Without the checks that are new in `shading` and `vertices`, they are also equal to the files of `df65e5a`, with the software driver. Thus the later changes of the renderer changed no result. We did not try a different GPU, or a GPU without a virtual machine.

## Results on 6.61 with ARK-4

All results of this section are `inferred` from runs in the emulator only. We did not run the programs on a console. The firmware is 6.61, with the version `ARK 4.20.69 r206` of ARK-4 and its [new cIPL](targets.md#firmware-661-with-ark-4).

| Program | Checks | Stick | Disc | ISO on the stick |
|---|---|---|---|---|
| `module` | 16 | `PASS` A | `PASS` A and H | |
| `threads` | 20 | `PASS` A | `PASS` A, B and H | `PASS` A |
| `files-stick` | 35 | `PASS` A | `PASS` A and H | |
| `files-disc` | 26 | `PASS` A | `PASS` A and H | `PASS` B |
| `memory` | 42 | `PASS` A | `PASS` A and H | |
| `sound` | 31 | `PASS` A | `PASS` A and H | |
| `save-data` | 26 | `PASS` A | `PASS` A and H | `PASS` B |
| `clock` | 56 | `PASS` A | `PASS` A, B and H | |
| `exit` | 8 | `REFUSED` A | `PASS` A and H | |
| `sleep` | 12 | `PASS` B | `PASS` B and H | |
| `graphics` | 63 | `PASS` A | `PASS` A and H | `PASS` B |
| `display` | 25 | `PASS` A | `PASS` A, B and H | |
| `buttons` | 23 | `PASS` A | `PASS` A and H | |
| `shading` | 21 in A, 22 in B, 39 in F and H | `PASS` A and B | `PASS` A, B, F and H | |
| `vertices` | 37 in B, 54 in F and H | `PASS` B | `PASS` B, F and H | |
| `texels` | 35 | `PASS` B | `PASS` B and H | |
| `buffers` | 38 in C, 48 in D, E and H | | `PASS` C, D, E and H | |
| `sound-synthesis` | 97 | `PASS` G | `PASS` G | |

A is the emulator of `6d18eaf`. B is the emulator of `e1ccc66`, where the main CPU has the speed of the PLL and the CPU ratio. C is the emulator of `f0f442e`. D is the emulator of `df65e5a`. E is the emulator of `ca0e015`. F is the emulator of `bd3d87c`. G is the emulator of `8e6d02c`. H is the emulator of `4e55b12`. An empty field tells that we did not run this way.

- **The runs of H.** We ran the 17 programs on 2026-12-30, with our own boot ROM of `4e55b12`. 13 result files were equal to the last known ones. In `clock`, `display`, `sleep` and `sound`, only measured times were different. The difference was 1 or 2 microseconds, and approximately one frame for one time of `sleep`.
- **The refusal.** `exit` starts its own file on the stick a second time with `sceKernelLoadExec`. The firmware gives `80020149`, and PSPSDK names it `ILLEGAL_PERM_CALL`. 1.50 also refuses this start, with a different code. See [Exit](#exit).
- **The clock of the CPU.** The change from A to B changed no result. The time of a delay of 200 ms changed from 200.007 ms to 200.004 ms. The time of the vertical blank changed from 795 to 801 microseconds.
- **The width of the ranges.** `buffers` found the width `0x400` on 6.61, and 0 on 1.50. Thus the two firmware versions examine two forms of the rule. The CPU found 31 depths through the fourth range.
- **The sleep.** The frames for the press of the power switch come from 1.50, and they are also correct for 6.61. The program could open its file after 3 tries.
- **Two differences from 1.50.** 6.61 accepts the automatic slot for the callback of `sleep`. A read from a file that was open before the sleep gives `80020328`, and not `80010013`.

## Expected results

A program compares each result with a value in its source. **No expected value comes from the output of our emulator.**

| Evidence of the value | Line in the result |
|---|---|
| `verified`, `documented` or `inferred` | `ok` or `fail` |
| `guess`, or no value | `measure` |

- The source gives a link to the page with the fact and its label, next to the value.
- A later run on the console of the owner gives the `measure` values. They then become `verified`, and the lines become `ok` or `fail`. The owner must permit each run on the console.
- A result that is different between two firmware versions is a fact about the firmware. Write it on the page, and do not add an exception to the program without evidence.
- Each program can show that it can fail. `make DELIBERATE_ERROR=1` changes the expected value of its first check, and the result must then be `FAIL`. A person can repeat this at any time. All programs gave `FAIL` in this trial on 1.50, except `module`, for which we did not do it.

We do not copy programs, data or expected results of pspautotests, because it has no license.

## When a feature is complete

[testing.md](testing.md#complete-features) and [review.md](review.md) refer to this rule.

- A feature is complete only if a program of the suite examines it, in each way that its line permits.
- If no program is possible, the table of features gives the reason.
- A bug that a game finds gets a check in the suite, if a program can show it. It also gets its test in the lowest tier that can show it.

The suite does not run on each change. A person starts it at these times:

| Time | What runs |
|---|---|
| A change completes a feature | The program of this feature on 1.50 |
| Before we tell that a firmware is supported | All programs on that firmware |
| Before a release | All programs on each supported firmware |

## Place in the tiers

The programs need a firmware, so they are not [tier 2](testing.md#tiers). Tier 2 runs from the reset vector, needs no file of the user, and runs on each change. It stays a separate design.

- In the emulator, the feature suite is a second part of tier 3.
- On a console, the same programs are tier 4.

## Trials

We made a disc with `colors` as `EBOOT.BIN`, without a signature, and with `REGION` `0x8000`. The ELF file was the same as that of the stick. The emulator was that of `62770b8`, without the option `--video-never-ready`. All results are `inferred` from the runs.

| Trial | Result |
|---|---|
| 1.50, first start, then the cross button on the title | The animation plays, and `colors` shows its picture |
| 1.50 with completed settings, no button | The same, by itself. The picture was there at frame 840 |
| 1.50 with a stick: a disc program reads its own file, writes a file to the stick and writes a line to its standard output | The file on the stick is correct. The debug port did not get the line |
| 1.50: the same program starts `colors` from the stick with `sceKernelLoadExec` | The menu shows "The game could not be started. (80020146)" |
| 2.50 with completed settings, no button | The firmware reads the disc, and then shows "The game could not be started. (80020148)" |

The programs of the last trials with the stick are not in git. The disc with `colors` comes from the option `--program`.

The NAND image had the [invented region table](hardware/umd.md#region-codes).

## First work

The first complete way has three programs on 1.50, as `EBOOT.PBP` and as ISO: `module` together with `threads`, the files on the stick and the disc, and `graphics`. The steps are:

1. `invented_disc.py` accepts a program and more files. This is complete.
2. The common code writes the result file and the cells. This is complete.
3. The table and the option `--results`, with tests that use invented result files. A developer without our emulator can use this part. This is complete.
4. `tools/feature_suite.py` starts the programs in the emulator. This is complete.
5. The programs. This is complete.
