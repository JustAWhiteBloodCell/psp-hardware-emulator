# psp-hardware-emulator

This project emulates the hardware of the Sony PSP. Its goal is to start existing firmware with no changes. The first target is a PSP-1001 with firmware 1.50.

The emulator copies the hardware and not the functions of the firmware. It does not change the firmware and has no special code for one version.

This repo contains no firmware, no games and no keys. You supply your own files. See [firmware/README.md](firmware/README.md).

## What operates now

| Firmware | Result |
|---|---|
| 1.50 | The start, the menu with its sound, the settings, the Memory Stick, the title of a disc, the sleep and the power-off. The [firmware suite](docs/testing.md) tests this version |
| 1.51, 1.52, 2.00, 2.01 | The start and the menu |
| 2.50 | The same functions as 1.50. A real game also starts, shows its menus, and saves and loads its data on the Memory Stick |
| 6.61 | The start and the menu, but only with a [file of ARK-4](docs/targets.md#firmware-661-with-ark-4) from the user |
| 2.71 and later, without this file | No start. The IPL of 2.71 and that of 6.61 need the bytes of a real [boot ROM](docs/targets.md#boot-rom), and we do not have a dump |

[Firmware targets](docs/targets.md) has all results and their limits.

What does not operate now:

- **Some videos.** A [library](docs/design.md#video-library) decodes the videos. We tried only the videos of one game. The emulator stops at an interlaced video, and at a picture with more than one slice.
- **Custom firmware.** [ARK-4](docs/targets.md#firmware-661-with-ark-4) starts with 6.61 and shows its own menu. We did not try its other functions, and we did not try PRO.
- **The network.** The emulator has no Wi-Fi.
- **The speed.** Some pages of a game are slower than on a console. We did not test a computer with a real GPU.
- **A comparison with a console.** Only some parts, such as the VFPU and a part of the graphics, have results of a real console. The pages in `docs/hardware/` give the evidence for each fact.

## Build

You need Rust and the development files of SDL 3.2.0 or newer. On Debian 13, the package is `libsdl3-dev`. The tests also need the software Vulkan driver of Mesa, from the package `mesa-vulkan-drivers`. Only a developer who changes a shader needs `glslc`, from the package with the same name.

```bash
cargo run -p psp
```

This shows a test picture, and it needs no firmware.

## Start a firmware

To play a game, follow the steps of [How to play](docs/playing.md).

The option `--console FOLDER` of that page finds all files of one console in its folder. The commands below give each file separately, for example for a test.

Make these files first:

1. `firmware/keys.txt`, with your [keys](firmware/README.md#keys)
2. A [NAND image](docs/formats/nand-image.md#full-image) from your updater, or a dump of your console
3. Our boot ROM, which needs the PSP compiler from pspdev:

```bash
make -C bootrom build/bootrom.bin
```

Then start the firmware:

```bash
cargo run --profile fast -p psp -- --boot bootrom/build/bootrom.bin firmware/nand/NAME.bin firmware/keys.txt 300000000
```

The last number is the maximum number of steps. The program shows the debug text of the firmware. Then it tells where the CPU stopped, and why. Add `--window` to see each picture and hear the sound while the machine runs. The window stays open after the last step. It has a [menu bar](docs/menu-bar.md) above the picture. See [Buttons](#buttons) for the keys. Add `--picture FILE.ppm` to write the last picture of the firmware to a file. If the scanout is off, there is no picture, and the program tells this.

### Pictures and buttons

Add `--pictures FOLDER 60` to write one picture for each 60 frames, for example `FOLDER/frame-00000060.ppm`. The number of the first frame is 1. The program makes the folder if it does not exist. It stops with an error if a file exists, so use a new folder for each run. The pictures stay after a fault of the machine. They can show graphics of Sony, so do not commit them.

Add `--press circle 440 449` to press a button in these frames, with or without a window. You can use the option more than one time. The names are `up`, `right`, `down`, `left`, `triangle`, `circle`, `cross`, `square`, `select`, `start`, `l`, `r`, `home`, `volume-up`, `volume-down`, `display`, `sound` and `power`, which is the power switch. The same options give the same run, if you press nothing in the window.

Add `--move-stick 128 0 440 499` to move the analog stick up in these frames. The first number is the horizontal position, from 0 (left) to 255 (right). The second number is the vertical position, from 0 (up) to 255 (down). In these frames, the stick of the window has no effect. If two of these options have the same frame, the last option applies.

### Settings, clock, disc and Memory Stick

Add `--nand-changes firmware/nand/NAME.changes` to keep the changes to the NAND for the next run, for example the settings. The image does not change. See [NAND changes](docs/formats/nand-changes.md).

Add `--syscon-state firmware/nand/NAME.syscon` to keep the clock of the console for the next run. Without it, the firmware asks for the date again. Add `--add-closed-time` to move the clock forward by the time that passed after the last run. Then two runs are not equal. See [Syscon state](docs/formats/syscon-state.md).

Add `--disc FILE.iso` to insert the image of a UMD before the start. The program opens the file for reads only. Add `--remove-disc 1300 1599` to keep the disc outside in these frames. The firmware reads the disc only if the NAND image has the [ID storage](docs/formats/nand-image.md#id-storage-input). See [UMD](docs/hardware/umd.md#disc-image).

Add `--disc-region 0x0F` to give the disc only this region code. You can use the option more than one time. Without it, the disc is a game for all regions. A disc with a video needs this option, for example `--disc-region 0x2F`. The firmware compares the codes with the region table of the console. See [Region codes](docs/hardware/umd.md#region-codes).

Add `--memory-stick firmware/sticks/NAME.img` to insert the image of a Memory Stick before the start. The image does not change. Add `--memory-stick-changes firmware/sticks/NAME.changes` to keep the changes for the next run. Without it, they are lost at the end. Add `--remove-memory-stick 1300 1599` to keep the stick outside in these frames. The command `python3 -I tools/stick_image.py FOLDER firmware/sticks/NAME.img` makes an image from a folder. See [Memory Stick image](docs/formats/stick-image.md).

Add `--show-reads` to see at the end which sectors of the disc and of the stick the guest read. See [Sectors that the guest read](docs/design.md#sectors-that-the-guest-read).

Add `--refuse-disc` to let the drive refuse the disc as not genuine. Usually, the drive accepts each image. See [Refusal](docs/hardware/umd.md#refusal).

### Saved states

Add `--save-state firmware/states/NAME.state STEP` to write the complete state of the machine after this step to a file. The run then continues. You can use the option more than one time. Add `--load-state firmware/states/NAME.state` to continue from that state in a new run, also after a change of the code. This is useful before a stop, because the new run does not do the steps before it.

- The last number of the command, `STEP` and the numbers of the frames always count from the start of the machine, and not from the load.
- Use the same NAND image, the same disc and the same Memory Stick. The buttons come from the options of the new run.
- The state has the changes to the NAND and the data of syscon. Thus `--nand-changes` and `--syscon-state` need new files with `--load-state`.
- The file has 37 MB. It contains data of Sony and of your console, so do not share it or commit it.

See [Saved states](docs/design.md#saved-states).

Add `--menu-state firmware/states/NAME.state` to give a file to `Save` and `Load` on the [menu bar](docs/menu-bar.md#save-and-load). It needs `--window`.

### Tools for a developer

Add `--watch-pixel X Y FRAME` to show each draw that changes this pixel in this frame. This helps to find a wrong pixel. See [Draws of a pixel](docs/design.md#draws-of-a-pixel).

Add `--draw-pictures FOLDER FRAME` to write a picture after each draw of this frame. See [Pictures of draws](docs/design.md#pictures-of-draws).

### Options that no console has

Add `--fast-stalls` to copy less pixels from the GPU. This can be faster. The risk is that a program that reads the pixels of a list too early sees old pixels. See [Fast stalls](docs/hardware/graphics-engine.md#fast-stalls).

Add `--accept-certificates` to let KIRK accept each certificate of the console and not examine it. No console does this. See [KIRK](docs/hardware/kirk.md#emulation).

Add `--video-never-ready` to let the firmware continue without its videos, for example if the emulator does not support one. No console does this. See [the option for the video unit](docs/hardware/media-engine.md#option-for-the-video-unit).

### Buttons

| PSP | Key | Controller |
|---|---|---|
| Direction buttons | Arrow keys | Direction pad |
| Triangle, circle, cross, square | S, C, X, Z | The top, right, bottom and left button |
| L, R | Q, W | The shoulder buttons |
| START, SELECT | Enter, Backspace | Start, Back |
| HOME | Home | Guide |
| Volume up, volume down | Page Up, Page Down | |
| Display, sound | D, M | |
| Power switch | P | |
| Analog stick | | The left stick |

A short press of the power switch starts the sleep, and a press of more than two seconds switches the console off. In the two states, a new press starts the console again.

A letter is a position on a US keyboard. The keyboard has no keys for the analog stick. The table of the keys is in [`crates/psp/src/input.rs`](crates/psp/src/input.rs).

## Documents

- [AGENTS.md](AGENTS.md): the goal, the decisions and the work rules
- [docs/targets.md](docs/targets.md): the firmware versions and the custom firmware
- [docs/design.md](docs/design.md): the parts of the emulator and their interfaces
- [docs/menu-bar.md](docs/menu-bar.md): the menu bar in the window
- [docs/guest-programs.md](docs/guest-programs.md): our own programs for the PSP
- [docs/testing.md](docs/testing.md): test-driven development and the firmware suite
- [docs/worktrees.md](docs/worktrees.md): how we divide and merge work
- [docs/code.md](docs/code.md) and [docs/rust.md](docs/rust.md): how we write code
- [docs/review.md](docs/review.md): how we review changes
- [docs/documents.md](docs/documents.md) and [docs/language.md](docs/language.md): how we write

**File formats** are in `docs/formats/`: [NAND image](docs/formats/nand-image.md), [NAND changes](docs/formats/nand-changes.md), [syscon state](docs/formats/syscon-state.md), [saved state](docs/formats/saved-state.md), [Memory Stick image](docs/formats/stick-image.md), [invented disc](docs/formats/invented-disc.md), [PBP package](docs/formats/pbp.md), [PSAR archive](docs/formats/psar.md) and [~PSP module](docs/formats/psp-module.md).

**Hardware** is in `docs/hardware/`:

| Part | Pages |
|---|---|
| Start | [Boot sequence](docs/hardware/boot.md), [Boot ROM](docs/hardware/boot-rom.md), [Our own IPL](docs/own-ipl.md), [Dump of the boot ROM](docs/hardware/boot-rom-dump.md), [Hardware that the 1.50 IPL uses](docs/hardware/ipl-1.50.md), [What the IPL leaves for the kernel](docs/hardware/ipl-handover.md), [Hardware that the 1.50 kernel uses at its start](docs/hardware/kernel-start-1.50.md), [Start of custom firmware](docs/hardware/cfw-start.md) |
| CPU | [CPU](docs/hardware/cpu.md), [FPU](docs/hardware/fpu.md), [VFPU](docs/hardware/vfpu.md), [Interrupt controller](docs/hardware/interrupts.md), [Timers](docs/hardware/timers.md), [Clock ratio](docs/hardware/clock-ratio.md) |
| Memory | [Memory map](docs/hardware/memory.md), [Main memory controller](docs/hardware/memory-controller.md), [Memory protection](docs/hardware/memory-protection.md), [DMA copy channel](docs/hardware/dma.md), [DMA controller for the audio and the Memory Stick](docs/hardware/dma-controller.md) |
| Graphics | [Graphics engine](docs/hardware/graphics-engine.md), [Graphics memory control](docs/hardware/graphics-memory.md), [Display](docs/hardware/display.md) |
| Sound and video | [Media Engine](docs/hardware/media-engine.md), [VME](docs/hardware/vme.md), [Audio](docs/hardware/audio.md), [Video decoder](docs/hardware/video-decoder.md) |
| Storage | [NAND](docs/hardware/nand.md), [Measurement of the NAND time](docs/hardware/nand-time.md), [Memory Stick](docs/hardware/memory-stick.md), [Memory Stick media](docs/hardware/memory-stick-media.md), [UMD drive](docs/hardware/umd.md) |
| System | [System registers](docs/hardware/sysreg.md), [Syscon](docs/hardware/syscon.md), [KIRK](docs/hardware/kirk.md), [GPIO](docs/hardware/gpio.md), [I2C port, clock generator and audio codec](docs/hardware/i2c.md), [PWM](docs/hardware/pwm.md), [UART](docs/hardware/uart.md), [USB](docs/hardware/usb.md) |
| Evidence | [Hardware sources](docs/hardware/sources.md) |
