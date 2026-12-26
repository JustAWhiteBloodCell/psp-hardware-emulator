# From an empty clone to the menu

This lesson starts the menu of firmware 1.50 on a computer that has nothing yet. The picture shows the result: the menu with the column "Game".

![The menu of firmware 1.50 with the column Game](pictures/150-menu.png)

*Firmware 1.50. The graphics belong to Sony. [This command](#how-we-made-the-pictures) made the picture.*

## Before you start

- **A computer with Debian 13.** A different Linux system needs the same programs, but its packages have other names.
- **The updater of firmware 1.50 from Sony.** It is a file with the name `EBOOT.PBP`. This repo has no firmware, and this page does not tell where to get it.
- **A connection to the Internet**, for the downloads.

Git ignores all your files in the folder `firmware/`. Do not share them.

**Git does not copy the files in `firmware/`.** Thus a new clone on a different computer has no firmware, no keys and no console. Do these steps on each computer, or make a private copy of these files:

- The folder of your console, for example `firmware/consoles/psp-150`
- Your key file `firmware/keys.txt`
- The boot ROM `bootrom/build/bootrom.bin`. You can also build it again in step 5

To play a game, you need the updater of 2.50. Do the steps 1, 2, 4 and 5 here, and then continue with [How to play](playing.md). The key file of step 4 is sufficient for 2.50 too.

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

Open a new terminal. This command must show `cargo 1.101.0` or a larger number:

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

Copy your updater to `firmware/updaters/150.PBP`. Then examine it:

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

You see `wrote 150 keys to` and the name of the file. Then examine the file. This command shows names, but no key:

```bash
python3 -I tools/check_keys.py
```

The lines `complete      firmware 1.50 to 1.52` and `complete      firmware 2.00 to 2.50` must be there. 6.61 is not complete, because the first command does not write all its keys. [Keys](../firmware/README.md#keys) tells which ones are absent.

If you have a key file with 148 keys from an older version of the command, move it to a different place first. The command does not write over a file.

### 5. Build the boot ROM and the emulator

The boot ROM is the first program of a console, and an updater does not contain it. This command builds [our own one](hardware/boot-rom.md):

```bash
make -C bootrom build/bootrom.bin
```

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
python3 -I tools/nand_image.py firmware/unpacked/my-ipl.bin firmware/unpacked/my-firmware/flash0 firmware/consoles/psp-150/nand.bin
```

[NAND image](formats/nand-image.md) tells the other options, for example for a disc.

### 8. Start the firmware

```bash
target/fast/psp --console firmware/consoles/psp-150
```

Use the same command for each later start.

The logo comes first. Then you see a blue page. It tells in nine languages that the setting information is corrupted. This is correct, because a new image has no settings.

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

The [README](../README.md#start-a-firmware) has all options and all keys.

## If it fails

| Text | Cause and correction |
|---|---|
| `BAD   updaters/150.PBP: ...`, or `pbp: this is not a PBP package` | The file is not an updater. Copy the `EBOOT.PBP` of the updater again |
| `the source has no array ...` | A different PPSSPP version can have other names in its source. Do step 4 with its commands |
| `File exists` | You already have this file or folder. Continue with the next step, or use a new name in all steps |
| `keys.txt does not contain ...`, or `keys.txt has no table for tag ...` | The key file is not sufficient for this updater. `tools/check_keys.py` shows the absent names |
| `make: .../psp-gcc: No such file or directory` | The PSP compiler is in a different folder. Add the start of its names, for example `make -C bootrom build/bootrom.bin PSP_PREFIX=/opt/pspdev/bin/psp-` |
| `... does not exist. See docs/playing.md` | The message starts with the absent file. `nand.bin` comes from step 7, `bootrom.bin` from step 5, and `keys.txt` from step 4 |
| `this tool needs libcrypto from OpenSSL` | Install the package `libssl3t64` |

[How to play](playing.md#errors) has the errors of the window and of the firmware.

## What we tried

On 2026-12-26 we followed the steps on Debian 13 with firmware 1.50, in an empty clone with the source of the emulator from `3593e42`.

| Steps | Result |
|---|---|
| 1 and 2, the installation and the download of the source | **Not tried.** The programs were on the computer before, and the clone came from a local folder |
| 3 to 7 | Correct. The NAND image was then in a different folder. We made it again with the names of this page, and all bytes were the same |
| 8 and 9 | Correct with the command of the [pictures](#how-we-made-the-pictures), which has the same presses, but no window. The menu came at frame 1740. We did not try the start with `--console` in a window on a new computer |

## How we made the pictures

This command makes a picture for each 60 frames, with the same presses each time:

```bash
target/fast/psp --boot bootrom/build/bootrom.bin firmware/consoles/psp-150/nand.bin firmware/keys.txt 6444438000 --pictures firmware/pictures-150 60 --press circle 440 449 --press right 1100 1109 --press right 1160 1169 --press right 1220 1229 --press right 1280 1289 --press cross 1340 1349
```

The frame 420 is the blue page, 1080 is the question for the language, and 1740 is the menu. The functions of `tools/ppm_png.py` changed the PPM files to PNG files.
