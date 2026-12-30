# How to play

This page tells how to start a game with firmware 2.50. One command does all steps of [Preparation](#preparation) and starts the game. The [quickstart](setup.md#quickstart) explains it:

```bash
python3 -I tools/start.py /path/to/EBOOT.PBP "/path/to/game.iso"
```

The steps below are for a person who wants to do each part separately. We tried each command of this page. See [the tests](#tests).

Do all steps in the folder of this repo. Do the steps of [Preparation](#preparation) one time.

## Preparation

### 1. Install the tools

Do the steps [1](setup.md#1-install-the-packages-rust-and-the-psp-compiler) and [2](setup.md#2-get-the-source) of the setup.

### 2. Copy your files

This repo has no file of Sony. Make the folders for your files:

```bash
mkdir -p firmware/updaters firmware/unpacked firmware/consoles/psp-250 firmware/sticks/my-stick firmware/games
```

| Your file | Put it here |
|---|---|
| The updater of firmware 2.50, with the name `EBOOT.PBP`. This is not the updater of 1.50 | `firmware/updaters/250.PBP` |
| The keys. [Step 4](setup.md#4-make-the-key-file) of the setup makes this file | `firmware/keys.txt` |
| The image of your UMD, as an ISO file | `firmware/games/my-game.iso` |

This command copies the updater. Replace the path in the first line:

```bash
UPDATER=/path/to/EBOOT.PBP
cp "$UPDATER" firmware/updaters/250.PBP
```

Git ignores all these files. Do not share them.

### 3. Build the emulator

Do [step 5](setup.md#5-build-the-boot-rom-and-the-emulator) of the setup.

### 4. Make the image of the firmware

```bash
python3 -I tools/pbp.py extract firmware/updaters/250.PBP firmware/unpacked/my-updater-250
```

```bash
python3 -I tools/psar.py extract firmware/unpacked/my-updater-250/DATA.PSAR firmware/unpacked/my-firmware-250
```

```bash
python3 -I tools/nand_image.py firmware/unpacked/my-firmware-250/ipl/psp_ipl.bin firmware/unpacked/my-firmware-250/flash0 firmware/consoles/psp-250/nand.bin --invented-regions --flash1 firmware/unpacked/my-firmware-250/flash1
```

The firmware reads a disc only with the option `--invented-regions`. With the last option, the first start has [no blue page](setup.md#folders-of-flash1).

### 5. Make a Memory Stick

This command makes a stick of 1 GB with the files of the folder `firmware/sticks/my-stick`. The folder can be empty.

```bash
python3 -I tools/stick_image.py firmware/sticks/my-stick firmware/consoles/psp-250/stick.img --megabytes 1024
```

### 6. Do the first setup

```bash
target/fast/psp --console firmware/consoles/psp-250
```

1. If a blue page tells that the setting information is corrupted, press circle, which is the key C. This is correct for a console with 1.50 to 1.52, and for an older console that has no folders of `flash1`. With 6.61, [do not press it](#errors).
2. Select the language, the time zone, the date and your name. Press the right arrow key to go to the next page.
3. On the last page, press cross, which is the key X.
4. Wait for the menu of the console.
5. Click `End` on the menu bar, or close the window. The program then writes your settings.

**Always end the program in this way.** If the program or the computer stops immediately, you lose only the last changes. The program writes your files approximately 2 seconds after the last change of the console. During a long copy to the Memory Stick, it writes them after 30 seconds. If it stops during such a copy, the files on the stick can be damaged.

## Start the game

Use this command each time, also on the next day:

```bash
target/fast/psp --console firmware/consoles/psp-250 --disc firmware/games/my-game.iso
```

The game starts without a button. The window has sound. Click `End` when you want to stop.

### Files of a console

The folder of a console has these files. Git does not copy it, so a new computer needs a private copy, or the steps of [the setup](setup.md). Copy the complete folder to make a backup.

| File | Contents | Who makes it |
|---|---|---|
| `nand.bin` | The image of the firmware | You |
| `stick.img` | The Memory Stick at its start. It can be absent | You |
| `firmware-version` | The version of the firmware, for example `2.50`. It can be absent | `tools/start.py` |
| `custom-firmware` | The text `ARK-4`. Only a console with ARK-4 has it | `tools/start.py` |
| `nand.changes` | The settings | The program |
| `syscon` | The clock | The program |
| `stick.changes` | The data that the game saved on the Memory Stick | The program |
| `menu.state` | The state of `Save` on the menu bar | The program |
| `lock` | Nothing. It shows that a program uses the folder | The program |

- The program never changes `nand.bin` and `stick.img`.
- Only one program can use a folder at the same time. A second start waits 3 seconds for the end of the first program, which possibly still saves. Then it gives an error and changes nothing. The system removes this lock when the first program ends, also after a crash, so you never have to delete the file `lock`. A run with `--boot` does not look at the lock.
- A different folder is a different console, for example with a different firmware.
- The keys and the boot ROM are the same for all consoles. The program reads them from `firmware/keys.txt` and `bootrom/build/bootrom.bin`. For one start, you can use [your own dump](#use-your-own-boot-rom-dump) of the boot ROM.
- `--console` opens the window and also moves the clock by the time that passed after the last run. You can add each option of [`--boot`](../README.md#start-a-firmware).
- If you have files from the older commands with `--boot`, copy them into a folder with these names. The program does not do this.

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
| Power switch | P |

A short press of the power switch starts the sleep of the console, also in a game. The next press ends it, and the game continues. If you click `End` during the sleep, the next start is a new start of the console. The game then has only the data that it saved.

## A black window at the first start

If your computer uses a software driver in place of a GPU, the first start stops for approximately 8 seconds while the window is black. **Wait until the logo comes.** During this time, the window does not react, and `End` operates only after it.

- **Reason.** The driver must first compile the graphics programs of the emulator. It keeps the results, so the next start is usually fast.
- **It can occur again** after an update of the driver or of the emulator.
- **With a GPU,** we did not see this stop. We tried only the [GPU in a virtual machine](speed.md#the-first-start).

## Use your own boot ROM dump

The boot ROM is the first program of a console. The emulator has [our own version](hardware/boot-rom.md), and **you do not need a dump for the firmware of this page.** If you have a console, you can use its real boot ROM:

1. Make the dump with the steps of [Dump your boot ROM](dump-your-boot-rom.md). Use only a dump of your own console, and do not give it to other people.
2. Keep the file in the folder `firmware`, for example as `firmware/my-bootrom.bin`. Git ignores this folder.
3. Use your usual command, and add `--boot-rom` with the file:

   ```bash
   python3 -I tools/start.py /path/to/EBOOT.PBP --boot-rom firmware/my-bootrom.bin
   ```

   If you start the emulator without `tools/start.py`, use this command:

   ```bash
   target/fast/psp --console firmware/consoles/psp-250 --boot-rom firmware/my-bootrom.bin
   ```

- The option applies only to this start, so add it each time. Without it, the emulator uses our own version.
- The file must have exactly 4,096 bytes. If it does not, the command tells the size of your file and stops. It does not examine the contents.
- With this option and without `--ark`, `tools/start.py` makes the [official 6.61](setup.md#start-the-official-661). This console needs the option at each start.
- A saved state continues also with a different boot ROM, but the emulator shows a warning.
- The [desktop app](launcher.md#consoles) does not have this option.

## If the picture is not smooth

The GPU draws the window. We did not measure this on a real display, so the picture can be less smooth on your computer. Then use the renderer of SDL:

1. Close the emulator.
2. Use your usual command, and add `--sdl-window` at its end:

   ```bash
   python3 -I tools/start.py /path/to/EBOOT.PBP "/path/to/game.iso" --sdl-window
   ```

   If you start the emulator without `tools/start.py`, use this command:

   ```bash
   target/fast/psp --console firmware/consoles/psp-250 --disc firmware/games/my-game.iso --sdl-window
   ```

- The option applies only to this start, so add it each time.
- The [desktop app](launcher.md#consoles) does not have this option.
- If the GPU cannot draw the window, the emulator uses the renderer of SDL without this option. It then shows a warning that starts with `the renderer of SDL draws the window`.
- To find the better window with numbers, [compare the two](speed.md#your-display).

A game that is [slower than the console](speed.md) is not smooth with the two windows.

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

- **Videos.** A video plays, also before the first level of a game. We tried the videos of one game only, and nobody compared them with a console. A video that the emulator does not support stops it with a message.
- **The first level.** It starts, but it is slow and needs much memory. With a software renderer, 2000 frames took 510 seconds, and approximately 1400 of them were in the level. A console needs 33 seconds for them.
- **Network.** There is no WLAN and no USB. Do not start a game with more than one player.
- **Speed.** The emulator can be slower than a console, and the sound then has gaps. With a software renderer and a busy computer, the first 2450 frames of a game took 116 seconds, and a console needs 41. We measured a real GPU only [in a virtual machine](speed.md#the-gpu-in-a-virtual-machine).
- **Newer firmware.** This page is for 2.50. A game that needs a newer version does not start. For such a game, [start 6.61 with ARK-4](setup.md#start-661-with-ark-4), or [with your dump](setup.md#start-the-official-661). [5.50](setup.md#start-the-official-550) also starts with your dump. See also [Firmware versions](targets.md). You can also [install ARK with FasterARK](fasterark.md).
- **Programs that Sony did not sign.** Firmware 2.50 refuses them.

We tried only one game: its title, its player name, the pages of its menus and the start of its first level.

## Errors

| Message | Reason and correction |
|---|---|
| "Setting information is corrupted." | Usual in the first setup of 1.50 to 1.52, and of an image of 2.00 to 2.50 without the [folders of `flash1`](setup.md#folders-of-flash1). Press circle. The menu came after this in our runs with these versions. If it comes later, the file `nand.changes` is absent |
| The same text with 6.61 | The image has no folders of `flash1`. **Do not press circle**, because the [repair destroys the partition table in `nand.changes`](formats/nand-image.md#repair-with-661). Click `End`, and [make a new console](setup.md#start-661-with-ark-4) with `--console firmware/consoles/NAME` |
| "Set the time and date." after the first setup | The file `syscon` is absent. Set the date again |
| "To start, you must update to version ..." | The game needs a newer firmware. See [6.61 with ARK-4](setup.md#start-661-with-ark-4) |
| "The disc could not be read." | The usual cause is an image without region codes, made without `--invented-regions` (`inferred` from [two runs](setup.md#a-disc-without-region-codes)). Make a new image with this option in a new folder of a console, and do the first setup again. Other causes: the [type of the disc](hardware/umd.md#region-codes) does not agree with its region codes, or the ISO file has no [CD-XA data](hardware/umd.md#disc-image) |
| "The game could not be started. (80020148)" | The program is not from Sony, or the package on the stick is not correct |
| "Corrupted Data" in the list of the Memory Stick | The folder contains no correct package |
| "... does not exist. See docs/playing.md" | You did not do a step of the [preparation](#preparation), or the name of the file is wrong |
| "... is in use by a different program" | The emulator already runs with this folder. End that program first. If you closed its window, it still saves its files, so wait and start again |
| "File exists" | The file is from an earlier trial. Use it, or give a new name in all commands |
| "a disc image must have sectors of 2048 bytes" | The disc is not an ISO file. A CSO file is compressed, so decompress it first |
| "these changes are for a different NAND image" | You made a new image. Use the old image again, or make a new folder and do the first setup again |
| "the key file does not contain ..." | `firmware/keys.txt` is not complete. See [Keys](../firmware/README.md#keys) |
| "no load: ... No such file or directory" | There is no state. Click `Save` first |
| "no load: the stick has different data ..." | The game saved after the `Save` of the menu bar. Load the data in the game |
| "video unit does not support ..." | The emulator cannot show this video. Add the option `--video-never-ready` to continue without videos |
| "the data of the Memory Stick is not saved", or of the NAND or the clock | The program cannot write the file, for example because the disk is full. The terminal shows the reason. Correct it, and the program then writes the file |
| "the CPU stopped at ..." | The emulator does not have this function of the hardware. Send us the complete text of the terminal, but no state and no files of Sony |

The menu bar has space for 58 characters. The terminal shows the complete text.

## Tests

We did the commands of this page in a new copy of the repo, with new files. We did not repeat the build, and we used the finished program. The window had no display and no sound device, and the presses came from `--press`. In place of a click on `End`, we sent SIGTERM.

- **First day.** The setup of the console, the start of the game, the name of the player and the save.
- **Second day.** The game found its data. We changed two settings, saved them and loaded them again. Then the console went to sleep and woke up in the game.
- **Third day.** The game had the changed settings.
- **Videos and the first level.** With the build of `62770b8` and without `--video-never-ready`, the game loaded its data. We started a new campaign and saw its first video for 30 seconds. START ended the video. The briefing, the equipment and the first level showed, and we did not see a fault. We did not play the level. These runs used the options of `--boot`, with saved states between them.
- **`Save`, `Load` and `End`.** We used them with clicks in an older build, `074a383`, with the options of `--boot`. We did not repeat this with `--console`.
- **A stop with no end.** We stopped a run with SIGKILL after the game saved. The files of the NAND and the stick were equal to those of a run with a correct end.

We did not listen to the sound, and we did not use a real display, a keyboard or a controller for these tests.
