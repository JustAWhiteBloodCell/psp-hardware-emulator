# Work with a real console

This page is the work order for an agent on a computer that has a PSP-1001, a Memory Stick and their USB connections. The first goal was a [dump of the boot ROM](hardware/boot-rom-dump.md), and it is complete. Now come the measurements that only a console can give.

**On 2026-12-29, the steps gave two equal dumps of the boot ROM.** A person who only wants a dump for the emulator reads [Dump your boot ROM](dump-your-boot-rom.md). A step that is a `guess` has this label. The owner does all work with the hands. The agent gives one instruction at a time and waits for the answer.

## Rules for the agent

Read [AGENTS.md](../AGENTS.md) first. All its rules apply, and Simplified Technical English is also for the chat. These rules come in addition:

1. **Never write the NAND, the IDStorage or the settings of the console.** Do not start a repair program, an updater or an installer for a custom firmware.
2. **Ask before each write to a Memory Stick, and never write to a battery.** Name the device, its size and what the write removes. Compare the device with `lsblk` immediately before the write. Never write to a disk of the computer.
3. **One change at a time.** The owner starts each program on the console.
4. **Nothing of the console goes into git, a message or a web request.** This includes the dump, the NAND image, the battery data, the MAC address, the fuse ID and all keys. Do not show their values or their hashes. Keep them in `firmware/console/`, which Git ignores.
5. **No file of Sony from the internet.** This includes a boot ROM, an IPL and keys. Build public tools from their source, and tell the owner their name and license before you install them.
6. **An agent that reads the dump does not write code** in `bootrom/`, `guest/ipl/` or for the start of the emulator. It writes only a page about the behavior, in its own words. A different session writes the code from this page.
7. If a step fails two times, stop. Tell the owner what you saw, and do not try a more dangerous method.

## The parts

| Part | Function |
|---|---|
| PSP-1001 with custom firmware and PSPLINK | The console that we examine |
| Charger | The console must not lose its power during a write |
| Usual battery | For the usual start |
| Service battery | The owner has it. People also call it Pandora battery or JigKick battery |
| Memory Stick with Time Machine | The magic Memory Stick. The owner has it |
| Reader for the Memory Stick, or the USB mode of the console | To write the stick |

**The magic Memory Stick operates only with a service battery** or with a PC that acts as one. The battery puts the console into service mode, and then the boot ROM starts the program on the stick. Ask the owner which of these parts they have. Do not use a swollen battery.

## The steps

### 1. Examine the computer

- Do the steps of the [build](../README.md#build), and run `tools/check.sh`.
- Ask the owner to connect the console and then the stick. Use `lsusb` and `lsblk` before and after each connection, to know which device is which. A virtual machine sees a USB device only after the host gives it.
- Do step 2 of [the evening of the measurement](measurement-evening.md#2-connect-the-console) to examine PSPLINK.

### 2. Save the data first

- Copy all files from the Memory Stick to `firmware/console/stick/`.
- Ask the owner if they have a NAND image of this console. If not, make one with a public program that only reads, for example Universal-Flash-Dumper. Make it two times, and compare the files with `cmp`.

Do not continue without the NAND image.

### 3. Use the service battery of the owner

The owner has a service battery. **Do not write to a battery**, and do not start a program that changes one. Ask only these two questions:

- Is there a usual battery or a charger for the usual start?
- Does the stick already have files for the service mode? Do not change them.

### 4. Prepare the program on the stick

Do the steps 1 and 2 of [Dump your boot ROM](dump-your-boot-rom.md#the-steps). They save the files of the stick, and add our own program to the loader that is already there.

- **Loader.** The stick of the owner has Time Machine, and it starts our program. A different stick possibly [has no loader](rom-dump.md#a-stick-with-no-loader). That selection needs a yes of the owner.
- **Program.** It is in `guest/rom-dump/`. It writes only to [its own file](rom-dump.md#form-of-the-dump), and not to the NAND or the battery.

### 5. Make the dump

1. Switch the console off. Remove the charger and the usual battery.
2. Put the prepared stick into the console.
3. Hold only R for the full time, and put the service battery into the console. The console starts without the power switch. **Do not hold L, and do not select an item of a menu.** L starts Despertar del Cementerio, and some of its items erase the flash memory.
4. Wait 30 seconds, and then remove the battery. The [LEDs](rom-dump.md#leds) give no sign.
5. Put the usual battery back, and make sure that the console starts as before.

[Read the dump](dump-your-boot-rom.md#4-read-the-dump-on-the-computer) to `firmware/console/bootrom-1.bin`. Do the steps again for `bootrom-2.bin`, and compare them with `cmp`. Then make a second NAND image. Compare it with the first one. Its firmware writes to `flash1` at a usual start, so explain each difference.

### 6. Examine the dump

[How to examine a dump](hardware/boot-rom-dump.md#how-to-examine-a-dump) has the list. The strongest test is an official firmware in the emulator:

1. Start 1.50 with the dump in place of `bootrom/build/bootrom.bin`.
2. Start 2.71 or 6.61 with its official IPL. If the IPL decrypts its second stage, the dump is correct.

If the emulator stops at a register that it does not know, this is a good result. Write down the address and the program counter.

### 7. Write the behavior page

Compare the real ROM with [our page about the boot ROM](hardware/boot-rom.md). Tell what is different: the sequence, the registers, the delays, the errors and the start from the Memory Stick. Use your own words, with no code, no bytes and no list of instructions. This page is the result that can go into git.

## More work for the console

Do these only after the dump, in this sequence:

1. [The evening of the measurement](measurement-evening.md). All its programs are ready.
2. The registers at the first moment after the power-on. The program of step 4 can also save them. See the open questions of the [system registers](hardware/sysreg.md) and the [memory protection](hardware/memory-protection.md). Leave out the fuse ID.
3. The [smallest tests for the MP3 decoder](hardware/vme.md#smallest-tests-for-the-mp3-decoder). We must write this program first, and it needs a separate yes of the owner.
4. The [cause of the LEDs that did not operate](rom-dump.md#why-did-the-leds-not-operate). The dump program must write two more things to its report: if syscon answered each command, and the values of the GPIO registers. We must change the program first. Do not ask the owner for a run only for this. Do it together with a different test that starts from the stick.

## Report

Tell the owner after each step: what operates, what failed, and what you did not test. At the end, write the results into the pages with the label `verified`, the model and the test. Then the coordinator reviews the branch.
