# psp-hardware-emulator

> [!WARNING]
> **This project is for firmware development, and not for games.** It copies the hardware accurately, and this makes it slow. In a heavy scene of a game, it is approximately 8 times slower than a console.
>
> **If you want to play games, use [PPSSPP](https://www.ppsspp.org/).**

This project emulates the hardware of the Sony PSP. Its goal is to start existing firmware with no changes. The first target is a PSP-1001 with firmware 1.50.

The emulator copies the hardware and not the functions of the firmware. It does not change the firmware and has no special code for one version.

**To start quickly,** you need `git`, `python3` and the updater of a firmware, which is a file with the name `EBOOT.PBP`:

```bash
git clone https://github.com/JustAWhiteBloodCell/psp-hardware-emulator.git &&
cd psp-hardware-emulator &&
python3 -I tools/start.py /path/to/EBOOT.PBP
```

The last command asks before it installs an absent program. The [quickstart](docs/setup.md#quickstart) tells what you see, and how to start a game.

**With a window in place of the terminal,** use the [desktop app](docs/use-the-app.md). It makes and starts the consoles, and it needs no updater in the command.

This repo contains no firmware, no games and no keys. You supply your own files. See [firmware/README.md](firmware/README.md).

## What operates now

| Firmware | Result |
|---|---|
| 1.50 | The start, the menu with its sound, the settings, the Memory Stick, the title of a disc, the sleep and the power-off. The [firmware suite](docs/testing.md) tests this version |
| 1.51, 1.52, 2.00, 2.01 | The start, the menu, the Memory Stick, the title of a disc and the sleep |
| 2.50 | The same functions as 1.50. A real game also starts, shows its menus, and saves and loads its data on the Memory Stick |
| 6.61 | The start and the menu. The user must supply [files of ARK-4](docs/setup.md#start-661-with-ark-4), or a [dump of the boot ROM](docs/setup.md#start-the-official-661) of the own console. One command makes each of these consoles. With the dump, a picture file, a silent MP3, a changed theme, the sleep and the titles of two real games also operate |
| 2.71 | The start, the menu, a picture file, a silent MP3, a changed theme, the sleep and the title of a real game, with a [dump of the boot ROM](docs/setup.md#start-the-official-271) of the own console. The setup also needs a key that our commands do not give |
| 3.52 | The start, the menu, a picture file, a silent MP3, a changed theme, the sleep and the titles of two real games, with a [dump of the boot ROM](docs/setup.md#start-the-official-352) of the own console |
| 5.50 | The start, the menu, a picture file, a silent MP3, a changed theme, the sleep and the title of a real game, with a [dump of the boot ROM](docs/setup.md#start-the-official-550) of the own console |
| 2.71 and later, without these files | No start. The IPLs of these versions need the bytes of a real [boot ROM](docs/targets.md#boot-rom). You can [dump the one of your own PSP](docs/dump-your-boot-rom.md) with a [magic Memory Stick](docs/magic-memory-stick.md) |

[Firmware targets](docs/targets.md) has all results and their limits.

What does not operate now:

- **Some videos.** A [library](docs/design.md#video-library) decodes the videos. We tried only the videos of one game. The emulator stops at an interlaced video, and at a picture with more than one slice.
- **Custom firmware.** [ARK-4](docs/targets.md#firmware-661-with-ark-4) starts with 6.61 and shows its own menu. If you have a dump of your boot ROM, you can also [install ARK with FasterARK](docs/fasterark.md). We did not try the other functions of ARK, and we did not try PRO.
- **The network.** The emulator has no Wi-Fi.
- **The speed.** Some pages of a game are slower than on a console. We measured a real GPU only [in a virtual machine](docs/speed.md#the-gpu-in-a-virtual-machine).
- **A comparison with a console.** Only some parts, such as the VFPU and a part of the graphics, have results of a real console. The pages in `docs/hardware/` give the evidence for each fact.

## Build

These steps are for Debian 13. Other Linux systems need the same programs, but the packages can have other names. We did not build on Windows or macOS.

**1. Install the packages.**

```bash
sudo apt update
```

```bash
sudo apt install build-essential git curl python3 pkgconf libssl3t64 libsdl3-dev mesa-vulkan-drivers
```

| Package | What needs it |
|---|---|
| `build-essential` | The linker for Rust, and the tools `make` and `gcc` for our boot ROM |
| `git`, `curl` | The downloads of the steps 2, 3 and 5 |
| `pkgconf`, `libsdl3-dev` | The window, the graphics, the sound and the controller. SDL must be 3.2.0 or newer |
| `mesa-vulkan-drivers` | The graphics on an AMD or Intel GPU, or without a GPU. The tests need it too |
| `python3`, `libssl3t64` | The tools for the firmware files |

A computer with an NVIDIA GPU also needs the Vulkan driver of NVIDIA. We did not test this.

**2. Install Rust 1.101 or newer.** This is the command of the [Rust project](https://rust-lang.org/tools/install/). Select the standard installation, and then open a new terminal.

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

**3. Get the source.**

```bash
git clone https://github.com/JustAWhiteBloodCell/psp-hardware-emulator.git
```

```bash
cd psp-hardware-emulator
```

**4. Build the emulator and start it.** The first build downloads the Rust packages.

```bash
cargo run -p psp
```

This shows a test picture, and it needs no firmware. If the window shows these eight color bars, the graphics operate:

![Eight vertical bars: white, yellow, cyan, green, magenta, red, blue and black](docs/pictures/test-picture.png)

**5. Install the PSP compiler, if you want to start a firmware.** Our boot ROM and our programs for the PSP need it. These commands put the [release for Debian](https://pspdev.github.io/installation/debian.html) of the pspdev project into the folder `pspdev` of your home folder:

```bash
curl -L -o /tmp/pspdev.tar.gz https://github.com/pspdev/pspdev/releases/latest/download/pspdev-debian-latest.tar.gz
```

```bash
tar -xzf /tmp/pspdev.tar.gz -C ~
```

```bash
make -C bootrom build/bootrom.bin
```

**6. Run the checks, if you want to change the code.** They need the PSP compiler, but no file of the firmware.

```bash
tools/check.sh
```

A person who changes a shader also needs the package `glslc`.

## Start a firmware

To play a game, follow the steps of [How to play](docs/playing.md).

The option `--console FOLDER` finds all files of one console in its folder. A new clone has no such folder. [From an empty clone to the menu](docs/setup.md) makes it. The commands below give each file separately, for example for a test.

You need these files:

1. `firmware/keys.txt`, with your [keys](firmware/README.md#keys)
2. A [NAND image](docs/formats/nand-image.md#full-image) from your updater, or a dump of your console
3. Our boot ROM, from step 5 of [Build](#build)

Then start the firmware:

```bash
cargo run --profile fast -p psp -- --boot bootrom/build/bootrom.bin firmware/nand/NAME.bin firmware/keys.txt 300000000
```

The last number is the maximum number of steps. The program shows the debug text of the firmware. Then it tells where the CPU stopped, and why. Add `--window` to see each picture and hear the sound while the machine runs. The window stays open after the last step. It has a [menu bar](docs/menu-bar.md) above the picture. See [Buttons](#buttons) for the keys. The GPU draws the [window](docs/design.md#window). If the picture is not smooth, add `--sdl-window` to use the [renderer of SDL](docs/playing.md#if-the-picture-is-not-smooth). You can also [compare the two](docs/speed.md#your-display) on your display. Add `--picture FILE.ppm` to write the last picture of the firmware to a file. If the scanout is off, there is no picture, and the program tells this.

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

The [index of the documents](docs/README.md) lists all pages. Good first pages:

- [From an empty clone to the menu](docs/setup.md): all steps for a new person
- [How to play](docs/playing.md): from your files to a game
- [Firmware targets](docs/targets.md): what operates in each version
- [Design](docs/design.md): the parts of the emulator
- [Hardware sources](docs/hardware/sources.md): where our facts come from
- [AGENTS.md](AGENTS.md): the goal, the decisions and the work rules

## License

Copyright (C) 2026 White Blood Cell and the contributors.

This project is free software. You can give it to other people and change it under the terms of the GNU General Public License, version 3 or (as you prefer) a later version. There is no warranty. The file [LICENSE](LICENSE) has the full text.

- The license is for our own code and documents. Firmware, games and keys are not part of the project.
- Some data in the tests and in one shader come from other projects, and keep their own terms. [Credits](docs/credits.md#what-we-took) has the list.
- The libraries that we use keep their own licenses. [Rust rules](docs/rust.md#dependencies) has the list, and `licenses/` has the texts.
- The names and the graphics of the PSP belong to Sony. Sony has no relation to this project.
