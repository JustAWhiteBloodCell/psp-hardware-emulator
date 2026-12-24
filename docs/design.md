# Design

This page gives the parts of the emulator and the interfaces between them.

## Parts

| Part | Job |
|---|---|
| `crates/psp-core` | The hardware. It has no window, no files and no threads |
| `crates/psp` | The program. It shows the screen in an SDL3 window or writes it to an image. Now it shows only a test picture |

## Interfaces

- **Machine.** `Machine` contains the CPU, the bus and all devices. One `step` runs one instruction, moves the time forward by one cycle, and gives the interrupt signal to the CPU.
- **Addresses.** `PhysAddr` and `VirtAddr` are different types. Only the CPU changes one into the other.
- **Memory.** `Memory` holds all RAM and the boot ROM. A device receives it as a parameter when it needs to copy data.
- **Devices.** Each register block implements `Device`. A device uses 32-bit registers with an offset from its base address.
- **Interrupts.** A device shows its active interrupt lines as bits. The bus joins them. After each step, the machine gives them to the interrupt controller, and the CPU gets one signal. A line stays active until the program clears its cause in the device.
- **Time.** The machine tells the bus how many CPU cycles are complete, and the bus tells each device.
- **Handles.** If the machine must talk to a device, for example to give it buttons, it keeps an `Rc<RefCell<...>>`. The bus gets a clone.
- **Two address ranges.** A device with registers and buffers in different locations uses one shared state and two small types that implement `Device`. Only one of them forwards time and interrupts.
- **CPU reset.** The system registers record the request. After each instruction, `Machine::step` takes the request through its handle, hides the boot ROM and restarts the CPU.
- **Bus.** `Bus` sends each access to `Memory` or to a device.
- **Faults.** An access that we do not emulate returns a `Fault` with the address. The machine stops and shows it. A device never invents a value.
- **Screen.** `screen::to_rgb` changes a framebuffer into RGB pixels. The image file and the window use the same function.

## Decisions

- The window uses the Rust `sdl3` package. There is no other UI toolkit, because a menu bar in the window is sufficient.
- The GPU of the host draws the graphics of the PSP. The owner selected this on 2026-12-24. There is no software renderer, so a picture can be a little different on each host.
- `psp-core` processes the display lists and keeps the state of the graphics engine. It does not use the GPU. The renderer is in `crates/psp`, and `psp-core` gives it the drawing work through an interface.
- The controller and the menu bar are not started.
- The CPU is a simple interpreter. We measure before we make it faster.
- All devices run in one thread and in a fixed sequence, so each run gives the same result. The pixels that the GPU draws, and a program that reads them, are the exceptions.
- `psp-core` has no dependencies. Ask the owner before you add one.
- The main CPU comes first. The second CPU (Media Engine) comes when a firmware needs it.
