# Syscon

## Summary

Syscon is a small chip with its own CPU. It controls the power, the buttons and the lights. The main CPU sends commands to it through a serial port and two GPIO pins. We did not verify these facts on our console.

**We emulate syscon at the protocol level.** The emulator does not run the program of the syscon chip. It answers each command directly.

## Registers

All addresses are physical. The port has the register layout of the ARM PL022. `documented` [1] PL022 names are in [2].

| Address | Name | Access | Function | Evidence |
|---|---|---|---|---|
| `0x1E580000` | Control 0 | R/W | The word size and the clock mode. All programs write `0xCF`: 16-bit words | `documented` [1] [3] |
| `0x1E580004` | Control 1 | R/W | Bit 1 switches the port on. Bit 2 makes syscon the master of the clock | `documented` [1] [2] |
| `0x1E580008` | Data | R/W | A write puts a word in the transmit queue. A read takes a word from the receive queue | `documented` [1] [2] |
| `0x1E58000C` | Status | R | See [Status](#status) | `documented` [1] [2] |
| `0x1E580014` | Interrupt enable | R/W | The 1.50 IPL writes 0 | `inferred` from [5]. The name is `documented` [2] |
| `0x1E580018` | Raw interrupts | R | Bit 0 shows an overrun, and bit 1 a timeout. Bits 2 and 3 show that a queue is half full or half empty | `documented` [2] |
| `0x1E580020` | Interrupt clear | W | Bit 0 clears the overrun, and bit 1 the timeout | `documented` [1] [2] |
| `0x1E580024` | DMA control | R/W | The 1.50 IPL writes 0 | `inferred` from [5]. The name is `documented` [2] |

### Status

| Bit | Function |
|---|---|
| 0 | The transmit queue is empty |
| 1 | The transmit queue has space |
| 2 | The receive queue has data |
| 3 | The receive queue is full |
| 4 | The port is busy |

`documented` [1] [2]

## Pins

| Pin | Direction | Function |
|---|---|---|
| GPIO 3 | To syscon | The CPU makes it 1 when a command is ready |
| GPIO 4 | From syscon | Syscon makes an interrupt with it when the answer is ready |

`documented` [1]

## Serial port

One exchange has these steps. `documented` [1], and `inferred` from [5]

1. The CPU makes pin 3 low and empties the receive queue.
2. It writes the command to the transmit queue. Each word has two bytes, and the first byte is in bits 8 to 15.
3. It switches the port on and makes pin 3 high.
4. Syscon moves the data, does the command and changes pin 4.
5. The CPU clears the interrupt of pin 4 and reads the answer.
6. It switches the port off and makes pin 3 low.

Each queue has 8 words. This is `inferred` from [5], which reads a maximum of 8 words for an answer.

### Command

| Byte | Contents |
|---|---|
| 0 | The command |
| 1 | The length: 2 and the number of data bytes |
| 2 and more | The data |
| Last | The checksum: the sum of all bytes before it, with all bits inverted |

### Answer

| Byte | Contents |
|---|---|
| 0 | A status byte. Its bits show, for example, the power adapter and the wireless power |
| 1 | The length: 3 and the number of data bytes |
| 2 | The result code |
| 3 and more | The data |
| Last | The checksum |

The two formats are `documented` [1] [3]. The bits of the status byte are `documented` [3]. These are the bits for the PSP-1000:

| Bit | Function |
|---|---|
| 0 | The power adapter gives power |
| 1 | The WLAN has power |
| 2 | The headphone remote has power |
| 3 | The alarm rings |
| 4 | The user holds the power switch |
| 5 | The battery is low |

`syscon.prx` 1.50 compares this byte with the byte of the answer before it, and tells `power.prx` about a change of bit 4. The menu then goes to sleep after a short press. `inferred` from `syscon.prx` and from our run

### Result codes

| Code | Meaning | Evidence |
|---|---|---|
| `0x80`, `0x81` | Send the command again | `documented` [1] |
| `0x82` | Success | `documented` [4] |
| `0x83` | Error | `documented` [4] |
| `0x84` | The command is not supported | `documented` [4] |
| `0x87` | An incorrect number in the data | `documented` [4] |

## Commands

These are the commands that the 1.50 IPL, the 1.50 kernel and the 1.50 VSH send. The names are `documented` [3]. All numbers have the low byte first.

| Command | Name | Answer data |
|---|---|---|
| `0x01` | Read the version | 4 bytes. The type is in bits 0 to 7, and 0 is a development unit in [3]. The version is in bits 16 to 23 |
| `0x05` | Read the temperature | 2 bytes. The syscon program of [4] always gives 0 |
| `0x07` | Read the buttons | 4 bytes. See [Buttons](#buttons) |
| `0x08` | Read the buttons and the stick | 6 bytes. See [Buttons and stick](#buttons-and-stick) |
| `0x09` | Read the clock | 4 bytes. See [Clock and alarm](#clock-and-alarm) |
| `0x0A` | Read the alarm | 4 bytes |
| `0x0B` | Read the status of the power supply | 1 byte in [4]. Bit 1: there is a battery. Bit 7: the battery charges |
| `0x0E` | Read the start reason | 2 bytes in [4]. Bit 7 shows a resume |
| `0x0F` | Read the start request | 1 byte in [4], which is always `0xFF` there. A note in [4] tells that the command is probably not in use |
| `0x11` | Read the build time | 12 digits: the year, month, day, hour and minute |
| `0x20` | Set the clock | No data. The command has 4 bytes |
| `0x22` | Set the alarm | No data. The command has 4 bytes |
| `0x23` | Write the scratchpad | No data. The command has a selection byte, and then 1, 2, 4 or 8 bytes. `inferred` from `syscon.prx` 1.50 at `0x1b6c` |
| `0x24` | Read the scratchpad | 1, 2, 4 or 8 bytes. See [Scratchpad](#scratchpad) |
| `0x25` | Set a parameter | No data. The command has 8 bytes. A new syscon also permits a byte with the parameter number. Parameter 0 is for the battery. `documented` [3] The 1.50 IPL sends it with the 8-byte form |
| `0x26` | Read a parameter | The 8 bytes of `0x25`. `documented` [3] See [Battery parameter](#battery-parameter) |
| `0x31` | Set the watchdog timer | No data. See [Watchdog](#watchdog) |
| `0x32` | Reset a device | No data. See [Switches](#switches) |
| `0x33` | Set the polling of the analog stick | No data |
| `0x34` | Set the power of the headphone remote | No data |
| `0x35` | Switch the console off | See [Power-off](#power-off). The command has no data, and the driver does not read the answer |
| `0x36` | Start the sleep | See [Sleep](#sleep). The driver does not read the answer |
| `0x40` | Read the version of Pommel, the chip that controls the power supply | 4 bytes. The IPL of 6.61 needs them |
| `0x42` | Set a voltage | No data. The command has a selection byte and a value of 16 bits |
| `0x45` | Set the power of parts of the console | No data. See [Power of the parts](#power-of-the-parts) |
| `0x46` | Read the power status | 4 bytes. In the PSP-1000, the bits show which parts have power |
| `0x47` | Set the LEDs | No data |
| `0x4B` | Set the power of the UMD controller, Lepton | No data |
| `0x4C` | Set the power of the Memory Stick in interface 0 | No data. `inferred` from `syscon.prx` at `0x248C` and `mscm.prx` at `0x61E0`, both 1.50 |
| `0x4D` | Set the power for interface 1 of the Memory Stick controller | The same source, at `0x24D8` |
| `0x61` | Read the status and the capacity of the battery | See [Battery after a sleep](#battery-after-a-sleep) |
| `0x67` | Read the full capacity of the battery | See [Battery after a sleep](#battery-after-a-sleep) |
| `0x74` | Probably read the memory of the battery | See [Battery memory](#battery-memory) |

### Battery memory

The menu of ARK-4 sends command `0x74` with one data byte, first 7 and then 9. It expects 2 bytes, with the low byte first, and makes one number of 32 bits from the two answers. After an error of the driver, it uses no number. `inferred` from that program in the RAM of 6.61

Its menu can change the kind of the battery. Thus the command probably reads the memory of the battery, and the data byte is an address. This is a `guess`.

### Battery after a sleep

After a sleep, the 1.50 IPL sends `0x0F`, `0x61` and `0x67`, and gives the values to the firmware. From `0x61`, it uses 3 bytes: a status, and then a number with the low byte first. From `0x67`, it uses a number. `inferred` from the 1.50 IPL, part 2, at `0x40006FC`, `0x40059A4` and `0x4005C84` The names are `documented` [3].

The IPL does not examine the result of `0x61` and `0x67`. We do not know what syscon answers without a battery.

### Battery parameter

Bytes 0 and 1 of parameter 0 are a capacity of the battery, with the low byte first. The names in [9] tell that the console goes to sleep at this capacity. `documented` [9]

Before a sleep, `power.prx` 1.50 reads the parameter with `0x26`. It changes only bytes 0 and 1, and sends the 8 bytes again with `0x25`. After the wake-up, it does the same with a different capacity. `inferred` from `power.prx` at `0x2164` and from our run

A new syscon also permits `0x26` with a byte for the parameter number. `documented` [3]

### Sleep

Command `0x36` switches the power of the main chip off, but not that of the main RAM. The name is `documented` [3]. It has one data byte, a condition for the wake-up. The syscon program of [4] uses only bits 3 to 5 of it. `documented` [4] The source does not show what they do.

| Byte | Who uses it | Evidence |
|---|---|---|
| `0x08` | A game. `power.prx` starts with this value | `inferred` from `power.prx` 2.50 at `0x1F28`, and from our run of a game on 2.50 |
| `0x20` | The menu. `vshbridge.prx` is the only module that we found in 1.50 and 2.50 that imports the function for a new value | `inferred` from the imports, from `power.prx` 2.50 at `0x2494`, and from our runs of the two menus |
| `0x28` | The menu of 3.52. It has the bits of the two other values | `inferred` from our run of this menu |

In the emulator, the three values have the same effect: the power switch and the alarm end the sleep. This is a `guess` for each value. A different value stops the machine.

After the command, the driver waits in an endless loop. `inferred` from `syscon.prx` 1.50 at `0x31E8`

The power switch and the alarm can end the sleep. `documented` [10] Then the CPU starts at the boot ROM as at a cold start, and bit 7 of the start reason is 1. `documented` [3] The IPL examines this bit and continues the firmware from the main RAM. `inferred` from the 1.50 IPL, part 2, at `0x4000494`

### Power-off

Command `0x35` switches the power of the console off, also that of the main RAM. The name is `documented` [3]. `syscon.prx` 1.50 sends it with no data byte and then waits in the same endless loop as for the sleep. `inferred` from the code at `0x2170`

`power.prx` 1.50 selects between the sleep and the power-off. After a press of the switch, it waits for the release for a maximum of 2,000,000 microseconds. If the user releases the switch in this time, the console sleeps. If not, it switches off. `inferred` from the code at `0xC50` and from our run, in which the command came approx. 2.3 seconds after the press.

Syscon keeps its clock, its alarm and its scratchpad while the console is off. `inferred` from `rtc.prx` 1.50, which needs them for the date. We do not know if it also keeps the battery parameter.

### Buttons

| Bits | Function | Active value |
|---|---|---|
| 0 to 3 | Up, right, down, left | 0 |
| 4 to 7 | Triangle, circle, cross, square | 0 |
| 8 | SELECT | 0 |
| 9 and 10 | L and R | 0 |
| 11 | START | 0 |
| 12 | HOME | 0 |
| 13 | The hold switch is on | 0 |
| 14 | The WLAN switch is on | 0 |
| 15 | A headphone remote is connected | 1 |
| 16 and 17 | Volume up, volume down | 0 |
| 18 | The display button | 0 |
| 19 | The sound button | 0 |
| 20 | There is a disc | 1 |
| 21 | There is a Memory Stick | 1 |
| 24 and 25 | Unknown | |

The active values, and the functions of bits 15, 20 and 21, are `documented` [3]. The other functions are `inferred` from the 1.50 `ctrl` driver. That driver moves each bit to the location that the function has in the public header, which is `documented` [7]. The names of bits 0 to 21 in [3] agree with this.

### Buttons and stick

The 1.50 `ctrl` driver has two modes. It sends command `0x07` if the program wants only the buttons, and command `0x08` if the program also wants the stick. `inferred` from the driver at `0x3c4`. The data of `0x08` starts with the 4 bytes of `0x07`. Then it has one byte for the horizontal position and one byte for the vertical position. The driver uses `0x80` for the two positions when it has no stick data. For the horizontal position, 0 is left. For the vertical position, 0 is up. `documented` [8] When the mode changes, the driver sends command `0x33` with the new mode.

### Clock and alarm

Syscon has a clock that continues while the console is off. It counts half seconds in 32 bits. `rtc.prx` multiplies the count by 500,000 to get microseconds. The alarm has the same unit, and `0xFFFFFFFF` is no alarm.

All facts of this section are `inferred` from `rtc.prx` and `syscon.prx` 1.50. The names of the functions, such as `sceSysconReadClock`, agree with the NIDs that `rtc.prx` imports.

The alarm can end a sleep. `documented` [10] The status byte has a bit for it. We do not know if the alarm also starts a console that is off, and which value of the start reason it gives.

Only one function of `rtc.prx` 1.50 sends command `0x22`, the code at `0x774`. If there is no alarm, it sends `0xFFFFFFFF`. `rtc.prx` calls it when a program sets the date, because the count of the clock then changes. It is also there for other modules, but none of the other 121 modules of 1.50 has its identifier. So 1.50 probably sets no alarm by itself. `inferred` from these modules

The clock does not contain a date. `rtc.prx` keeps these values in the scratchpad:

| First byte | Size | Contents |
|---|---|---|
| 8 | 4 | The sum of all changes of the clock. When the user sets the date, the driver adds the old count to it, and sets the clock to 0 |
| 16 | 8 | The date for the count 0. The driver writes the time in microseconds, divided by 524,288. If it is 0, there is no date |
| 24 | 8 | A second date in the same unit |

### Scratchpad

Syscon has 32 bytes of memory for the firmware. This is not the scratchpad of the CPU. The first data byte of the two commands is the selection:

| Bits | Function |
|---|---|
| 0 and 1 | The size: 1, 2, 4 or 8 bytes |
| 2 to 7 | The first byte |

`documented` [3] [4] The 1.50 kernel reads 4 bytes from byte 8, and 8 bytes from byte 16. `inferred` See [kernel-start-1.50.md](kernel-start-1.50.md#syscon-commands).

### Switches

Each of these commands has one data byte.

| Command | Data |
|---|---|
| `0x32` | Bit 0 resets the main chip. See [Reset of the main chip](#reset-of-the-main-chip). Bit 1 resets a different device, and bit 7 then selects the mode. `documented` [3] [4] This device is the [UMD drive](#power-and-reset-of-the-umd-drive), `inferred` from `umdman.prx` |
| `0x33`, `0x34`, `0x4B` and `0x4C` | 0 is off and 1 is on. `documented` [3], but for `0x4C` it is `inferred` from `mscm.prx` 1.50. For `0x33`, bit 2 has a function that we do not know. `documented` [4] |
| `0x47` | Bit 7 selects the WLAN LED, bit 6 the Memory Stick LED, and bit 5 the power LED. Bit 4 switches the LED on. For a different type of syscon, bit 4 selects the Bluetooth LED, and bit 0 is the switch. `documented` [3] |

### Reset of the main chip

Command `0x32` with bit 0 starts the console again without a loss of the power. A program uses it with the kernel function for a cold reset. `documented` [3] [10]

| Data | Who sends it | Evidence |
|---|---|---|
| `0x01` | `power.prx`, for the usual cold reset. The program then waits in an endless loop | `documented` [3] [10] |
| `0x41` | `power.prx`, for a different mode. Only the kernel can select it. The driver first switches the power of the Memory Stick on, and then waits | `documented` [3] [10] |

The syscon program of [4] does these steps for bit 0. It is for a different model, so all facts in this list are `documented` [4] only for the PSP-E1000:

1. It makes one of its output pins low, starts its session with the main chip again, and makes the pin high. That this pin is the reset pin of the main chip is `inferred` from this sequence.
2. It sets the [watchdog](#watchdog). If bit 6 is 1 and a second condition is true, the timer is off. If not, it counts. We do not know the second condition.
3. It changes the start reason: it keeps only bits 2 and 6 of the old one, and sets bit 2. Thus bit 7 is 0, and the IPL does a cold start.
4. It gives no usual answer, because the result code is `0x80`.

This table tells what each part does in the reset:

| Part | In the reset | Evidence |
|---|---|---|
| The two CPUs, and all devices with registers in the main chip | They start as after power-on | `inferred` from the name of the function and from the endless loop of the driver. That each register gets its first value is a `guess` |
| The boot ROM | It is visible again, and the main CPU starts there | `inferred`: only the boot ROM can load the IPL for a cold start |
| The main RAM | It keeps its data | `guess`. No page or program tells it |
| The scratchpad, the shared RAM, the graphics memory and the RAM of the Media Engine | They lose their data | `guess`, the same as for a [sleep](../design.md#sleep) |
| The clock, the alarm, the scratchpad and the battery parameter of syscon | They stay | `inferred` from [4]: the function does not change them |
| The start reason | It is `0x04` | `documented` [4] for the PSP-E1000, and a `guess` for the PSP-1000 |
| The pages of the NAND | They stay | `inferred`: they also stay without power |
| The power of the Memory Stick | It stays | `inferred` from [10]: for `0x41`, the driver switches it on before the reset |
| The registers of the Memory Stick | They stay, because the stick keeps its power | `guess` |
| The power and the registers of the UMD drive | They stay in a reset with bit 0 only, because the command has a different bit for the drive. 6.61 first sends `0x32` with `0x82` and `0x4B` with 0, and these [remove the state of the drive](#power-and-reset-of-the-umd-drive). Thus the drive is new after the reset of 6.61 | `guess` for bit 0. The commands of 6.61 are `inferred` from our trace |
| The [power of the disc](umd.md#disc-power) | It goes off, because a GPIO pin of the main chip controls it | `inferred` from the reset of the GPIO registers |

### Power and reset of the UMD drive

Two commands control Lepton, the chip of the drive:

| Command | Data | Function |
|---|---|---|
| `0x32` | `0x82` | It holds the drive in its reset. In [4], two output pins become low |
| `0x32` | `0x02` | It ends the reset. In [4], the pins become high. A second condition can keep one of them |
| `0x4B` | 0 or 1 | It switches the power off or on |

The steps of the pins are `documented` [4] for the PSP-E1000. That low is the active level of the reset is `inferred` from the sequence of the driver. `umdman.prx` 1.50 (`0x8ffc` to `0x9160`) and 6.61 (`0x7cc0` to `0x7e48`, and `0x8a4c`) use these sequences:

1. **Off:** `0x32` with `0x82`, and then `0x4B` with 0.
2. **On:** `0x4B` with 1, and then `0x32` with `0x02`.

A trace of 6.61 in the emulator shows when they come. Before a [reset of the main chip](#reset-of-the-main-chip), the kernel switches the drive off. After the start, it switches the drive on, off again, and then `ata.prx` (`0x1e14`) reads the signature of the drive. It gives an error if the signature is absent.

### Power of the parts

Command `0x45` has 3 bytes with the low byte first. Bits 0 to 21 select the parts, and bit 23 is 1 to switch them on. `inferred` from `syscon.prx` 1.50. This driver has functions for the bits 1, 2, 3 and 19. We do not know which part each bit selects.

The firmware 1.50 sends this command when its menu shows a UMD with a game. The emulator accepts it, but it has no effect. Command `0x46` continues to give 0. This is a `guess`, and the firmware continued with it.

### Watchdog

Syscon has a timer that finds a CPU that does not operate. Command `0x31` has one data byte:

| Data | Function |
|---|---|
| 0 | The timer is off |
| `0x81` to `0xFF` | The timer starts. Bits 0 to 6 are the time |

`documented` [3] [4] The unit of the time is unknown. In [4], the counter starts at two times the value of bits 0 to 6, and a different part of that program can start it again.

Our `guess` is that syscon resets the CPU if the counter gets to 0. [4] has a note about the end of the counter, but not the code. The 1.50 IPL sets the timer after it reads leaf 5 of the ID storage. `inferred` from [5]

## Emulation

The modules are in `crates/psp-core/src/syscon/`.

- Syscon answers immediately. On a console, it needs time. This is a `guess` that no program needs the delay.
- Pin 4 becomes high with the answer, and low when pin 3 becomes low. This is `inferred` from the edge mode that [5] selects. The time of the low edge is a `guess`. If the pin is already high at the request, it first becomes low. See [Service mode](#service-mode).
- Bit 4 of the status byte shows the power switch. The other bits are always 0. This is a `guess`.
- The start reason is 0 at a cold start, `0x80` after a sleep and `0x04` after a [reset](#reset-of-the-main-chip). This is a `guess` for the other bits, which can tell what ended the sleep.
- A reset with `0x01` or `0x41` does what the [table](#reset-of-the-main-chip) tells. The two values have the same effect, because the watchdog has no effect. Each reset gives a warning, because the table has guesses. A reset during a write of the NAND is a fault.
- The sleep accepts only the conditions `0x08`, `0x20` and `0x28`. The [table](#sleep) tells who uses them. Only a new press of the power switch ends it, and also a power-off: a switch that the user still holds does not. This is a `guess`. The main CPU does not see this press until the user releases the switch. This is also a `guess`: if 1.50 sees it, it starts the next sleep at the release, and a console does not do this after a usual short press. The alarm does not end the sleep, and gives the warning that it does not ring. For the other parts, see [design.md](../design.md#sleep).
- The power status is 0: no optional part has power. This is a `guess`.
- The program gives the buttons to the machine. The switches of bits 13 and 14 are off, and there is no remote and no disc. Bit 21 is 1 while the machine has a Memory Stick.
- The stick stays in the center until the program moves it. The polling command `0x33` has no effect on it, which is a `guess`.
- With no [kept state](../formats/syscon-state.md), the clock is 0 at the start, so the console has no date, and the alarm is off. A new clock value starts a full half second. These are a `guess`. The clock uses the constant 222 MHz of the CPU, and not the time of the host.
- The alarm keeps its value, but it does not ring. Each value that is not `0xFFFFFFFF` gives a warning.
- With no kept state, the scratchpad contains only zeros at the start. This is a `guess`.
- The temperature is 0, and there is no battery. Commands `0x61` and `0x67` give 3 and 2 bytes that are 0, and command `0x0F` gives `0xFF`. This is a `guess`.
- Command `0x74` gives the result code `0x83` and no data, because there is no battery. This is a `guess`, and each use gives a warning.
- The switch of the UMD controller changes GPIO pin 24. See [umd.md](umd.md#emulation). The drive loses its state when its power goes off, and when `0x32` with `0x82` holds it in its reset. `0x02` changes nothing, because the drive is then already new. The switch `0x4C` controls the power of the [Memory Stick](memory-stick.md#emulation). Command `0x4D` is a fault. The other switches have no effect, because we do not emulate their devices yet.
- The battery parameter has no effect, because there is no battery. Syscon keeps it for command `0x26`. Before the first `0x25`, it is 0, which is a `guess`. The two forms with the parameter number are faults.
- The watchdog has no effect. The device examines the data byte and does not start a timer. Thus a CPU that does not operate gets no reset.
- The voltage command has no effect, and the device does not examine its value.
- The version, the build time and the Pommel version come from the machine, because they are different between models. It uses `0x00010600`, `200409230625` and `0x00000103`. iplsdk gives these values for the board TA-079 v1. `documented` [6] We do not know the board of our console.
- The port status never shows a busy port, and the timeout does not occur.

These conditions are faults, so that we see them: an unknown command, an unknown bit in the data of a switch, an access after the end of the scratchpad, an incorrect length or checksum, a request while the port is off, a write to a full queue, and a read of an empty queue. A real syscon gives an error code for some of them.

### Service mode

The service mode of a console starts a program from the Memory Stick. The boot ROM starts the stick if [pin 4 is high](boot-rom.md#3-boot-source), and it sends no command to syscon. Thus syscon must hold the pin high at the start. Our own IPL and the IPL of 1.50 wait for a rising edge of this pin, so it must become low before the first answer.

In the emulator, only tests use this mode, with `Machine::use_service_mode`. There is no option for the user. The mode does three things, and each one is a `guess`:

| Behavior | Test on a console |
|---|---|
| Pin 4 is high at the start | The boot ROM needs this, so it is only a `guess` that syscon makes it high. Read the pin in a program from the stick, before its first command |
| The stick has power at the start | Read the switches with command `0x46`, before a command for the power |
| Pin 4 becomes low when the CPU makes pin 3 high | Read the pin after each step of the first exchange |

After a sleep or a [reset](#reset-of-the-main-chip), the mode is active again. This is also a `guess`. A [saved state](../design.md#saved-states) does not have the mode.

The test `service_mode.rs` starts an invented IPL from an invented stick with our boot ROM. `tools/check.sh` runs it if the image of the boot ROM exists.

## Open questions

- **How does syscon report the alarm?** Set an alarm on a console, and look at the status byte and at the interrupt pin.
- **Does the alarm start a console that is off?** Set an alarm, switch the console off, and wait. If it starts, read command `0x0E`.
- **Does syscon keep the battery parameter in a power-off?** Write it, switch the console off and on, and read it before the IPL writes it. This needs a program in the place of the IPL.
- **Does syscon switch the console off without a command?** Start a program that does not answer to the switch, and hold the switch for ten seconds.
- **What does syscon answer on our console?** Record the answers to the commands of this page.
- **Does the firmware use our machine as a development unit?** The sources disagree. [6] gives the type 0 to the retail board TA-079 v1, but [3] uses this type for a development unit. Find the code of the firmware that reads the type, and read the version on a console.
- **What does syscon answer to `0x61` and `0x67` without a battery?** Remove the battery of a console, use the power adapter, and record the result code and the data.
- **What does syscon answer to `0x74` without a battery?** Remove the battery of a console, and use the power adapter. Send the command with 7 and with 9, and record the result code and the data. Do this again with a battery.
- **What is the difference between the sleep conditions `0x08`, `0x20` and `0x28`?** Let a console sleep with each value, and try each event that can wake it: the power switch, the alarm, the remote control and a power adapter.
- **What is the start reason after a sleep?** Let a console sleep. Wake it with the switch and with the alarm, and read command `0x0E`.
- **Does the main CPU see the press that ends the sleep?** Wake a console, hold the switch for two seconds, and release it. If the console sleeps again or switches off, the main CPU sees the press.
- **Does a switch that the user holds end the sleep?** Hold the power switch for one second, and look if the console sleeps.
- **Which memories keep their data in a reset?** Write a pattern into the main RAM, the shared RAM, the graphics memory and the scratchpad of the CPU. Send `0x32` with `0x01`, and read the memories before the IPL writes to them. This needs a program in the place of the IPL.
- **What is the start reason after a reset?** Send `0x32` with `0x01`, and read command `0x0E` after the start. Do it again with `0x41`, and after a sleep.
- **Do the Memory Stick and the UMD drive keep their registers in a reset?** Select the parallel mode of the stick, and send `0x32` with `0x41`. Then read a register of the stick in parallel mode, before a program changes the power. For the drive, send packet `0x1B`, do the reset and read GPIO pin 24.
- **What do the registers of the UMD drive give without power?** Send `0x32` with `0x82` and `0x4B` with 0. Then read `0x1D700002` to `0x1D700007`.
- **How long does an answer take?** Measure the time between pin 3 and pin 4.
- **When does pin 4 become low?** Read the pin after each step of an exchange.

## Sources

1. iplsdk, [`src/syscon`](https://github.com/DaveeFTW/iplsdk/tree/ca02f07c4e068fff84d3336d63d2db7b220e4bd5/src/syscon)
2. iplsdk, [`src/spi`](https://github.com/DaveeFTW/iplsdk/tree/ca02f07c4e068fff84d3336d63d2db7b220e4bd5/src/spi). It uses the names of the [ARM PL022](https://developer.arm.com/documentation/ddi0194/latest/)
3. uOFW, [`include/syscon.h`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/include/syscon.h) and [`src/syscon/syscon.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/syscon/syscon.c)
4. uOFW, [`src/syscon_firmware`](https://github.com/uofw/uofw/tree/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/syscon_firmware). This is the syscon program of a different model, the PSP-E1000 with the board TA-096
5. The 1.50 IPL, part 2. See [ipl-1.50.md](ipl-1.50.md)
6. iplsdk, [`src/model`](https://github.com/DaveeFTW/iplsdk/tree/ca02f07c4e068fff84d3336d63d2db7b220e4bd5/src/model). It has a table of boards and versions
7. PSPSDK, [`pspctrl.h`](https://github.com/pspdev/pspsdk/blob/c3da4314d783ac26323e5cdaf8163ac369c2089d/src/ctrl/pspctrl.h#L43-L100)
8. uOFW, [`include/ctrl.h`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/include/ctrl.h)
9. uOFW, [`src/kd/power/power.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/power/power.c), `_scePowerChangeSuspendCap`
10. uOFW, [`src/kd/power/powerSwitch.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/power/powerSwitch.c)
