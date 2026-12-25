# How to play

This page tells how to start a game with firmware 2.50. We tried each command of this page. See [the tests](#tests).

Do all steps in the folder of this repo. Do the steps of [Preparation](#preparation) one time.

## Preparation

### 1. Install the tools

Install Rust, SDL 3.2.0 or newer, and the PSP compiler of pspdev. See [Build](../README.md#build).

### 2. Copy your files

This repo has no file of Sony. Make the folders for your files:

```bash
mkdir -p firmware/updaters firmware/unpacked firmware/nand firmware/sticks/my-stick firmware/states firmware/games
```

| Your file | Put it here |
|---|---|
| The updater of firmware 2.50, with the name `EBOOT.PBP` | `firmware/updaters/250.PBP` |
| The keys. See [Keys](../firmware/README.md#keys) | `firmware/keys.txt` |
| The image of your UMD, as an ISO file | `firmware/games/my-game.iso` |

Git ignores all these files. Do not share them.

### 3. Build the emulator

```bash
cargo build --profile fast --locked -p psp
```

```bash
make -C bootrom build/bootrom.bin
```

### 4. Make the image of the firmware

```bash
python3 -I tools/pbp.py extract firmware/updaters/250.PBP firmware/unpacked/my-updater
```

```bash
python3 -I tools/psar.py extract firmware/unpacked/my-updater/DATA.PSAR firmware/unpacked/my-firmware
```

```bash
python3 -I tools/nand_image.py firmware/unpacked/my-firmware/ipl/psp_ipl.bin firmware/unpacked/my-firmware/flash0 firmware/nand/my-psp.bin --invented-regions
```

The firmware reads a disc only with the last option.

### 5. Make a Memory Stick

This command makes a stick of 1 GB with the files of the folder `firmware/sticks/my-stick`. The folder can be empty.

```bash
python3 -I tools/stick_image.py firmware/sticks/my-stick firmware/sticks/my-stick.img --megabytes 1024
```

### 6. Do the first setup

```bash
target/fast/psp --boot bootrom/build/bootrom.bin firmware/nand/my-psp.bin firmware/keys.txt 10000000000000 --window --nand-changes firmware/nand/my-psp.changes --syscon-state firmware/nand/my-psp.syscon
```

1. A blue page tells that the setting information is corrupted. This is correct, because the image has no settings. Press circle, which is the key C.
2. Select the language, the time zone, the date and your name. Press the right arrow key to go to the next page.
3. On the last page, press cross, which is the key X.
4. Wait for the menu of the console.
5. Click `End` on the menu bar, or close the window. The program then writes your settings.

**Always end the program in this way.** If the program or the computer stops immediately, you lose only the last changes. The program writes your files approximately 2 seconds after the last change of the console. During a long copy to the Memory Stick, it writes them after 30 seconds. If it stops during such a copy, the files on the stick can be damaged.

## Start the game

Use this command each time, also on the next day:

```bash
target/fast/psp --boot bootrom/build/bootrom.bin firmware/nand/my-psp.bin firmware/keys.txt 10000000000000 --window --nand-changes firmware/nand/my-psp.changes --syscon-state firmware/nand/my-psp.syscon --add-closed-time --memory-stick firmware/sticks/my-stick.img --memory-stick-changes firmware/sticks/my-stick.changes --disc firmware/games/my-game.iso --video-never-ready --menu-state firmware/states/my-game.state
```

The game starts without a button. The window has sound. Click `End` when you want to stop.

These files keep your data between two runs. Copy them together to make a backup:

| File | Contents |
|---|---|
| `firmware/nand/my-psp.changes` | The settings |
| `firmware/nand/my-psp.syscon` | The clock |
| `firmware/sticks/my-stick.changes` | The data that the game saved on the Memory Stick |
| `firmware/states/my-game.state` | The state of `Save` on the menu bar |

## Buttons

Use a controller if you can, because the keyboard has no keys for the analog stick. [Buttons](../README.md#buttons) has the table of all keys and buttons. These are the most important ones:

| PSP | Key |
|---|---|
| Direction buttons | Arrow keys |
| Triangle, circle, cross, square | S, C, X, Z |
| L, R | Q, W |
| START, SELECT | Enter, Backspace |
| HOME | Home |
| Volume up, volume down | Page Up, Page Down |

## Save your progress

There are two ways. The first one is the safer one.

- **In the game.** The game writes its data on the Memory Stick, as on a console. On the next day, start the game again and load the data. Wait some seconds after the game saved, and then the data is also in your file.
- **With the menu bar.** `Save` keeps the complete console at this moment, and the bar shows "Saved". `Load` goes back to this moment. On the next day, start the same command and click `Load`.

Obey these rules for the menu bar:

- There is one state. A new `Save` replaces the old one.
- `Load` also takes the Memory Stick back to the moment of the `Save`. In the same run, you then lose the data that the game saved after it.
- On the next day, `Load` needs the same data on the stick as at the `Save`. If the game saved after your last `Save`, `Load` fails. Thus click `Save` again immediately before `End`.
- A new version of the emulator can refuse an old state. The data of the game on the stick stays correct.

See [Menu bar](menu-bar.md#save-and-load).

## What does not operate now

- **Videos.** There is no video decoder. The option `--video-never-ready` lets the firmware continue without the pictures at the start. A game with a video before its first level does not continue now.
- **Network.** There is no WLAN and no USB. Do not start a game with more than one player.
- **Speed.** The emulator can be slower than a console, and the sound then has gaps. With a software renderer and a busy computer, the first 2450 frames of a game took 116 seconds, and a console needs 41. We did not test a real GPU.
- **Sleep.** Do not press the power switch in a game. Use `Save` and `End`.
- **Newer firmware.** This page is for 2.50. A game that needs a newer version does not start. See [Firmware versions](targets.md).
- **Programs that Sony did not sign.** Firmware 2.50 refuses them.

We tried only one game, up to its main menu.

## Errors

| Message | Reason and correction |
|---|---|
| "Setting information is corrupted." | Usual in the first setup. If it comes later, the file `my-psp.changes` is absent |
| "Set the time and date." after the first setup | The file `my-psp.syscon` is absent. Set the date again |
| "To start, you must update to version ..." | The game needs a newer firmware |
| "The game could not be started. (80020148)" | The program is not from Sony, or the package on the stick is not correct |
| "Corrupted Data" in the list of the Memory Stick | The folder contains no correct package |
| "File exists" | The file is from an earlier trial. Use it, or give a new name in all commands |
| "a disc image must have sectors of 2048 bytes" | The disc is not an ISO file. A CSO file is compressed, so decompress it first |
| "these changes are for a different NAND image" | You made a new image. Use the `.changes` file of this image, or do the first setup again with a new name |
| "the key file does not contain ..." | `firmware/keys.txt` is not complete. See [Keys](../firmware/README.md#keys) |
| "no load: ... No such file or directory" | There is no state. Click `Save` first |
| "no load: the stick has different data ..." | The game saved after the `Save` of the menu bar. Load the data in the game |
| "unknown video unit register at offset 0x112" | The option `--video-never-ready` is absent |
| "the data of the Memory Stick is not saved", or of the NAND or the clock | The program cannot write the file, for example because the disk is full. The terminal shows the reason. Correct it, and the program then writes the file |
| "the CPU stopped at ..." | The emulator does not have this function of the hardware. Send us the complete text of the terminal, but no state and no files of Sony |

The menu bar has space for 58 characters. The terminal shows the complete text.

## Tests

We did all commands of this page in a new copy of the repo, with new files. The build was `074a383`, and we repeated the start of the game with `18aa238`. The window had no display and no sound device, and the presses came from `--press`. We used `Save`, `Load` and `End` with clicks from a changed copy of the program. The game saved its data on the first day. On the next start, it found the data, and `Load` also gave the saved moment.

We did not listen to the sound, and we did not use a real display, a keyboard or a controller for these tests.
