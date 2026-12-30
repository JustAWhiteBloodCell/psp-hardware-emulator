# Dump your boot ROM to start official firmware

This guide copies the boot ROM of your own PSP to a file. With this file, the emulator starts the official firmware 6.61 with no changes and with no custom firmware.

The boot ROM is the first program in the console. It has 4,096 bytes, and Sony made it. This repo does not have it, so each person makes their own copy.

> **Do not share your dump, and do not download one from other people.** It is Sony code. Also, you cannot know if a file from the internet is correct.

## Do you need this?

| You want to start | Do you need a dump? |
|---|---|
| 1.50 to 2.50 | No. Use the [quickstart](setup.md#quickstart) |
| 6.61, and custom firmware is satisfactory | No. This is the easy way: [6.61 with ARK-4](setup.md#start-661-with-ark-4) |
| The official 6.61 | **Yes** |
| The official 2.71 | **Yes**. You also need [one more key](setup.md#start-the-official-271) |
| The official 3.52 | **Yes**. See [Start the official 3.52](setup.md#start-the-official-352) |
| The official 5.50 | **Yes**. See [Start the official 5.50](setup.md#start-the-official-550) |

A game does not need the official 6.61. If you only want to play, use the easy way.

## The full procedure

```mermaid
flowchart TD
    A[Examine your parts] --> B[Add our program to the stick]
    B --> C[Start the console with R and the service battery]
    C --> D[Wait 30 seconds and remove the battery]
    D --> E[Read the dump on the computer]
    E --> F{Does the tool tell that the copies are equal?}
    F -- No --> H[Use the table of errors]
    H --> C
    F -- Yes --> G{Do you have two equal dumps?}
    G -- Not yet --> C
    G -- Yes --> I[Start the official 6.61]
```

**Our program changes only its own file on the stick.** It has no code that writes to the flash memory of the console or to the battery. The risk is in the other programs on such a stick. The [warning](#3-start-the-program-on-the-console) tells what not to press.

## Before you start

Do not start before you have all six parts.

### Part 1: a PSP-1001

- **What it is.** The first PSP model, in the version for North America. Its firmware is not important for the dump.
- **How to see it.** Remove the battery cover on the rear, and then the battery. The model number is below the battery. [1]
- **If you have a different model,** read [Other models](#other-models) first.

### Part 2: the usual battery or a charger

- **What it is.** The parts that you always use to start the console.
- **How to see it.** The console starts to its usual menu.
- **If you do not have it,** you can make the dump, but you cannot use the console after it. A service battery does not start the usual menu. [2]

### Part 3: a service battery

You need a service battery, which is also known as Pandora's battery. The console then starts a program from the stick and not its own firmware. This page does not tell how to get one.

Do not use a battery that is swollen, hot or damaged.

### Part 4: a Memory Stick with a loader

- **What it is.** The console cannot start our program directly. A small program in the first sectors of the stick, the loader, does this. We use the loader Time Machine. People call a stick with a loader a magic Memory Stick.
- **How to see it.** Connect the stick to the computer. It must have the file `TM/config.txt`. The file system must be FAT32, which step 1 shows as `vfat`.
- **Size.** Our program needs less than 100 KB. We did not try different sizes. An old public guide tells you to use a stick below 4 GB, and it tells that sticks without the word "PRO", for example with 32 MB, do not operate. [2]
- **If you do not have it,** read [Get a loader](#get-a-loader).

### Part 5: a connection from the stick to the computer

Use a card reader for the Memory Stick PRO Duo. You can also connect the console with a USB cable, start it with the usual battery, and select "USB Connection" in the settings.

### Part 6: a computer with Linux

- You need Git and Python 3. We used Debian 13.
- For step 6, you also need the updater of 6.61. It is a file with the name `EBOOT.PBP`. This page does not tell where to get it.
- **Windows and macOS.** We tried no step there. The commands are for Linux, and we never built the emulator on a different system.

If you do not have this repo yet, open a terminal and get it:

```bash
git clone https://github.com/JustAWhiteBloodCell/psp-hardware-emulator.git && cd psp-hardware-emulator
```

Keep this terminal open. **Type all commands of this page in it.**

## The steps

### 1. Find the stick and save its files

1. Connect the stick to the computer. Open it in the file manager, so that the computer mounts it.

2. Show the disks:

   ```bash
   lsblk -o NAME,SIZE,FSTYPE,LABEL,MOUNTPOINTS
   ```

   Find the line with the size of your stick. Its last column has the folder of the stick. In this example, the folder is `/media/ana/PSP`:

   ```text
   NAME   SIZE FSTYPE LABEL MOUNTPOINTS
   sda    1.9G
   └─sda1 1.9G vfat   PSP   /media/ana/PSP
   ```

3. Give this folder a short name. Replace the path with your own one:

   ```bash
   STICK="/media/ana/PSP"
   ```

   You see no text. If you close the terminal, do this step again.

4. Make sure that the loader is there:

   ```bash
   cat "$STICK/TM/config.txt"
   ```

   You must see one or more lines such as `L = "/TM/DC8/ipl.bin";`. If you see `No such file or directory`, the folder is incorrect or the stick has [no loader](#get-a-loader).

5. Copy all files of the stick to the computer:

   ```bash
   mkdir -p firmware/console/stick && cp -r "$STICK/." firmware/console/stick/
   ```

   You see no text if it was correct. Git ignores this folder.

### 2. Add our program to the stick

1. Start the tool:

   ```bash
   python3 -I tools/rom_dump_stick.py add "$STICK"
   ```

   It changes nothing yet. It shows the new files, and the list of the loader before and after the change. Your list can have other lines:

   ```text
   The stick: /media/ana/PSP
   New files:
     TM/ROMDUMP/ipl.bin, 12296 bytes
     TM/ROMDUMP/dump.bin, 16896 bytes
     TM/ROMDUMP/config.old, 24 bytes
   TM/config.txt now:
   L = "/TM/DC8/ipl.bin";

   TM/config.txt after the change:
   L = "/TM/DC8/ipl.bin";
   R = "/TM/ROMDUMP/ipl.bin";

   All other files stay. To continue, write ADD:
   ```

2. Make sure that the last line has `R = "/TM/ROMDUMP/ipl.bin";`. Then type `ADD` and press Enter. You must see:

   ```text
   the stick is ready. Unmount it before you remove it
   ```

3. Unmount the stick, and then remove it from the computer:

   ```bash
   sync && umount "$STICK"
   ```

   You see no text. If the console was the reader, also stop the USB mode and switch the console off.

### 3. Start the program on the console

This picture shows the two buttons that are important.

![The front of the console: L with the text "Do not press L", and R with the text "Hold R"](pictures/rom-dump-buttons.svg)

**The console gives no sign.** Our program shows no picture, and the LEDs possibly do nothing. This is normal. The LEDs also did not operate when we made our two correct dumps. Only the tool on the computer tells if the dump is correct.

1. Switch the console off fully. Hold the power switch up until the power LED is off.
2. Disconnect the charger and the USB cable.
3. Remove the usual battery.
4. Put the stick into the console.

> **WARNING: do not press L, and do not select an item in a menu.**
> L usually starts a repair program, for example Despertar del Cementerio. Some items of its menu erase the flash memory, and then the console does not start again. [3]
> **If you see a menu, do not press a button. Remove the battery immediately.**

5. Hold R. Do not press a different button.
6. Continue to hold R, and put the service battery into the console. The console starts by itself. Do not use the power switch.
7. Hold R and wait 30 seconds. **Do not stop earlier because you see nothing.**
8. Remove the service battery, and then release R. There is no other way to stop the program.

### 4. Read the dump on the computer

1. Connect the stick to the computer again, and open it in the file manager. The folder is usually the same as before. If it is not, do [step 1](#1-find-the-stick-and-save-its-files), items 2 and 3 again.

2. Read the dump:

   ```bash
   python3 -I tools/rom_dump_stick.py read "$STICK" firmware/console/bootrom-1.bin
   ```

   You must see:

   ```text
   wrote firmware/console/bootrom-1.bin from run 1. The two copies are equal
   ```

   **This text shows that the program operated correctly.** If you see a different text, use this table. After each correction, do step 3 again.

   | Text of the tool | What to do |
   |---|---|
   | `the program did not write to this file yet` | The program did not start, or it did not find the stick or its file. See [The program did not write](#the-program-did-not-write) |
   | `Error 1: the two reads of the boot ROM are different` | Do step 3 again |
   | `Error 4: the stick refused a sector` | Look at the write protection of the stick, if it has one. Then try a different stick |
   | `Error 5: the stick gave different data after a write` | Use a different stick |
   | `Error 6: the boot ROM is not visible after this loader` | The loader hid the boot ROM before our program started. Use a [different loader](#get-a-loader) |
   | `The program stopped while it wrote the copies` | You possibly removed the battery too early. Do step 3 again, and wait 30 seconds |
   | `sector N of the dump is damaged`, `the sectors are from different runs` or `the two copies are different` | Do step 3 again. If it occurs again, use a different stick |

The number of the run tells how many times the program started. It can be higher than 1 if you did step 3 more than one time.

### 5. Make a second dump and compare

One dump can have an error. Two equal dumps are much better evidence.

1. Unmount the stick:

   ```bash
   sync && umount "$STICK"
   ```

2. Do [step 3](#3-start-the-program-on-the-console) again.

3. Connect the stick, and read the dump to a new file:

   ```bash
   python3 -I tools/rom_dump_stick.py read "$STICK" firmware/console/bootrom-2.bin
   ```

   The number of the run must be higher than before. If it is the same, the program [did not write](#the-program-did-not-write) the second time.

4. Compare the two files:

   ```bash
   cmp firmware/console/bootrom-1.bin firmware/console/bootrom-2.bin && echo "The dumps are equal"
   ```

   You must see `The dumps are equal`. If you see `differ`, make a third dump and compare it with the two others.

5. Remove the stick from the console, and put the usual battery back. Make sure that the console starts as before.

### 6. Start the official 6.61

1. Replace `/path/to/EBOOT.PBP` with the path of your updater of 6.61:

   ```bash
   python3 -I tools/start.py /path/to/EBOOT.PBP --boot-rom firmware/console/bootrom-1.bin
   ```

   - The first time, the command needs the internet and some minutes. If a program is absent, it asks before it installs it.
   - Then a window opens. It can be black for some seconds.

2. Answer the questions of the firmware: the language, the time and the name. The right arrow key goes to the next page, and the key X confirms the last page. Do not press the key C.

3. You see the menu of the PSP. **This shows that your dump is correct,** because 6.61 uses [all 4,096 bytes](hardware/cfw-start.md#hash-of-the-boot-rom). With an incorrect byte, the window stays black.

**Use the same command each time.** If you forget `--boot-rom`, the command tells this and does not start the emulator. [Start the official 6.61](setup.md#start-the-official-661) has more about this console, and [How to play](playing.md) has the keys.

## Remove the program

The stick can stay as it is. If you want the old contents again, use these two commands:

```bash
cp "$STICK/TM/ROMDUMP/config.old" "$STICK/TM/config.txt"
```

```bash
rm -r "$STICK/TM/ROMDUMP"
```

You see no text. The first command must be correct before you use the second one, because the second one also removes the copy of the old list.

## Get a loader

**We did not do these steps.** The stick of our test had Time Machine and Despertar del Cementerio 8 before. All facts here come from public pages and from the source of the programs.

The loader must be of the old type, because newer ones hide the boot ROM. TimeMachine has the two types, and its page tells which one has no access to the boot ROM. [4]

There are two ways to write a loader to the stick:

- **You have a file with a loader.** [The magic Memory Stick](magic-memory-stick.md#make-a-magic-stick) tells how to write it with our script, and how to undo this. The script does not contain a loader.
- **You use the program of ARK-4.** The text below tells about it.

ARK-4 has a program for the computer, [MagicMemoryCreator](https://github.com/PSP-Archive/ARK-4/tree/7c03c3735503dc3fad999f4687b890fefef6467d/contrib/PC/MagicMemoryCreator), which writes a loader to a stick. Use the one in a complete release of ARK-4, because the folder in the source does not have all files. These options are important: [5]

- **"Legacy IPL (1000s and early 2000s ONLY!)"** selects the old type. Without it, the tool will probably tell `Error 6`.
- **"Inject IPL (ONLY!)"** writes only the loader. The stick then has no repair program that can erase the console.

> **WARNING: this program writes directly to a disk, and it needs the rights of the administrator.** If you select an incorrect disk, you lose the data of that disk. Disconnect all other USB disks first. Save the files of the stick, and compare the size and the name with `lsblk`.

The stick must have sufficient space before its first partition. If it does not, it needs a [new format](magic-memory-stick.md#make-more-space), which erases all its files. [3]

After "Inject IPL (ONLY!)", the stick has no list for the loader, and our tool needs one. Set `STICK` as in [step 1](#1-find-the-stick-and-save-its-files), and then make the list:

```bash
mkdir -p "$STICK/TM" && echo 'L = "NAND";' > "$STICK/TM/config.txt"
```

The word `NAND` starts the usual firmware. `inferred` from [4] Nobody of us tried this list on a console.

## If it fails

### The program did not write

The tool tells `the program did not write to this file yet`, or the number of the run did not change. **Do not look at the LEDs for this.** Examine these causes in this sequence, and do step 3 after each correction:

1. **R was too late.** Hold R before the battery touches the console, and do not release it.
2. **The power was not off.** Disconnect the charger, the USB cable and the usual battery before you start.
3. **The list is incorrect.** `cat "$STICK/TM/config.txt"` must show the line `R = "/TM/ROMDUMP/ipl.bin";`.
4. **The contacts are dirty.** Clean the contacts of the stick, and put it in again.
5. **The file for the dump has other data.** [Remove the program](#remove-the-program), and do step 2 again.
6. **The stick has no loader in its first sectors.** A copy of the files is not sufficient. See [Get a loader](#get-a-loader).
7. **The battery is not a service battery.** If the console shows its usual menu or does nothing without the power switch, this is probably the cause.

### Other problems

| What you see | Cause and correction |
|---|---|
| `has no TM/config.txt, so this loader is not on it` | `STICK` has an incorrect path, or the stick has [no loader](#get-a-loader) |
| `TM/ROMDUMP is already there` | The program is on the stick. Continue with step 3, or [remove it](#remove-the-program) first |
| `already uses the button R, or no button` | Look at `TM/config.txt`. If a line starts with `R` or `RTRIGGER`, add `--key TRIANGLE` to the command of step 2, and hold this button in step 3. If a line starts with `NOTHING`, it always wins. Change this word to `LTRIGGER`, and do step 2 again |
| `has an unknown form` | Do not change the stick. [Open an issue](#ask-for-help) with the text of `TM/config.txt` |
| `no confirmation. The stick did not change` | You did not type `ADD` in capital letters. Do step 2 again |
| `target is busy` after `umount` | A window or a terminal shows the stick. Close it, and try again |
| `Permission denied` or `Read-only file system` | The stick has write protection, or the computer mounted it for a different user. Remove the stick, and open it again in the file manager |
| A menu of a repair program | You pressed L. Remove the battery immediately, and start step 3 again |
| `WARNING:` after the read | The file is probably not a boot ROM. Do not use it, and do step 3 again |
| `File exists` | The tool never writes over a dump. Use a new name, for example `bootrom-3.bin` |
| `the output must be in` | The dump must go to the folder `firmware`, which Git ignores |
| `has N bytes, and a boot ROM has 4096` | You gave a different file to `--boot-rom`, for example `dump.bin` from the stick. Use the file that step 4 made |
| The window stays black for more than one minute | Compare the two dumps again. Then see the [errors of the emulator](playing.md#errors) |

### Ask for help

Open an [issue](https://github.com/JustAWhiteBloodCell/psp-hardware-emulator/issues). Write the model, the step and the text that you saw. **Never attach the dump, `dump.bin`, a picture of its bytes or its hash.**

## Other models

**Only one PSP-1001 made a dump with this program.** We tried no other model.

| Model | What we know |
|---|---|
| PSP-1000 to PSP-1010 | Models of the same generation for other regions. The steps are probably the same. This is a `guess` |
| PSP-2000 | The old type of the loader operates only with some of them. `documented` [4] The program is not tested, and the boot ROM is possibly different. This is a `guess` |
| PSP-3000, PSP Go and Street | This procedure does not operate. The old type of the loader does not support them, and the new type has no access to the boot ROM. `documented` [4] |

The emulator emulates a PSP-1001. We do not know if a dump of a different model starts in it.

## What we tried

On 2026-12-29, one PSP-1001 with a service battery, Time Machine and Despertar del Cementerio 8 made two dumps with this program. They were equal. The owner held only R, and the LEDs gave no sign. The official 6.61 and 3.52 then [started](targets.md) with the dump, and 2.71 started too.

We followed the computer steps 1 to 5 of this page on Debian 13, in a new clone. The stick was an invented one: a usual folder with `TM/config.txt`. The emulator took the place of the console, with our own boot ROM. With invented files, we also saw each text of the table in step 4, and most texts of "If it fails".

We did not try these parts for this page: `lsblk` and `umount` with a real stick, a new loader, and each error on a console.

[The technical page](rom-dump.md) tells how the program operates and which tests it has.

## Sources

We read these pages on 2026-12-29.

1. iFixit, [PSP 1000](https://www.ifixit.com/Device/PSP_1000) and [Battery Replacement](https://www.ifixit.com/Guide/PSP+1000+Battery+Replacement/1797): the place of the model number, and how to remove the battery
2. PSP_IPL_SDK, [`PANDORA/readme.txt`](https://github.com/mathieulh/PSP_IPL_SDK/blob/cf7fe15ca121d872bf99e24cbc0d17b93f384440/PANDORA/readme.txt): the types of sticks, and that a service battery does not start the usual menu
3. wololo.net, [New cIPL and Despertar del Cementerio 10](https://wololo.net/2024/04/20/release-new-cipl-and-despertar-del-cementerio-v10-for-every-psp/): what the repair program can erase, and the space before the partition
4. TimeMachine, [`README.md`](https://github.com/draanPSP/timemachine/blob/a238eb0c170c32386365f29d1e2e4851dd176e73/README.md) and [`main.cpp`](https://github.com/draanPSP/timemachine/blob/a238eb0c170c32386365f29d1e2e4851dd176e73/tm_msipl/payload/main.cpp): the two types of the loader, the models, and the words in the list
5. ARK-4, [`main.py`](https://github.com/PSP-Archive/ARK-4/blob/7c03c3735503dc3fad999f4687b890fefef6467d/contrib/PC/MagicMemoryCreator/main.py) and [`Readme.md`](https://github.com/PSP-Archive/ARK-4/blob/7c03c3735503dc3fad999f4687b890fefef6467d/contrib/PC/MagicMemoryCreator/Readme.md) of MagicMemoryCreator: the options, and what they write
