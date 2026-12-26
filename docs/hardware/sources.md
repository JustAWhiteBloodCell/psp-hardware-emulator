# Hardware sources

This page lists the sources that many pages use, and where they disagree. Each page has its own list with the exact links. [Credits](../credits.md) has all projects, with their authors and licenses.

## Sources

| Source | Contents | Limits |
|---|---|---|
| [PSPTEK](https://uofw.github.io/upspd/docs/hardware/PSPTEK.htm) | Memory and I/O maps, interrupts, NAND, KIRK and LCD | The date is 2015. Many entries are unknown. We found no license |
| [uOFW](https://github.com/uofw/uofw) | Boot ROM, kernel drivers, KIRK ROM and register names | It comes from reverse engineering. The license is MIT, and the parts of PSPSDK use a BSD license |
| [iplsdk](https://github.com/DaveeFTW/iplsdk) | Drivers for syscon, SPI, GPIO, display, NAND and DDR | The license is MIT |
| [PPSSPP](https://github.com/hrydgard/ppsspp) | CPU, FPU and VFPU behavior | It emulates the firmware interface, so it is not evidence for hardware. The license is GPL 2.0 or later, and its libkirk uses GPL 3.0 or later |
| [vfpu-docs](https://github.com/pspdev/vfpu-docs) | VFPU instructions, with tests for a console | The license is GPLv3. Use only its facts |
| [pspdecrypt](https://github.com/John-K/pspdecrypt) | Formats of the updater (PSAR) and the IPL | The license is GPLv3 |

## Where the sources disagree

- **`0x1C100078`, I/O enable.** PSPTEK puts the NAND at bit 0. uOFW and iplsdk put it at bit 1.
- **`0x1C10004C`, reset.** PSPTEK puts the ATA HDD at bit 12 and the USB host at bit 13. iplsdk uses bits 11 and 12.
