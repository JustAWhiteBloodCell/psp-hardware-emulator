# Credits

This page lists the projects, the documents and the software that this project depends on. It tells what we used, who made it, and which license it has.

We read the licenses on 2026-12-26. The names of the authors are the ones that each project shows. "No license found" means that we looked in the main folder, the README and the files that we cite. Each page of the wiki has its own list of sources with the exact files.

Our own code and documents have the license [GPL 3.0 or later](../README.md#license). The data and the software of other people keep their own licenses.

## What we took

Usually we take only facts from other projects, and write our own code and text. These are the exceptions:

| In our repository | From | License of the source |
|---|---|---|
| The 128 pairs of numbers in `crates/psp/shaders/reciprocal.glsl`, and in the compiled shaders that use it | [PPSSPP](#emulators-and-tests). Its author measured them on a console. See [Division by W](hardware/graphics-engine.md#division-by-w) | GPL 2.0 or later, in the header of [`GEMath.cpp`](https://github.com/hrydgard/ppsspp/blob/96a3b9134c58dc2760afe3b9f7fe12bd8efe0580/GPU/Software/GEMath.cpp), which has the table now, and of `TransformUnit.cpp`, which had it first |
| The step `mix` in `tools/vfpu_record/` and `crates/psp-core/tests/vfpu_recording/operands.rs` | [MurmurHash3](https://github.com/aappleby/smhasher/blob/07bb4de10a63e8cc2e1724865454eba635742383/src/MurmurHash3.cpp#L1-L3) by Austin Appleby | Public domain |
| Some operands and console results in the tests of the CPU, the FPU and the VFPU, in `crates/psp-core/tests/`, and the fog colors in `crates/psp/tests/renderer/single_vertex.rs` | [pspautotests](#emulators-and-tests) | No license found |
| Some values in `vfpu_matrix.rs` and `vfpu_constants.rs`, in `crates/psp-core/tests/` | [vfpu-docs](#hardware-documents-and-code) | GPL 3.0 |
| One rounding limit of `vmul` in `vfpu_arithmetic.rs`, some values of `vdot` in `vfpu_dot.rs` and of `vcrsp` in `vfpu_matrix.rs`, in the same folder | The recordings by danzel in [issue 21070](https://github.com/hrydgard/ppsspp/issues/21070) of PPSSPP | No license found |

The comments in the test files name these sources, or the page that names them. A comment also names the values that are from our own recording. These replaced values of other projects for `vadd`, `vsub`, `vmul`, `vdiv`, `vdot`, the products of matrices, `vsbn`, `vsbz` and `vlgb`. The tables of the VFPU functions are not from a different project: we calculated them from [our own recording](testing.md#recording-of-the-vfpu).

**Plan.** We will replace the data of pspautotests, danzel and vfpu-docs, and the 128 pairs of numbers of PPSSPP, with our own measurements on a PSP-1001. Until then, the data stays in the repository with the name of its source.

**Rule.** We add no more data from a source without a license.

## What we only read

Except for the data in the table above, we used the projects in the next three sections only for facts. We copied no code from them.

### Hardware documents and code

| Project | Authors | License | What we used it for | Pages |
|---|---|---|---|---|
| [uOFW](https://github.com/uofw/uofw) | The uOFW team | [MIT, with parts of PSPSDK under BSD](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/COPYING) | Names and functions of registers, the drivers of the kernel, KIRK, errors of the firmware | [NAND image](formats/nand-image.md), [Audio](hardware/audio.md), [Boot ROM](hardware/boot-rom.md), [Boot sequence](hardware/boot.md), [Start of custom firmware](hardware/cfw-start.md), [CPU](hardware/cpu.md), [Display](hardware/display.md), [GPIO](hardware/gpio.md), [Graphics engine](hardware/graphics-engine.md), [Graphics memory control](hardware/graphics-memory.md), [I2C port, clock generator and audio codec](hardware/i2c.md), [Interrupt controller](hardware/interrupts.md), [1.50 IPL](hardware/ipl-1.50.md), [1.50 kernel](hardware/kernel-start-1.50.md), [KIRK](hardware/kirk.md), [NAND](hardware/nand.md), [Sources](hardware/sources.md), [Syscon](hardware/syscon.md), [System registers](hardware/sysreg.md), [Timers](hardware/timers.md), [Feature suite](feature-suite.md) |
| [PSPTEK](https://uofw.github.io/upspd/docs/hardware/PSPTEK.htm) | trap15 | No license found | Memory map, registers, interrupts, NAND, KIRK | [CPU](hardware/cpu.md), [Display](hardware/display.md), [GPIO](hardware/gpio.md), [Graphics engine](hardware/graphics-engine.md), [Graphics memory control](hardware/graphics-memory.md), [I2C port, clock generator and audio codec](hardware/i2c.md), [Interrupt controller](hardware/interrupts.md), [KIRK](hardware/kirk.md), [Media Engine](hardware/media-engine.md), [Memory protection](hardware/memory-protection.md), [Memory map](hardware/memory.md), [NAND](hardware/nand.md), [PWM](hardware/pwm.md), [Sources](hardware/sources.md), [System registers](hardware/sysreg.md), [Timers](hardware/timers.md), [UART](hardware/uart.md) |
| [iplsdk](https://github.com/DaveeFTW/iplsdk) | Davee | [MIT](https://github.com/DaveeFTW/iplsdk/blob/ca02f07c4e068fff84d3336d63d2db7b220e4bd5/LICENSE) | Syscon, SPI, GPIO, display, NAND, KIRK and the main memory controller | [NAND image](formats/nand-image.md), [Display](hardware/display.md), [GPIO](hardware/gpio.md), [1.50 IPL](hardware/ipl-1.50.md), [KIRK](hardware/kirk.md), [Main memory controller](hardware/memory-controller.md), [NAND](hardware/nand.md), [Sources](hardware/sources.md), [Syscon](hardware/syscon.md), [System registers](hardware/sysreg.md), [UART](hardware/uart.md) |
| [vfpu-docs](https://github.com/pspdev/vfpu-docs) | The pspdev project | [GPL 3.0](https://github.com/pspdev/vfpu-docs/blob/f283bbb8d2ed39b6fa3414bd9f62632143b63e06/LICENSE) | Instructions of the VFPU. See also [What we took](#what-we-took) | [Sources](hardware/sources.md), [VFPU](hardware/vfpu.md) |
| [psp-media-engine-cracking-the-unknown](https://github.com/mcidclan/psp-media-engine-cracking-the-unknown) | m-c/d (mcidclan) | [MIT](https://github.com/mcidclan/psp-media-engine-cracking-the-unknown/blob/f921778663f0c72d929006bacba9f7d0390de49f/LICENSE.md) | The VME and the video registers | [Media Engine](hardware/media-engine.md), [VME](hardware/vme.md) |
| [psp-media-engine-reload](https://github.com/mcidclan/psp-media-engine-reload) | m-c/d (mcidclan) | [MIT](https://github.com/mcidclan/psp-media-engine-reload/blob/006ac291d03ce0fb35b2df1567ad55b838e1da17/LICENSE.md) | The Media Engine | [Media Engine](hardware/media-engine.md) |
| [vme2-next-level](https://github.com/Th6uD1nk/vme2-next-level) | m-c/d, Th6uD1nk | [MIT](https://github.com/Th6uD1nk/vme2-next-level/blob/26802c1daf943b57caf23328e183d41157e0f05f/LICENSE.md) | The VME. We read only its documents | [VME](hardware/vme.md) |
| [ghidra-allegrex](https://github.com/kotcrab/ghidra-allegrex) | kotcrab | [Apache 2.0](https://github.com/kotcrab/ghidra-allegrex/blob/4e46aa146a6e8fc3369cf4a7e4053f3ea5b05a1d/LICENSE) | Two instructions of the Media Engine | [Media Engine](hardware/media-engine.md) |
| [upspd](https://github.com/uofw/upspd), the documents and the wiki of uOFW | The uOFW project | [No license found](https://github.com/uofw/upspd/blob/e85bb53b642d2ff2e5fbaa23c48f381a86a3a745/README.md) | The Media Engine | [Media Engine](hardware/media-engine.md) |
| YAPSPD, [chapter 3](https://gigawiz.github.io/yapspd/html_chapters_split/chap3.html) and [chapter 11](http://hitmen.c02.at/files/yapspd/psp_doc/chap11.html) | groepaz/hitmen | No license found | The mainboard and the commands of the graphics engine | [Graphics engine](hardware/graphics-engine.md), [NAND](hardware/nand.md) |
| [Linux](https://github.com/torvalds/linux) 6.12 | Alex Dubov for the Memory Stick, Openmoko and Simtec Electronics for the header of the PL080 | [GPL 2.0](https://github.com/torvalds/linux/blob/v6.12/COPYING) | Memory Stick, ATA and the DMA controller | [DMA controller for the audio and the Memory Stick](hardware/dma-controller.md), [DMA copy channel](hardware/dma.md), [Memory Stick media](hardware/memory-stick-media.md), [UMD drive](hardware/umd.md) |
| [FFmpeg](https://github.com/FFmpeg/FFmpeg) | Maxim Poliakovski for ATRAC3plus | [LGPL 2.1 or later](https://github.com/FFmpeg/FFmpeg/blob/65a7c554fe200af5911f90c19c1ee06717434cf1/LICENSE.md) | How the ATRAC3plus format and the ADPCM format operate | [Media Engine](hardware/media-engine.md), [ADPCM sound data](formats/adpcm.md) |
| [vgmstream](https://github.com/vgmstream/vgmstream) | Adam Gashlin, bnnm and contributors | [ISC](https://github.com/vgmstream/vgmstream/blob/cd98dc3337de202a7bf641a3e6e718546f1ecb99/COPYING) | The flags of the ADPCM format | [ADPCM sound data](formats/adpcm.md) |

### Emulators and tests

| Project | Authors | License | What we used it for | Pages |
|---|---|---|---|---|
| [PPSSPP](https://github.com/hrydgard/ppsspp) | Henrik Rydgård and many contributors | [GPL 2.0](https://github.com/hrydgard/ppsspp/blob/96a3b9134c58dc2760afe3b9f7fe12bd8efe0580/LICENSE.TXT), [or later](https://github.com/hrydgard/ppsspp/blob/96a3b9134c58dc2760afe3b9f7fe12bd8efe0580/README.md) | The calculations of the graphics engine, file formats, the memory map. See also [What we took](#what-we-took) | [PBP package](formats/pbp.md), [PSAR archive](formats/psar.md), [~PSP module](formats/psp-module.md), [Graphics engine](hardware/graphics-engine.md), [KIRK](hardware/kirk.md), [Memory map](hardware/memory.md), [Sources](hardware/sources.md), [System registers](hardware/sysreg.md), [VFPU](hardware/vfpu.md) |
| libkirk, [a part of PPSSPP](https://github.com/hrydgard/ppsspp/tree/96a3b9134c58dc2760afe3b9f7fe12bd8efe0580/ext/libkirk) | Draan, with the help of coyotebean, Davee, hitchhikr, kgsws, liquidzigong, Mathieulh, Proxima and SilverSpring | GPL 3.0 or later, in the header of `kirk_engine.c`. This file also contains keys | The commands of KIRK | [KIRK](hardware/kirk.md), [~PSP module](formats/psp-module.md) |
| [PPSSPP documentation](https://www.ppsspp.org/docs/psp-hardware/gpu/texture-cache/) | The PPSSPP project | No license found | Texture cache and image formats | [Graphics engine](hardware/graphics-engine.md), [Graphics memory control](hardware/graphics-memory.md) |
| [pspautotests](https://github.com/hrydgard/pspautotests) | The pspautotests project | No license found. The [license file](https://github.com/hrydgard/pspautotests/blob/59f23c0475926067c3605a05d9e58ec7d13904f8/LICENSE.txt) only says that a license must still come | Results of a console for the CPU, the FPU, the VFPU and the graphics engine. See also [What we took](#what-we-took) | [CPU](hardware/cpu.md), [FPU](hardware/fpu.md), [Graphics engine](hardware/graphics-engine.md), [VFPU](hardware/vfpu.md), [Tests](testing.md) |
| [Jpcsp](https://github.com/jpcsp/jpcsp) | gid15, hli and other contributors | [GPL 3.0](https://github.com/jpcsp/jpcsp/blob/00ac4d6daedd89c0492093ae83fb0d3d819af414/COPYING) or later | Instructions of the CPU, the display, the Memory Stick, the UMD drive and the video decoder | [CPU](hardware/cpu.md), [Display](hardware/display.md), [Graphics engine](hardware/graphics-engine.md), [Memory Stick](hardware/memory-stick.md), [UMD drive](hardware/umd.md), [Video decoder](hardware/video-decoder.md) |

### Firmware tools and custom firmware

| Project | Authors | License | What we used it for | Pages |
|---|---|---|---|---|
| [ARK-4](https://github.com/PSP-Archive/ARK-4) | The contributors of ARK-4 | No license found for the project. [Some files](https://github.com/PSP-Archive/ARK-4/blob/7c03c3735503dc3fad999f4687b890fefef6467d/loader/rebootex/main.c#L1-L16) are a part of PRO, with GPL 3.0 or later | The start of custom firmware, and a target of this project | [~PSP module](formats/psp-module.md), [Boot ROM dump](hardware/boot-rom-dump.md), [Start of custom firmware](hardware/cfw-start.md), [VFPU recorder](../tools/vfpu_record/README.md), [Firmware targets](targets.md), [Dump your boot ROM](dump-your-boot-rom.md) |
| [PRO](https://github.com/jomkingal/procfw) (procfw) | Team PRO | [GPL 3.0](https://github.com/jomkingal/procfw/blob/ebc1108bce8f4f03376b17f2d3789b917bd197c3/readme.md), in its README. Some files say "or later", and some have no header | The start of custom firmware | [Start of custom firmware](hardware/cfw-start.md) |
| [pspdecrypt](https://github.com/John-K/pspdecrypt) | John-K, artart78, proximav and Draan | [GPL 3.0](https://github.com/John-K/pspdecrypt/blob/c156627db7634d395c380c0a9589130f603307fc/LICENSE.TXT) | Formats of the updater and the IPL | [Sources](hardware/sources.md) |
| [TimeMachine](https://github.com/draanPSP/timemachine) | draanPSP | [GPL 3.0](https://github.com/draanPSP/timemachine/blob/a238eb0c170c32386365f29d1e2e4851dd176e73/LICENSE) | Ways to make a dump of the boot ROM | [Boot ROM dump](hardware/boot-rom-dump.md), [Dump your boot ROM](dump-your-boot-rom.md) |
| [PSP_IPL_SDK](https://github.com/mathieulh/PSP_IPL_SDK) | BOOSTER, Mathieulh. The part `PANDORA` is by Team C+D | [GPL 2.0](https://github.com/mathieulh/PSP_IPL_SDK/blob/cf7fe15ca121d872bf99e24cbc0d17b93f384440/LICENSE). For `PANDORA`, its [readme](https://github.com/mathieulh/PSP_IPL_SDK/blob/cf7fe15ca121d872bf99e24cbc0d17b93f384440/PANDORA/readme.txt) applies | Ways to make a dump of the boot ROM | [Boot ROM dump](hardware/boot-rom-dump.md), [Dump your boot ROM](dump-your-boot-rom.md) |
| [pysweeper](https://github.com/khubik2/pysweeper) | khubik2 | [No license found](https://github.com/khubik2/pysweeper/blob/1808f3d86a7523d3d230a57de0abcd4d5139089d/README.md) | The service mode of a console | [Boot ROM dump](hardware/boot-rom-dump.md) |
| [Infinity](https://github.com/DaveeFTW/Infinity) | Davee | [MIT](https://github.com/DaveeFTW/Infinity/blob/6a4f269f8abcf65696064cad94ba9ac8b845bd74/LICENSE) | Which firmware PRO operates on | [VFPU recorder](../tools/vfpu_record/README.md) |

## Forums and web pages

| Page | Authors | License | What we used it for | Pages |
|---|---|---|---|---|
| [Custom IPL sample](https://forums.ps2dev.org/viewtopic.php?t=8850), forums.ps2dev.org | moonlight | No license found | The start from the Memory Stick | [Boot ROM dump](hardware/boot-rom-dump.md), [Boot sequence](hardware/boot.md), [Start of custom firmware](hardware/cfw-start.md), [Memory map](hardware/memory.md) |
| PSP Developer wiki, [NAND](https://psdevwiki.com/psp/NAND_Flash_Memory) and [PSF](https://psdevwiki.com/psp/PSF) | The authors of the wiki | Not examined, because the site refused our program | Contents of the NAND and of `PARAM.SFO` | [Invented disc](formats/invented-disc.md), [NAND image](formats/nand-image.md) |
| [New cIPL and Despertar del Cementerio 10](https://wololo.net/2024/04/20/release-new-cipl-and-despertar-del-cementerio-v10-for-every-psp/) | The Zett, wololo.net | All rights reserved | Recovery of a console | [Boot ROM dump](hardware/boot-rom-dump.md), [Dump your boot ROM](dump-your-boot-rom.md) |
| iFixit, [PSP 1000](https://www.ifixit.com/Device/PSP_1000) and [Battery Replacement](https://www.ifixit.com/Guide/PSP+1000+Battery+Replacement/1797) | The authors of iFixit | Not examined. We took only two facts | The place of the model number and the battery | [Dump your boot ROM](dump-your-boot-rom.md) |
| MultimediaWiki, [ATRAC3plus](https://wiki.multimedia.cx/index.php/ATRAC3plus) | The authors of the wiki | Not examined, because the site did not answer | The ATRAC3plus format | [VME](hardware/vme.md) |
| [PPSSPP issue 21070](https://github.com/hrydgard/ppsspp/issues/21070) | danzel, fp64 | No license found | Recordings and an analysis of the VFPU. See also [What we took](#what-we-took) | [VFPU](hardware/vfpu.md) |

## Data sheets and standards

These documents belong to their publishers. We used only facts.

| Document | Publisher | Pages |
|---|---|---|
| [K9F5608U0C](https://dtsheet.com/model/2169496) and [K9F5608U0D](https://dtsheet.com/model/2169535), NAND chips | Samsung | [NAND](hardware/nand.md) |
| [WM8750L](https://dtsheet.com/doc/1791637/wolfson-wm8750l), audio codec | Wolfson | [I2C](hardware/i2c.md) |
| [PL080](https://developer.arm.com/documentation/ddi0196/latest/), DMA controller, and [PL022](https://developer.arm.com/documentation/ddi0194/latest/), serial port | ARM | [DMA copy channel](hardware/dma.md), [Syscon](hardware/syscon.md) |
| [R4000 user's manual](https://groups.csail.mit.edu/cag/raw/documents/R4400_Uman_book_Ed2.pdf), [MIPS IV instruction set](https://www.cs.cmu.edu/afs/cs/academic/class/15740-f97/public/doc/mips-isa.pdf), and [MIPS32 instruction set](https://www.cs.cornell.edu/courses/cs3410/2008fa/MIPS_Vol2.pdf) | MIPS | [CPU](hardware/cpu.md), [FPU](hardware/fpu.md) |
| [H.264](https://www.itu.int/rec/T-REC-H.264) | ITU | [Video decoder](hardware/video-decoder.md) |
| [ECMA-119](https://ecma-international.org/publications-and-standards/standards/ecma-119/), the format of a disc | Ecma International | [Invented disc](formats/invented-disc.md) |
| [MPEG-Layer3, Bitstream Syntax and Decoding](https://mp3guessenc.sourceforge.io/MPEG%20Layer3%20Bitstream%20Syntax%20and%20Decoding.pdf), the format of an MP3 | M. Sieler and R. Sperschneider | [Silent MP3](formats/silent-mp3.md), [VME](hardware/vme.md) |
| [RFC 3339](https://www.rfc-editor.org/rfc/rfc3339), the format of a time | The Internet Society | [Feature suite](feature-suite.md) |
| FIPS 180, 186 and 197: SHA-1, ECDSA and AES | NIST | None. The code in `crates/psp-core/src/crypto/` names them |
| [Vulkan specification](https://docs.vulkan.org/spec/latest/chapters/limits.html) | Khronos | [Design](design.md) |

## Software

### In the emulator

| Software | Authors | License | Use |
|---|---|---|---|
| [SDL](https://github.com/libsdl-org/SDL) 3 | Sam Lantinga and contributors | [Zlib](https://github.com/libsdl-org/SDL/blob/4efb4a0d95e8187a77f2574d197e6843e483c5bf/LICENSE.txt) | Window, GPU, sound, controller, and the font of the menu bar |
| [`sdl3`](https://github.com/vhspace/sdl3-rs) | The authors in its `Cargo.toml` | [MIT](https://github.com/vhspace/sdl3-rs/blob/e1941afe4438c84207a30919164034ba5aa26792/LICENSE) | SDL for Rust |
| [`sdl3-sys`](https://codeberg.org/maia/sdl3-sys-rs) | Maia S Ravn | Zlib, in its `Cargo.toml` | The basis of `sdl3` |
| [`rust_h264`](https://github.com/roticv/rust_h264) | roticv | [MIT](https://github.com/roticv/rust_h264/blob/feacbfadcbbe1a55e39a78365283c6fd52cec497/LICENSE-MIT) or Apache 2.0. We use MIT. The text is in `licenses/` | [Pictures of a video](design.md#video-library) |
| [Cranelift](https://cranelift.dev/) 0.139.1, a part of [Wasmtime](https://github.com/bytecodealliance/wasmtime) | Bytecode Alliance and contributors | [Apache 2.0 with the LLVM exception](https://github.com/bytecodealliance/wasmtime/blob/2984ebe33cde25d67ea118063785fd101690c13b/LICENSE). The text is in `licenses/` | [Machine code](jit.md) for the main CPU |
| `regalloc2` and `target-lexicon` | The authors in their `Cargo.toml` | Apache 2.0 with the LLVM exception | Cranelift needs them |
| `libm` and `region` | The authors in their `Cargo.toml` | MIT | Cranelift needs them |
| `foldhash` | The authors in its `Cargo.toml` | Zlib | Cranelift needs it |
| `allocator-api2`, `anyhow`, `arbitrary`, `bumpalo`, `equivalent`, `fnv`, `gimli`, `hashbrown`, `heck`, `indexmap`, `log`, `memmap2`, `rustc-hash`, `serde`, `smallvec`, `stable_deref_trait` | The authors in their `Cargo.toml` | MIT or Apache 2.0 | Cranelift needs them |
| `bitflags`, `libc`, `pkg-config`, `vcpkg` | The authors in their `Cargo.toml` | MIT or Apache 2.0 | `sdl3` and `sdl3-sys` need them |

### In the desktop app

Only `launcher/` uses this software. See [Packages](launcher.md#packages) for the other packages that GPUI needs, and their licenses.

| Software | Authors | License | Use |
|---|---|---|---|
| [GPUI](https://github.com/zed-industries/gpui) 0.3.0 | Zed Industries | Apache 2.0, in its `LICENSE-APACHE` | The window |
| [`fatfs`](https://github.com/rafalh/rust-fatfs) 0.3.6 | Rafał Harabień | MIT, in its `LICENSE.txt` | The files on a Memory Stick |
| [`serde_json`](https://github.com/serde-rs/json) 1.0.150 | Erick Tryzelaar and David Tolnay | MIT or Apache 2.0 | The events of the setup |

### To build and test

| Software | Authors | License | Use |
|---|---|---|---|
| [Rust](https://github.com/rust-lang/rust) | The Rust Project Contributors | [MIT or Apache 2.0](https://github.com/rust-lang/rust/blob/143bfab4aedf6c025c0becfe9fb73f928b2c56f9/COPYRIGHT) | The language of the emulator |
| [glslc](https://github.com/google/shaderc), a part of Shaderc | Google | [Apache 2.0](https://github.com/google/shaderc/blob/3a6c74a0bd91523d55f9b7a134a5e87a353743c1/LICENSE) | Compiles the shaders |
| [pspdev](https://github.com/pspdev/pspdev) | PSP Homebrew Development | [MIT](https://github.com/pspdev/pspdev/blob/c7242430ae440f9be6b0cbe2fe2f467cca0b62d0/LICENSE) for its scripts. Each tool has its own license | Installs the compiler for [our programs](guest-programs.md) and our boot ROM |
| [PSPSDK](https://github.com/pspdev/pspsdk) | adresd, Marcus R. Brown, James Forshaw, John Kelley, Jesper Svennevid | [BSD](https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/LICENSE). `tools/PrxEncrypter` has GPL 3.0 | The libraries of our programs, and [facts about the functions](feature-suite.md), the [graphics engine](hardware/graphics-engine.md), the [buttons](hardware/syscon.md) and the [formats of a program](../tools/vfpu_record/README.md) |
| [binutils and GDB of pspdev](https://github.com/pspdev/binutils-gdb) | Free Software Foundation, pspdev | [GPL 3.0](https://github.com/pspdev/binutils-gdb/blob/a8b53fe2b5825fa86337623c743d21a19aeb0daf/COPYING3) or later | The assembler and the simulator, and the codes of the instructions in [CPU](hardware/cpu.md) and [VFPU](hardware/vfpu.md) |
| [PSPLINK](https://github.com/pspdev/psplinkusb) | TyRaNiD, Julian T, Rasmus B, John_K, pspdev | [BSD](https://github.com/pspdev/psplinkusb/blob/609e014a9d271ed6ffda50b00b9cdfe423c7cabf/LICENSE) | Runs the [VFPU recorder](../tools/vfpu_record/README.md) on a console |
| [OpenSSL](https://github.com/openssl/openssl) | The OpenSSL project | [Apache 2.0](https://github.com/openssl/openssl/blob/7c7d4fdd966d4b73fb65ca769f433797120854b3/LICENSE.txt) | AES and DES in the Python tools |

### Only compared

[Speed](speed.md) compares three libraries that make code for the CPU of the host. We use only [Cranelift](#in-the-emulator). The numbers come from crates.io, lib.rs and docs.rs.

- [dynasm-rs](https://github.com/CensoredUsername/dynasm-rs): [MPL 2.0](https://github.com/CensoredUsername/dynasm-rs/blob/0c53118a75cab855429d8da03e01932e3f5feb75/LICENSE)
- [iced-x86](https://github.com/icedland/iced): [MIT](https://github.com/icedland/iced/blob/fd8230c05488ea55e41a3432be0d40c1dc8b3353/LICENSE.txt)

## Rules for our pages

[Documents](documents.md) and [Language](language.md) use these sources:

| Source | Authors | License |
|---|---|---|
| [Diátaxis](https://diataxis.fr/) | Daniele Procida | [CC BY-SA 4.0](https://github.com/evildmp/diataxis-documentation-framework/blob/7947695353ecf47dca79013c808190c3b01f0cfb/LICENSE.rst) |
| [GitHub Docs](https://github.com/github/docs) | GitHub | [CC BY 4.0](https://github.com/github/docs/blob/4810584fb4e8cbac9a162cda0bdcad0b35de0dea/LICENSE) |
| [Google developer documentation style guide](https://developers.google.com/style/images) | Google | CC BY 4.0 |
| [ASD-STE100](https://www.asd-ste100.org/) | ASD | All rights reserved |
