# psp-hardware-emulator

This project emulates the hardware of the Sony PSP. Its goal is to start existing firmware with no changes. The first target is a PSP-1001 with firmware 1.50.

The project is new. It has a CPU and the first devices. It runs the first part of the 1.50 IPL, and then stops at a register that we do not emulate.

- [AGENTS.md](AGENTS.md): the goal, the decisions and the work rules
- [docs/targets.md](docs/targets.md): the firmware versions that we test
- [docs/worktrees.md](docs/worktrees.md): how we divide and merge work
- [docs/testing.md](docs/testing.md): test-driven development and the firmware suite
- [docs/code.md](docs/code.md): how we write code
- [docs/documents.md](docs/documents.md): how we write pages for the wiki
- [docs/review.md](docs/review.md): how we review changes
- [docs/language.md](docs/language.md): how we write
- [docs/hardware/boot.md](docs/hardware/boot.md): the boot sequence and its limits
- [docs/hardware/nand.md](docs/hardware/nand.md): the NAND and its controller
- [docs/hardware/kirk.md](docs/hardware/kirk.md): the cryptographic device
- [docs/hardware/sysreg.md](docs/hardware/sysreg.md): reset, clocks and I/O enable
- [docs/hardware/kernel-start-1.50.md](docs/hardware/kernel-start-1.50.md): the hardware that the 1.50 kernel uses at its start
- [docs/hardware/gpio.md](docs/hardware/gpio.md): the general pins
- [docs/hardware/syscon.md](docs/hardware/syscon.md): the system controller and its serial port
- [docs/hardware/memory-controller.md](docs/hardware/memory-controller.md): how the main memory starts
- [docs/hardware/usb.md](docs/hardware/usb.md): the USB connection
- [docs/hardware/memory-protection.md](docs/hardware/memory-protection.md): the access permissions for memory and devices
- [docs/hardware/memory-stick.md](docs/hardware/memory-stick.md): the controller of the Memory Stick, with no stick
- [docs/hardware/umd.md](docs/hardware/umd.md): the controller of the UMD drive
- [docs/hardware/pwm.md](docs/hardware/pwm.md): three signals with a variable pulse width
- [docs/hardware/media-engine.md](docs/hardware/media-engine.md): the second CPU
- [docs/hardware/audio.md](docs/hardware/audio.md): the audio outputs and the audio input
- [docs/hardware/uart.md](docs/hardware/uart.md): the serial ports for debug text and the remote control
- [docs/hardware/i2c.md](docs/hardware/i2c.md): the I2C port and the clock generator
- [docs/hardware/graphics-memory.md](docs/hardware/graphics-memory.md): how the graphics memory starts
- [docs/hardware/graphics-engine.md](docs/hardware/graphics-engine.md): the graphics engine, its lists and its commands
- [docs/hardware/interrupts.md](docs/hardware/interrupts.md): the interrupt controller
- [docs/hardware/clock-ratio.md](docs/hardware/clock-ratio.md): the CPU clock and the bus clock
- [docs/hardware/timers.md](docs/hardware/timers.md): the kernel clock and the system timers
- [docs/hardware/display.md](docs/hardware/display.md): the framebuffer and the LCD timing
- [docs/hardware/dma.md](docs/hardware/dma.md): the DMA channel that copies memory
- [docs/hardware/cpu.md](docs/hardware/cpu.md): the CPU, its instructions and exceptions

This repo contains no firmware and no keys. You supply your own files. See [firmware/README.md](firmware/README.md).

## Build

You need Rust and the development files of SDL 3.2.0 or newer. On Debian 13, the package is `libsdl3-dev`. The tests also need the software Vulkan driver of Mesa, from the package `mesa-vulkan-drivers`. Only a developer who changes a shader needs `glslc`, from the package with the same name.

```bash
cargo run -p psp
```

This shows a test picture. No firmware shows a picture yet.

To start an IPL, make our boot ROM and a [NAND image](docs/formats/nand-image.md) first. The boot ROM needs the PSP compiler from pspdev.

```bash
make -C bootrom build/bootrom.bin
```

```bash
cargo run --profile fast -p psp -- --boot bootrom/build/bootrom.bin firmware/nand/NAME.bin firmware/keys.txt 300000000
```

