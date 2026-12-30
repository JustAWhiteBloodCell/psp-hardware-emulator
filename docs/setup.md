# From an empty clone to the menu

This lesson starts the menu of firmware 1.50 on a computer that has nothing yet. The picture shows the result: the menu with the column "Game".

![The menu of firmware 1.50 with the column Game](pictures/150-menu.png)

*Firmware 1.50. The graphics belong to Sony. [This command](#how-we-made-the-pictures) made the picture.*

## Before you start

- **A computer with Debian 13.** A different Linux system needs the same programs, but its packages have other names.
- **The updater of a firmware from Sony.** It is a file with the name `EBOOT.PBP`. The [quickstart](#quickstart) accepts each version from 1.50 to 2.50. 6.61 also needs [files of ARK-4](#start-661-with-ark-4) or a [dump of your boot ROM](#start-the-official-661). 2.71 [needs a dump and one more key](#start-the-official-271). [3.52](#start-the-official-352) and [5.50](#start-the-official-550) need a dump. [The steps](#the-steps) are for 1.50. This repo has no firmware, and this page does not tell where to get it.
- **A connection to the Internet**, for the downloads.

Git ignores all your files in the folder `firmware/`. Do not share them.

**Git does not copy the files in `firmware/`.** Thus a new clone on a different computer has no firmware, no keys and no console. Do these steps on each computer, or make a private copy of these files:

- The folder of your console, for example `firmware/consoles/psp-150`
- Your key file `firmware/keys.txt`
- The boot ROM `bootrom/build/bootrom.bin`. You can also build it again in step 5

To play a game, you need the updater of 2.50. Do the steps 1, 2, 4 and 5 here, and then continue with [How to play](playing.md). The key file of step 4 is sufficient for 2.50 too.

## Quickstart

If you do not want to use a terminal after the first command, use the [desktop app](use-the-app.md). It does the same steps in a window.

You need `git`, `python3` and your updater. Replace the path in the last line:

```bash
git clone https://github.com/JustAWhiteBloodCell/psp-hardware-emulator.git &&
cd psp-hardware-emulator &&
python3 -I tools/start.py /path/to/EBOOT.PBP
```

The last command does everything else. If a program is absent, it asks before it installs it. Then it makes the keys, the emulator, the console and an empty Memory Stick, and starts the console. The first time, it needs the Internet and some minutes for the build. **Later, use only the last command.** It then starts the console with your settings.

If your updater is on a web server, you can give its address, which starts with `https://`, in place of the path. The command then loads the file one time.

**To start a game,** add its ISO file. We tried a game with firmware 2.50, and with [6.61](#start-661-with-ark-4). With the official 2.71, 3.52, 5.50 and 6.61, we tried only the [start to the title](targets.md#tests-with-the-official-271-352-550-and-661):

```bash
python3 -I tools/start.py /path/to/EBOOT.PBP "/path/to/game.iso"
```

**Without a GPU, the first start can stop for approximately 8 seconds** while the window is black. Wait, because this is not a fault. [How to play](playing.md#a-black-window-at-the-first-start) tells the reason.

Do these steps at the first start:

1. If a blue page tells that the settings are corrupted, press the key C. This is correct for a console with 1.50 to 1.52, and for an older console that has no folders of `flash1`. With 6.61, [do not press it](playing.md#errors).
2. Select your settings, and press the right arrow key for each next page.
3. Press the key X on the last page.
4. When you see the menu, the console is ready. If you gave a game, click `End` above the picture. The window then opens again with your game.

- **The version of the firmware** must be as new as the game needs. [Firmware targets](targets.md) tells what operates in each version. Each version gets its own console in `firmware/consoles`.
- **A real boot ROM.** Without an option, the console uses our own boot ROM. If you have a [dump of your console](dump-your-boot-rom.md), you can [use it](playing.md#use-your-own-boot-rom-dump) with `--boot-rom`. You do not need it for these steps.
- **A different game** is a different path in the same command. See [Insert a disc or a Memory Stick](#insert-a-disc-or-a-memory-stick) for your own files on the stick.

The steps below do the same work with one command for each part, and they explain it. [How to play](playing.md) has the steps for 2.50, the keys and the errors.

## The steps

### 1. Install the packages, Rust and the PSP compiler

The [README](../README.md#build) tells what each package is for. Install the packages:

```bash
sudo apt update
```

```bash
sudo apt install build-essential git curl python3 pkgconf libssl3t64 libsdl3-dev mesa-vulkan-drivers
```

Install [Rust](https://rust-lang.org/tools/install/) 1.101 or newer. Select the standard installation:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

This command makes `cargo` available in this terminal. A new terminal does not need it:

```bash
. "$HOME/.cargo/env"
```

This command must show `cargo 1.101.0` or a larger number:

```bash
cargo --version
```

Our boot ROM needs the [PSP compiler of pspdev](https://pspdev.github.io/installation/debian.html). These two commands put it into the folder `pspdev` of your home folder:

```bash
curl -L -o /tmp/pspdev.tar.gz https://github.com/pspdev/pspdev/releases/latest/download/pspdev-debian-latest.tar.gz
```

```bash
tar -xzf /tmp/pspdev.tar.gz -C ~
```

This command must show one line with the version of `psp-gcc`:

```bash
~/pspdev/bin/psp-gcc --version | head -1
```

### 2. Get the source

```bash
git clone https://github.com/JustAWhiteBloodCell/psp-hardware-emulator.git
```

```bash
cd psp-hardware-emulator
```

Do all other steps in this folder.

### 3. Copy your updater

Make the folders:

```bash
mkdir -p firmware/updaters firmware/unpacked firmware/consoles/psp-150
```

Copy your updater. Replace the path in the first line with the path of your file:

```bash
UPDATER=/path/to/EBOOT.PBP
cp "$UPDATER" firmware/updaters/150.PBP
```

Then examine it:

```bash
python3 -I tools/fw_inventory.py
```

You see `OK    updaters/150.PBP: updater for firmware '1.50'`, and the SHA-256 of the file. [Firmware targets](targets.md) has the SHA-256 of our file. The two lines with `SKIP` are correct at this time.

### 4. Make the key file

One of our tools makes your key file from the source of [PPSSPP](https://github.com/hrydgard/ppsspp). These three commands get only the necessary part of it, which is less than 1 MB:

```bash
git init -q ~/ppsspp-keys
```

```bash
git -C ~/ppsspp-keys fetch --depth 1 --filter=blob:none https://github.com/hrydgard/ppsspp 96a3b9134c58dc2760afe3b9f7fe12bd8efe0580
```

```bash
git -C ~/ppsspp-keys checkout FETCH_HEAD -- ext/libkirk Core/ELF
```

Then make the key file:

```bash
python3 -I tools/ppsspp_keys.py ~/ppsspp-keys
```

You see `wrote 151 keys to` and the name of the file. Then examine the file. This command shows names, but no key:

```bash
python3 -I tools/check_keys.py
```

The lines `complete      firmware 1.50 to 1.52` and `complete      firmware 2.00 to 2.50` must be there. 5.50 and 6.61 are not complete, because one key of each version is in its own updater. [Keys](../firmware/README.md#keys) has the command for it.

If you have a key file with 148 or 150 keys from an older version of the command, move it to a different place first. The command does not write over a file.

### 5. Build the boot ROM and the emulator

The boot ROM is the first program of a console, and an updater does not contain it. This command builds [our own one](hardware/boot-rom.md):

```bash
make -C bootrom build/bootrom.bin
```

You can use a [dump of a real one](playing.md#use-your-own-boot-rom-dump) in its place.

This command builds the emulator:

```bash
cargo build --profile fast --locked -p psp
```

The last line tells ``Finished `fast` profile``.

### 6. Get the files from the updater

Divide the package into its parts:

```bash
python3 -I tools/pbp.py extract firmware/updaters/150.PBP firmware/unpacked/my-updater
```

Get the files of the flash memory. You see `wrote 211 files`:

```bash
python3 -I tools/psar.py extract firmware/unpacked/my-updater/DATA.PSAR firmware/unpacked/my-firmware
```

Get the IPL, which is the program that starts the kernel. You see `wrote 55 blocks`:

```bash
python3 -I tools/updater_ipl.py firmware/updaters/150.PBP firmware/unpacked/my-ipl.bin
```

### 7. Make the NAND image

The image is the flash memory of your emulated console. It goes into the folder of this console. You see `compared 211 files`:

```bash
python3 -I tools/nand_image.py firmware/unpacked/my-ipl.bin firmware/unpacked/my-firmware/flash0 firmware/consoles/psp-150/nand.bin --invented-regions
```

The last option gives the console invented region codes. Without them, the console never reads a disc, and you must make a new image. [NAND image](formats/nand-image.md) tells the other options.

### 8. Start the firmware

```bash
target/fast/psp --console firmware/consoles/psp-150
```

Use the same command for each later start.

The window is black at first. Without a GPU, this can take [approximately 8 seconds more](playing.md#a-black-window-at-the-first-start) at the first start. Then the logo comes, and after it a blue page. It tells in nine languages that the setting information is corrupted. This is correct, because a new image has no settings.

![A blue page with the text "Setting information is corrupted" in nine languages](pictures/150-settings-corrupted.png)

*Firmware 1.50. The graphics belong to Sony. [This command](#how-we-made-the-pictures) made the picture.*

### 9. Answer the questions

1. Press the key C, which is circle. The firmware repairs the settings, and starts again.
2. Select your language, and press the right arrow key to continue. The picture shows this page.
3. Continue with the right arrow key until the page "Setting List".
4. Press the key X, which is cross.

![The page "Select a language" of the initial setup](pictures/150-setup-language.png)

*Firmware 1.50. The graphics belong to Sony. [This command](#how-we-made-the-pictures) made the picture.*

Now you see the menu, as in the first picture of this page. Click `End` on the menu bar to stop. The program keeps your settings in the [folder of the console](playing.md#files-of-a-console) for the next start.

The [README](../README.md#start-a-firmware) has all options and all keys. To start the same firmware with an IPL that we wrote ourselves, follow [Build our own IPL](build-ipl.md).

## Start 6.61 with ARK-4

The official start of 6.61 needs data of a real [boot ROM](hardware/cfw-start.md#hash-of-the-boot-rom). If you have a dump, you can also [start it without ARK-4](#start-the-official-661). The custom firmware ARK-4 has a start program that does not need this data. Thus you need two things:

- The updater of 6.61, with the name `EBOOT.PBP`.
- The folder of an ARK-4 release, after you extracted it. The setup uses only files of its inner folder `PC/MagicMemoryCreator/TM/DCARK`. This repo has no file of ARK-4, and this page does not tell where to get one.

First do [step 2](#2-get-the-source). Then use one command. Replace the two paths:

```bash
python3 -I tools/start.py /path/to/EBOOT.PBP --ark /path/to/ARK4
```

The command examines the names of the files before the long work. Then it does the same as the quickstart. It also reads one key from your updater, puts seven files of ARK-4 into the console, and puts the folder `ARK_01234` onto the Memory Stick. It does not change these files. Your console is then in `firmware/consoles/psp-661`.

At the first start, answer the questions of the firmware:

1. Select your language, and press the right arrow key. Do the same for the time zone, the date and the nickname.
2. On the page "Setting List", press the key X.
3. When you see the menu, the console is ready.

A new console with 6.61 shows no blue page. If one tells that the settings are corrupted, **do not press the key C**. See [the message in "How to play"](playing.md#errors).

Use the same command for each later start. It keeps your settings and your saved games. When the console is complete, the command also operates without `--ark`.

**To start a game,** add its ISO file after the updater:

```bash
python3 -I tools/start.py /path/to/EBOOT.PBP "/path/to/game.iso" --ark /path/to/ARK4
```

- **A different release of ARK-4.** The command does not change a complete console. Make a new one with `--console firmware/consoles/NAME`. We tried only the version `ARK 4.20.69 r206`. The command refuses the folder of [FasterARK](fasterark.md), which has different files.
- **What operates.** See [Firmware 6.61 with ARK-4](targets.md#firmware-661-with-ark-4).

## Start the official 6.61

With the boot ROM of your own console, 6.61 starts with no changes and with no files of ARK-4. You need two things:

- The updater of 6.61, with the name `EBOOT.PBP`.
- A dump of your boot ROM. [Dump your boot ROM](dump-your-boot-rom.md) has all steps, and a list of the parts that you need. Do not give the dump to other people.

First do [step 2](#2-get-the-source). Then use one command. Replace the two paths:

```bash
python3 -I tools/start.py /path/to/EBOOT.PBP --boot-rom /path/to/dump.bin
```

Answer the questions of the firmware as in [Start 6.61 with ARK-4](#start-661-with-ark-4). Your console is then in `firmware/consoles/psp-661-official`.

- **Use the same command for each later start.** Without the dump, the window of this console stays black. If you forget `--boot-rom`, the command tells this and does not start the emulator.
- **The two types of 6.61 are different consoles.** The one with ARK-4 is in `firmware/consoles/psp-661`. The command never starts one with the options of the other one. If you have the two and give no option, it starts the one with ARK-4.
- **Install ARK yourself.** [FasterARK](fasterark.md) installs it on the official 6.61, as on a real PSP. After that, the console does not need the dump.
- **ARK-4 with your dump.** Give the two options `--ark` and `--boot-rom`. The console with ARK-4 then starts with your dump.
- **Do not use the [desktop app](launcher.md#consoles) for this console now.** The app shows it, but it cannot give the dump to the emulator.

## Start the official 2.71

2.71 also starts with the boot ROM of your own console. ARK-4 is not for this version. You need three things:

- The updater of 2.71, with the name `EBOOT.PBP`.
- A [dump of your boot ROM](dump-your-boot-rom.md).
- The key `module-16d59e03-62` in `firmware/keys.txt`. **Our commands do not give this key,** and this page does not tell where to get it. Without it, the setup tells its name and stops before the build. See [Keys](../firmware/README.md#names-for-each-version).

Use this command for the setup and for each later start:

```bash
python3 -I tools/start.py /path/to/EBOOT.PBP --boot-rom /path/to/dump.bin
```

Answer the questions of the firmware. Your console is then in `firmware/consoles/psp-271`.

## Start the official 3.52

3.52 also starts with the boot ROM of your own console. ARK-4 is not for this version. You need two things:

- The updater of 3.52, with the name `EBOOT.PBP`.
- A [dump of your boot ROM](dump-your-boot-rom.md).

The setup makes the keys. Use this command for the setup and for each later start:

```bash
python3 -I tools/start.py /path/to/EBOOT.PBP --boot-rom /path/to/dump.bin
```

Answer the questions of the firmware. Your console is then in `firmware/consoles/psp-352`.

## Start the official 5.50

5.50 also starts with the boot ROM of your own console. ARK-4 is not for this version. You need two things:

- The updater of 5.50, with the name `EBOOT.PBP`.
- A [dump of your boot ROM](dump-your-boot-rom.md).

The setup makes the keys. It reads one of them, `psar-names-550`, from your updater. Use this command for the setup and for each later start:

```bash
python3 -I tools/start.py /path/to/EBOOT.PBP --boot-rom /path/to/dump.bin
```

Answer the questions of the firmware. Your console is then in `firmware/consoles/psp-550`.

## Insert a disc or a Memory Stick

The two are options of the start. **If you want a different disc or a different stick, click `End` and start the program again.** While the program runs, the menu bar can only remove the present one and insert it again:

| Item on the menu bar | What it does |
|---|---|
| `Remove disc`, `Insert disc` | Opens the drive and removes the disc, or inserts the same disc again |
| `Remove stick`, `Insert stick` | Removes the stick, or inserts the same stick again, with its new data |

### Insert a disc

Put your ISO file into a folder that Git ignores, and give it with `--disc`:

```bash
mkdir -p firmware/games
```

```bash
target/fast/psp --console firmware/consoles/psp-150 --disc firmware/games/my-game.iso
```

You see the title of the disc in the column "Game". Without `--disc`, the drive is empty, and the items for the disc are gray.

**The firmware must be as new as the game needs.** 1.50 also shows the title of a newer game, but it does not start the game and asks for an update. If this occurs, make a console with 2.50. [How to play](playing.md) has the steps.

### Insert a Memory Stick

The stick is the file `stick.img` in the folder of the console. The next start then finds it without an option.

1. Make a folder with the contents of the stick. A program goes into `PSP/GAME/NAME/EBOOT.PBP`, and you select `NAME`:

   ```bash
   mkdir -p firmware/sticks/my-stick/PSP/GAME
   ```

2. Click `End`, if the program runs. Then make the image of the stick:

   ```bash
   python3 -I tools/stick_image.py firmware/sticks/my-stick firmware/consoles/psp-150/stick.img --megabytes 1024
   ```

3. Start the console again. You find your program in the column "Game", in the item "Memory Stick".

Official firmware starts only programs that Sony signed. 1.50 has [one exception](guest-programs.md#form-for-150), which needs two folders for each program.

**A different stick.** The console never writes to `stick.img`. It writes its new data to `stick.changes`, and this file agrees only with its own `stick.img`. Thus, for new contents, move the two files to a different folder, and then do the steps again.

> **Warning:** `stick.changes` has your saved games. If you delete it, you lose them. If you only move the two files, you can put them back later.

## If it fails

| Text | Cause and correction |
|---|---|
| `BAD   updaters/150.PBP: ...`, or `pbp: this is not a PBP package` | The file is not an updater. Copy the `EBOOT.PBP` of the updater again |
| `the source has no array ...` | A different PPSSPP version can have other names in its source. Do step 4 with its commands |
| `File exists` | You already have this file or folder. Continue with the next step, or use a new name in all steps |
| `keys.txt does not contain ...`, or `keys.txt has no table for tag ...` | The key file is not sufficient for this updater. `tools/check_keys.py` shows the absent names |
| `make: .../psp-gcc: No such file or directory` | The PSP compiler is in a different folder. Add the start of its names, for example `make -C bootrom build/bootrom.bin PSP_PREFIX=/opt/pspdev/bin/psp-` |
| `... does not exist. See docs/playing.md` | The message starts with the absent file. `nand.bin` comes from step 7, `bootrom.bin` from step 5, and `keys.txt` from step 4 |
| "The disc could not be read." in the menu | The usual cause is an image without region codes, made without `--invented-regions` (`inferred` from [two runs](#a-disc-without-region-codes)). Make a new image with this option in a new folder of a console, and do the first setup again. Other causes: the [type of the disc](hardware/umd.md#region-codes) does not agree with its region codes, or the ISO file has no [CD-XA data](hardware/umd.md#disc-image) |
| `start: ... cannot read a disc, because its image has no region codes` | You made this console with an older command. Give its folder a different name, and use the same command again |
| `start: firmware 2.71 needs a dump of the boot ROM of your own console` | Add `--boot-rom` with your dump. See [Start the official 2.71](#start-the-official-271) |
| `start: firmware 3.52 needs a dump of the boot ROM of your own console` | Add `--boot-rom` with your dump. See [Start the official 3.52](#start-the-official-352) |
| `start: firmware 5.50 needs a dump of the boot ROM of your own console` | Add `--boot-rom` with your dump. See [Start the official 5.50](#start-the-official-550) |
| `start: no command gives these keys` | Add the keys with these names to `firmware/keys.txt`. See [Keys](../firmware/README.md#keys) |
| `start: firmware 6.61 needs one of these` | Use one of the two commands that the message shows. See [Start 6.61 with ARK-4](#start-661-with-ark-4) and [Start the official 6.61](#start-the-official-661) |
| `start: ... has the official firmware 6.61, which needs your dump of the boot ROM at each start` | Add `--boot-rom` with your dump |
| `start: ... and your options are for ...` | The folder after `--console` has the other type of 6.61. Use the options of this console, or a new folder |
| `start: ... is not the folder of a complete ARK-4 release` | The message has the names of the absent files. Extract the full release again, and give its top folder |
| "To start, you must update the system software." in the menu | The game needs a newer firmware. Make a console with 2.50. See [How to play](playing.md) |
| `these changes are for a different Memory Stick image` | You made a new `stick.img`. See [A Memory Stick](#insert-a-memory-stick) |
| `this tool needs libcrypto from OpenSSL` | Install the package `libssl3t64` |

[How to play](playing.md#errors) has the errors of the window and of the firmware.

## What we tried

On 2026-12-26 we followed the steps on Debian 13 with firmware 1.50, in an empty clone with the source of the emulator from `3593e42`.

| Steps | Result |
|---|---|
| 1 and 2, the installation and the download of the source | **Not tried.** The programs were on the computer before, and the clone came from a local folder |
| 3 to 7 | Correct. The NAND image was then in a different folder. We made it again with the names of this page, and all bytes were the same |
| Quickstart with 2.50 and a disc | Correct, with the source from `9fbaf9e`. See [the run](#quickstart-with-250) |
| Quickstart with 1.50 and a disc | Correct on 2026-12-28, with the source from `568321e` and an [invented disc](formats/invented-disc.md). There was no display. The first start did not find the keys, because we blocked the network. We then copied our key file and used the last command again |
| Installation by the quickstart | **Not tried.** The programs were on the computer before |
| Images with region codes, a disc and a stick for 1.50 | We made the images with the commands of this page. On 2026-12-28 we started them for 15 seconds or more with no display, and did not look at the menu |
| 8 and 9 | Correct with the command of the [pictures](#how-we-made-the-pictures), which has the same presses, but no window. The menu came at frame 1740. We did not try the start with `--console` in a window on a new computer |

### Quickstart with 2.50

We started `tools/start.py` in an empty clone, with the updater of 2.50 and an [invented disc](formats/invented-disc.md). The emulator had no display, and a script pressed the buttons.

1. The command made the keys, the emulator, the image with 257 files and the stick.
2. The first start showed the blue page and the questions. The menu came before frame 1890. A new console with 2.50 does not show this page now. See [the next section](#folders-of-flash1).
3. The command then started the console again with the disc. The settings were there, and the firmware started the disc without a button.
4. The console showed "The game could not be started. (80020148)". This is correct, because the invented disc has no program. The firmware did read the disc.

We did not try a real game in this run.

These are the times on our computer, without the installation of the programs. A different computer or network can need more time:

| Part | Time |
|---|---|
| Keys, with the download | Approx. 10 seconds |
| Boot ROM | Less than 1 second |
| Build of the emulator | 28 seconds |
| Image and stick | Approx. 1 second |

### Folders of flash1

The updaters of 2.00, 2.01, 2.50, 5.50 and 6.61 have empty folders for `flash1`. Those of 1.50 to 1.52 do not have them. `tools/start.py` puts these folders into the image of a new console. It does not change a console that you have.

On 2026-12-26 we compared images of 2.00, 2.01 and 2.50 with the emulator from `7c168c7`. We made the images with `tools/nand_image.py`. For each version, there was one run with the folders and one without. The emulator had no display and used the software driver.

| Image | Result, the same for the three versions |
|---|---|
| Without the folders | The blue page |
| With the folders | No blue page. The question for the language was there at frame 600. After the questions, the menu was there at frame 1440, and it obeyed a button |

There are two updaters of 2.00, and they [give the same image](targets.md#tests-with-151-152-200-and-201). We did not press a button on the blue page in these runs.

Then `tools/start.py` from `859c61a` made a new console with 2.50. Its image was equal to the image from the commands in [How to play](playing.md#4-make-the-image-of-the-firmware). The menu came with no press of the key C, and the next start read an [invented disc](formats/invented-disc.md). A script pressed the buttons, and there was no window.

### 6.61 with ARK-4

On 2026-12-26 we used the command in an empty clone, with the source from `7382fa4`. The emulator had no display and used the software driver, and a script pressed the buttons.

1. Without `--ark`, and with a wrong folder, the command stopped before all work. It showed the reason.
2. The setup needed 47 seconds, and 30 of them were for the build. The programs and the Rust packages were on the computer before.
3. The question for the language was there at frame 870. With the software driver and with pictures, frame 960 came after 45 seconds. A console needs 16 seconds for it. We did not measure a real GPU.
4. After four presses of the right button and one of the cross button, the menu was there at frame 1500.
5. Three more starts with the command, one of them without `--ark`, did not change the image and the stick. The firmware wrote to `nand.changes` in the first of them only. A start without a press then went to the menu, with no question.
6. A key file with the 150 names of an older command got only the two absent names. All old lines were the same.

Then we gave the command a real game, with the source from `7c168c7` and the same console. The emulator started with the disc. For the pictures, we started the emulator again with the same console and disc. The game showed its title while it loaded, and its first message was there at frame 1200. After a press of "OK", it told that the stick has no data of the game. We continued from a saved state and selected "NO", and the title menu was there at frame 2880. We stopped there.

In this console, SELECT opened the menu of ARK-4, which showed the version `ARK 4.20.69 r206`. SELECT closed it again, and the menu of the firmware then obeyed a button. The [results for 6.61](targets.md#firmware-661-with-ark-4) come from a console that we made with separate steps.

### The official 6.61

On 2026-12-29 we made this console with `tools/start.py`, `--boot-rom` and `--setup-only`. We used the dump from the PSP-1001 of the owner. The keys, the programs and the Rust packages were on the computer before.

1. The IPL came from the updater with its own name. The image was equal to the one of the [first trial](targets.md#firmware-661-without-a-custom-firmware), which we made with separate steps.
2. A second command without `--boot-rom` did not start the emulator. It told that this console needs the dump.
3. A command for a new console, without `--ark` and without `--boot-rom`, showed the two ways and stopped.
4. We started the emulator directly with this image and the dump, with no display and with the software driver. After the questions of the firmware, the menu was there at frame 1500. The next start went to the menu with no question.

We did not try the window that the command opens, a disc or a real GPU with this console.

### The official 2.71

On 2026-12-29 we made this console with `tools/start.py`, `--boot-rom` and `--setup-only`. We used the dump from the PSP-1001 of the owner. The keys, the programs and the Rust packages were on the computer before.

1. The image was equal to the one of the [first trial](targets.md#firmware-271), which we made with separate steps.
2. A second command without `--boot-rom` did not start the emulator. It told that this console needs the dump.
3. A command for a new console without `--boot-rom` told that 2.71 needs the dump, and stopped.
4. We started the emulator directly with this image and the dump, with no display and with the software driver. After the questions of the firmware, the menu was there at frame 1140. The next start went to the menu with no question.

We did not try the window that the command opens, a disc or a real GPU with this console. Only a test examines the stop for an absent key.

### The official 3.52

On 2026-12-29 we made this console with `tools/start.py`, `--boot-rom` and `--setup-only`. We used the dump from the PSP-1001 of the owner. The keys, the programs and the Rust packages were on the computer before.

1. A second command without `--boot-rom` did not start the emulator. It told that this console needs the dump.
2. A command for a new console without `--boot-rom` told that 3.52 needs the dump, and stopped.
3. We started the emulator directly with this image and the dump, with no display and with the software driver. After the questions of the firmware, the menu was there at frame 1140. The next start went to the menu with no question.
4. The two starts used a key file with only the [names for 3.52](../firmware/README.md#names-for-each-version). Thus these names are sufficient for the menu.

We did not try the window that the command opens, a disc or a real GPU with this console.

### The official 5.50

On 2026-12-30 we made this console with `tools/start.py`, `--boot-rom` and `--setup-only`. We used the dump from the PSP-1001 of the owner. The keys, the programs and the Rust packages were on the computer before. The key `psar-names-550` was also there, from an earlier run of `tools/name_list_key.py`.

1. A command for a new console without `--boot-rom` told that 5.50 needs the dump, and stopped.
2. A second command without `--boot-rom` did not start the emulator. It told that this console needs the dump.
3. We started the emulator directly with this image and the dump, with no display and with the software driver. After the questions of the firmware, the menu was there at frame 1140. The next start went to the menu with no question.
4. The two starts used a key file with only the [names for 5.50](../firmware/README.md#names-for-each-version), but without `psar-names-550`. Thus the emulator needs no other name for the menu.

We did not try the window that the command opens, a disc or a real GPU with this console.

### A disc without region codes

We compared two runs with 1.50, each with a first setup and an [invented disc](formats/invented-disc.md):

| Image | Result |
|---|---|
| Without `--invented-regions` | The menu shows "The disc could not be read." by itself, before a press of a button. It was there at frame 1740 and at the end, at frame 1980 |
| With the [invented region codes](hardware/umd.md#region-codes) | After a press of the cross button on the title, the animation of a start plays. See the [trials](feature-suite.md#trials) |

The two runs did not use the same disc file and the same version of the emulator. The [case `disc`](testing.md) of the firmware suite also has region codes, and the menu shows the title of the disc.

## How we made the pictures

This command makes a picture for each 60 frames, with the same presses each time:

```bash
target/fast/psp --boot bootrom/build/bootrom.bin firmware/consoles/psp-150/nand.bin firmware/keys.txt 6444438000 --pictures firmware/pictures-150 60 --press circle 440 449 --press right 1100 1109 --press right 1160 1169 --press right 1220 1229 --press right 1280 1289 --press cross 1340 1349
```

The frame 420 is the blue page, 1080 is the question for the language, and 1740 is the menu. The functions of `tools/ppm_png.py` changed the PPM files to PNG files.
