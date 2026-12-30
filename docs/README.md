# Index of the documents

> [!WARNING]
> **This project is for firmware development, and not for games.** It copies the hardware accurately, and this makes it slow. In a heavy scene of a game, it is approximately 8 times slower than a console.
>
> **If you want to play games, use [PPSSPP](https://www.ppsspp.org/).**

This page lists all pages of the project. They describe the hardware of the Sony PSP and an emulator that starts its firmware with no changes. Each hardware fact has a [label](documents.md#sources) that tells the evidence.

## Start here

| You want to | Read |
|---|---|
| Use a window and no terminal | [Use the app](use-the-app.md) |
| Start quickly, with one command | [Quickstart](setup.md#quickstart) |
| Start a firmware for the first time | [From an empty clone to the menu](setup.md) |
| Build the emulator | [Build](../README.md#build) |
| Play a game | [How to play](playing.md) |
| Know what operates in each firmware | [Firmware targets](targets.md) |
| Know which keys and firmware files you need | [Your firmware files](../firmware/README.md) |
| Know how a PSP starts | [Boot sequence](hardware/boot.md) |
| Examine if a firmware can run games | [Feature suite](feature-suite.md) |
| Change the emulator | [AGENTS.md](../AGENTS.md), and then [Design](design.md) |

## Credits

This project depends on the work of many people. Thank you to all of them. These projects helped us most:

| Project | What we learned from it |
|---|---|
| [PPSSPP](https://github.com/hrydgard/ppsspp), by Henrik Rydgård and contributors | How the graphics engine calculates, and the file formats |
| [uOFW](https://github.com/uofw/uofw), by the uOFW team | The registers, and what the drivers of the firmware do |
| [PSPTEK](https://uofw.github.io/upspd/docs/hardware/PSPTEK.htm), by trap15 | The memory map and the interrupts |
| [pspautotests](https://github.com/hrydgard/pspautotests) | The results that a real console gives |
| [PSPSDK](https://github.com/pspdev/pspsdk) and the other tools of pspdev | How to write programs for the PSP |
| [Jpcsp](https://github.com/jpcsp/jpcsp), by gid15, hli and contributors | The Memory Stick, the video decoder and the display |
| [iplsdk](https://github.com/DaveeFTW/iplsdk), by Davee | Syscon, the NAND and the main memory |
| [vfpu-docs](https://github.com/pspdev/vfpu-docs) | The instructions of the vector unit |
| [ARK-4](https://github.com/PSP-Archive/ARK-4) and [PRO](https://github.com/jomkingal/procfw), by their teams | How custom firmware starts |
| [The research of m-c/d (mcidclan)](https://github.com/mcidclan/psp-media-engine-cracking-the-unknown) | The Media Engine and its VME |

[Credits](credits.md) has the full list, with the licenses, the software that we use, and what we took from other projects. Our own license is [GPL 3.0 or later](../README.md#license).

## Guides

- [From an empty clone to the menu](setup.md): all steps for a new person, with the keys
- [Build and start our own IPL](build-ipl.md): build, encrypt, and start 1.50 with it
- [Use the app](use-the-app.md): consoles, Memory Sticks and discs in a window
- [How to play](playing.md): from your files to a game
- [Menu bar](menu-bar.md): the menus of the window
- [Our own programs for the PSP](guest-programs.md): how to build and start them
- [Feature suite](feature-suite.md): programs that examine each feature of a firmware
- [Tests](testing.md): test-driven development and the firmware suite
- [VFPU recorder](../tools/vfpu_record/README.md): how to record the results of a real console
- [Case recorder](../tools/case_record/README.md): the file format for short programs that a console runs
- [The evening of the measurement](measurement-evening.md): one sequence for all programs that measure a real console
- [Dump your boot ROM](dump-your-boot-rom.md): all steps from the parts to the menu of the official 6.61
- [Install ARK with FasterARK](fasterark.md): from the official 6.61 to a console that needs no dump
- [The magic Memory Stick](magic-memory-stick.md): how a PSP starts a program from a stick, and how to make such a stick
- [Dump program for the boot ROM](rom-dump.md): how our dump program operates
- [Work with a real console](console-session.md): the work order for an agent with a PSP-1001, first for a dump of the boot ROM
- [GE time recorder](../tools/ge_time_record/README.md): how to measure the time of graphics lists on a real console

## Hardware

| Part | Pages |
|---|---|
| Start | [Boot sequence](hardware/boot.md), [Boot ROM](hardware/boot-rom.md), [Boot ROM of a PSP-1001](hardware/boot-rom-psp-1001.md), [Dump of the boot ROM](hardware/boot-rom-dump.md), [Hardware that the 1.50 IPL uses](hardware/ipl-1.50.md), [What the IPL leaves for the kernel](hardware/ipl-handover.md), [Wake-up of the 1.50 kernel](hardware/wake-up-1.50.md), [Hardware that the 1.50 kernel uses at its start](hardware/kernel-start-1.50.md), [Start of custom firmware](hardware/cfw-start.md) |
| CPU | [CPU](hardware/cpu.md), [FPU](hardware/fpu.md), [VFPU](hardware/vfpu.md), [Interrupt controller](hardware/interrupts.md), [Timers](hardware/timers.md), [Clock ratio](hardware/clock-ratio.md) |
| Memory | [Memory map](hardware/memory.md), [Main memory controller](hardware/memory-controller.md), [Memory protection](hardware/memory-protection.md), [DMA copy channel](hardware/dma.md), [DMA controller for the audio and the Memory Stick](hardware/dma-controller.md) |
| Graphics | [Graphics engine](hardware/graphics-engine.md), [Graphics memory control](hardware/graphics-memory.md), [Display](hardware/display.md) |
| Sound and video | [Media Engine](hardware/media-engine.md), [VME](hardware/vme.md), [Audio](hardware/audio.md), [Video decoder](hardware/video-decoder.md) |
| Storage | [NAND](hardware/nand.md), [Measurement of the NAND time](hardware/nand-time.md), [Memory Stick](hardware/memory-stick.md), [Memory Stick media](hardware/memory-stick-media.md), [UMD drive](hardware/umd.md) |
| System | [System registers](hardware/sysreg.md), [Syscon](hardware/syscon.md), [KIRK](hardware/kirk.md), [GPIO](hardware/gpio.md), [I2C port, clock generator and audio codec](hardware/i2c.md), [PWM](hardware/pwm.md), [UART](hardware/uart.md), [USB](hardware/usb.md) |
| Evidence | [Hardware sources](hardware/sources.md) |

## File formats

| Files of the PSP | Files of the emulator |
|---|---|
| [NAND image](formats/nand-image.md) | [NAND changes](formats/nand-changes.md) |
| [PBP package](formats/pbp.md) | [Syscon state](formats/syscon-state.md) |
| [PSAR archive](formats/psar.md) | [Saved state](formats/saved-state.md) |
| [~PSP module](formats/psp-module.md) | [Memory Stick image](formats/stick-image.md) |
| | [Invented disc](formats/invented-disc.md) |
| | [Silent MP3](formats/silent-mp3.md) |
| | [ADPCM sound data](formats/adpcm.md) |

## The emulator

- [Our own IPL](own-ipl.md): how it operates, and what it does not do
- [Setup for a different program](setup-events.md): the events of `tools/start.py` for the launcher app
- [Design](design.md): the parts of the emulator and their interfaces
- [Desktop app](launcher.md): the design of the app that manages consoles, sticks and discs
- [Machine code for the main CPU](jit.md): how the JIT works, and why it changes no result
- [Speed](speed.md): where the time goes, and the ways to make the CPU faster
- [Data cache](data-cache.md): the result of a trial, for a later decision
- [Sequence of the depths](depth-sequence.md): a proposal for a change, and its measurement on a console
- [Unknown behavior](unknown-behavior.md): what real programs need and we do not know, in the sequence of its importance

## How we work

- [Worktrees](worktrees.md): how we divide and merge work
- [Code](code.md) and [Rust](rust.md): how we write code
- [Documents](documents.md) and [Language](language.md): how we write pages
- [Review](review.md): how we review changes
