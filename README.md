# psp-hardware-emulator

This project emulates the hardware of the Sony PSP. Its goal is to start existing firmware with no changes. The first target is a PSP-1001 with firmware 1.50.

The project is new. It has memory, a bus and a window, but no CPU yet.

- [AGENTS.md](AGENTS.md): the goal, the decisions and the work rules
- [docs/targets.md](docs/targets.md): the firmware versions that we test
- [docs/worktrees.md](docs/worktrees.md): how we divide and merge work
- [docs/testing.md](docs/testing.md): test-driven development and the firmware suite
- [docs/code.md](docs/code.md): how we write code
- [docs/documents.md](docs/documents.md): how we write pages for the wiki
- [docs/review.md](docs/review.md): how we review changes
- [docs/language.md](docs/language.md): how we write
- [docs/hardware/boot.md](docs/hardware/boot.md): the boot sequence and its limits
- [docs/hardware/nand.md](docs/hardware/nand.md): the NAND and its controller
- [docs/hardware/kirk.md](docs/hardware/kirk.md): the cryptographic device
- [docs/hardware/sysreg.md](docs/hardware/sysreg.md): reset, clocks and I/O enable
- [docs/hardware/gpio.md](docs/hardware/gpio.md): the general pins
- [docs/hardware/syscon.md](docs/hardware/syscon.md): the system controller and its serial port
- [docs/hardware/memory-controller.md](docs/hardware/memory-controller.md): how the main memory starts
- [docs/hardware/i2c.md](docs/hardware/i2c.md): the I2C port and the clock generator
- [docs/hardware/graphics-memory.md](docs/hardware/graphics-memory.md): how the graphics memory starts
- [docs/hardware/interrupts.md](docs/hardware/interrupts.md): the interrupt controller
- [docs/hardware/timers.md](docs/hardware/timers.md): the kernel clock and the system timers
- [docs/hardware/display.md](docs/hardware/display.md): the framebuffer and the LCD timing
- [docs/hardware/cpu.md](docs/hardware/cpu.md): the CPU, its instructions and exceptions

This repo contains no firmware and no keys. You supply your own files. See [firmware/README.md](firmware/README.md).

## Build

You need Rust and the SDL3 development files. On Debian 13, the package is `libsdl3-dev`.

```bash
cargo run -p psp
```

This shows a test picture. The emulator cannot start firmware yet.