The last number is the maximum number of steps. The program shows the debug text of the firmware. Then it tells where the CPU stopped, and why. Add `--window` to see each picture and hear the sound while the machine runs. The window stays open after the last step. It has a [menu bar](docs/menu-bar.md) above the picture. See [Buttons](#buttons) for the keys. Add `--picture FILE.ppm` to write the last picture of the firmware to a file. If the scanout is off, there is no picture, and the program tells this.

Add `--fast-stalls` to copy less pixels from the GPU. This can be faster. The risk is that a program that reads the pixels of a list too early sees old pixels. See [Fast stalls](docs/hardware/graphics-engine.md#fast-stalls).

Add `--pictures FOLDER 60` to write one picture for each 60 frames, for example `FOLDER/frame-00000060.ppm`. The number of the first frame is 1. The program makes the folder if it does not exist. It stops with an error if a file exists, so use a new folder for each run. The pictures stay after a fault of the machine. They can show graphics of Sony, so do not commit them.

Add `--press circle 440 449` to press a button in these frames, with or without a window. You can use the option more than one time. The names are `up`, `right`, `down`, `left`, `triangle`, `circle`, `cross`, `square`, `select`, `start`, `l`, `r`, `home`, `volume-up`, `volume-down`, `display`, `sound` and `power`, which is the power switch. The same options give the same run, if you press nothing in the window.

Add `--nand-changes firmware/nand/NAME.changes` to keep the changes to the NAND for the next run, for example the settings. The image does not change. See [NAND changes](docs/formats/nand-changes.md).

Add `--syscon-state firmware/nand/NAME.syscon` to keep the clock of the console for the next run. Without it, the firmware asks for the date again. Add `--add-closed-time` to move the clock forward by the time that passed after the last run. Then two runs are not equal. See [Syscon state](docs/formats/syscon-state.md).

Add `--disc FILE.iso` to insert the image of a UMD before the start. The program opens the file for reads only. Add `--remove-disc 1300 1599` to keep the disc outside in these frames. The firmware reads the disc only if the NAND image has the [ID storage](docs/formats/nand-image.md#id-storage-input). See [UMD](docs/hardware/umd.md#disc-image).

Add `--disc-region 0x0F` to give the disc only this region code. You can use the option more than one time. Without it, the disc is a game for all regions. A disc with a video needs this option, for example `--disc-region 0x2F`. The firmware compares the codes with the region table of the console. See [Region codes](docs/hardware/umd.md#region-codes).

Add `--memory-stick firmware/sticks/NAME.img` to insert the image of a Memory Stick before the start. The image does not change. Add `--memory-stick-changes firmware/sticks/NAME.changes` to keep the changes for the next run. Without it, they are lost at the end. Add `--remove-memory-stick 1300 1599` to keep the stick outside in these frames. The command `python3 -I tools/stick_image.py FOLDER firmware/sticks/NAME.img` makes an image from a folder. See [Memory Stick image](docs/formats/stick-image.md).

Add `--refuse-disc` to let the drive refuse the disc as not genuine. Usually, the drive accepts each image. See [Refusal](docs/hardware/umd.md#refusal).

Add `--save-state firmware/states/NAME.state STEP` to write the complete state of the machine after this step to a file. The run then continues. You can use the option more than one time. Add `--load-state firmware/states/NAME.state` to continue from that state in a new run, also after a change of the code. This is useful before a stop, because the new run does not do the steps before it.

- The last number of the command, `STEP` and the numbers of the frames always count from the start of the machine, and not from the load.
- Use the same NAND image, the same disc and the same Memory Stick. The buttons come from the options of the new run.
- The state has the changes to the NAND and the data of syscon. Thus `--nand-changes` and `--syscon-state` need new files with `--load-state`.
- The file has 37 MB. It contains data of Sony and of your console, so do not share it or commit it.

See [Saved states](docs/design.md#saved-states).

Add `--watch-pixel X Y FRAME` to show each draw that changes this pixel in this frame. This helps to find a wrong pixel. See [Draws of a pixel](docs/design.md#draws-of-a-pixel).

Add `--draw-pictures FOLDER FRAME` to write a picture after each draw of this frame. See [Pictures of draws](docs/design.md#pictures-of-draws).

Add `--menu-state firmware/states/NAME.state` to give a file to `Save` and `Load` on the [menu bar](docs/menu-bar.md#save-and-load). It needs `--window`.

Add `--accept-certificates` to let KIRK accept each certificate of the console and not examine it. No console does this. See [KIRK](docs/hardware/kirk.md#emulation).

Add `--video-never-ready` to let the firmware continue without its videos, because the emulator has no video decoder. No console does this. See [the option for the video unit](docs/hardware/media-engine.md#option-for-the-video-unit).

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
