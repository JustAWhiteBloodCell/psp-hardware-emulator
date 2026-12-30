# KIRK

## Summary

KIRK is the cryptographic device in the CPU chip. It decrypts the IPL and the firmware modules, calculates hashes and makes random numbers. The CPU gives it a command, a source address and a destination address. KIRK then reads and writes the memory without the CPU.

KIRK is a small processor with its own ROM. `documented` [4] We did not verify the facts on this page on our console. This page contains no keys.

## Registers

All addresses are physical. Each register has 32 bits.

| Address | Name | Access | Function | Evidence |
|---|---|---|---|---|
| `0x1DE00000` | Signature | R | The text `KIRK`, or `0x00000001`. See [Where the sources disagree](#where-the-sources-disagree) | `documented` [1] |
| `0x1DE00004` | Version | R | The text `0010`, or `0x00000001` | `documented` [1] |
| `0x1DE00008` | Error | R/W | The driver writes 1 after an error. See [Error register](#error-register) | `documented` [1] |
| `0x1DE0000C` | Start | R/W | 1 starts phase 1. 2 starts phase 2 | `documented` [1] |
| `0x1DE00010` | Command | R/W | Bits 0 to 4 contain the command number | `documented` [1] |
| `0x1DE00014` | Result | R/W | Zero means no error. See [Result codes](#result-codes) | `documented` [1] |
| `0x1DE00018` | Unknown | R/W | Unknown | `documented` [1] |
| `0x1DE0001C` | Status | R/W | See [Status bits](#status-bits) | `documented` [1] |
| `0x1DE00020` | Interrupt start | R/W | The driver writes a status mask here before a start with an interrupt | `inferred` from [3] |
| `0x1DE00024` | Interrupt end | R/W | The driver writes the same mask here after the interrupt | `inferred` from [3] |
| `0x1DE00028` | Command end | R/W | Write the status here to complete a phase | `inferred` from [3] and [5] |
| `0x1DE0002C` | Source | R/W | Physical address of the input | `documented` [1] |
| `0x1DE00030` | Destination | R/W | Physical address of the output | `documented` [1] |
| `0x1DE0004C` | Unknown | R/W | Unknown | `documented` [1] |
| `0x1DE00050` | Unknown | R/W | Unknown | `documented` [1] |

### Status bits

| Bit | Function | Evidence |
|---|---|---|
| 0 | Phase 1 is complete | `documented` [1] |
| 1 | After phase 1: an error. After phase 2: phase 2 is complete | `documented` [1] |
| 4 | Phase 2 is necessary | `documented` [1] |
| 5 | Possibly an error of phase 1 | `documented` [1] |

All bits are 0 while KIRK operates. `documented` [1] The kernel driver uses the mask `0x33` to wait for the end, and the mask `0x22` to find an error. `inferred` from [3]

## Behavior

### Preparation

1. Clear bit 10 of the reset register.
2. Set bit 7 of the bus clock register.

The boot ROM does these steps. `inferred` from [5]

[sysreg.md](sysreg.md) describes the two registers. The kernel driver sets the clock before each command and clears it after the command. `inferred` from [3]

KIRK uses the memory directly, so the driver writes the data cache back first. `inferred` from [3]

### Command sequence

1. Write the command, the source and the destination.
2. Write 1 to the start register. This starts phase 1.
3. Wait until the status is not zero.
4. Read the result.
5. Write the status to the command end register.

The boot ROM of a PSP-1001 does step 5 before step 4. Thus the result stays after the write. `inferred` from the [boot ROM of a PSP-1001](boot-rom-psp-1001.md#check-of-a-block)

This sequence is `inferred` from [3] and [5]. A write to the start register clears the status. `documented` [1]

### Phase 2

If status bit 4 is 1 after phase 1, the driver writes 2 to the start register. It then waits for the status again. The kernel driver and the boot ROM return an error after phase 2, also if phase 2 is complete. `inferred` from [3] and [5] Thus phase 2 looks like a method to end a command that failed.

The KIRK ROM has an internal state with three values. We do not know how they agree with the status bits.

| Internal state | When the ROM sets it | Evidence |
|---|---|---|
| 1 | Commands 1 to 18 end, with or without an error. An unknown command also sets it if KIRK is enabled | `documented` [4] |
| 2 | Command 0 ends without an error | `documented` [4] |
| 3 | A command arrives when KIRK is not enabled. The KIRK processor then stops in an endless loop | `documented` [4] |

Our `guess` is that state 1 sets bit 0, and that state 3 sets bit 4. An unknown command cannot answer this, because it also sets state 1. We do not know a safe test that gets state 3.

### Error register

After an error, the kernel driver writes 1 to `0x1DE00008`. `inferred` from [3] When the console resumes from sleep, it writes 1 and waits until the register is not 1. It then sends command 15. `inferred` from [3] Our `guess` is that this write resets KIRK. A test can write 1 after a fatal error, and then send a new command.

### Interrupt

KIRK uses interrupt 24. `documented` [1] The mask is `0x33` for phase 1 and 2 for phase 2. `inferred` from [3] The boot ROM does not use the interrupt. `inferred` from [5]

The kernel driver does these steps in sequence. All steps are `inferred` from [3].

1. Write the mask to `0x1DE00020`. Then write the phase to the start register.
2. In the interrupt handler, read the result and the status. Then write the status to the command end register `0x1DE00028`.
3. After the handler, in the thread that waits, write the mask to `0x1DE00024`.

The handler does not write to `0x1DE00024`. Thus the write to `0x1DE00028` must stop the interrupt line. If not, the interrupt starts again immediately. `inferred` from [3]

Our `guess` for the two registers is:

- A 1 in `0x1DE00020` permits the interrupt for that status bit. A read gives the mask, because iplsdk combines the value with the status. [8] The IPL of 6.61 does the same, in part 2 at `0x040051D0`. No source gives the value of a read.
- A 1 in `0x1DE00024` removes that bit from the mask.

To verify this, write different masks on a console, and read the two registers after each write.

### Commands

"Seed" means that command 15 must run first. If not, the result is `0xC`. All rows are `documented` [4].

| Number | Function | Seed |
|---|---|---|
| 0 | Decrypt a special boot program. Development consoles use it | No |
| 1 | Examine and decrypt a signed block. The IPL uses it | No |
| 2 | Decrypt a signed block and encrypt it for this console | Yes |
| 3 | Decrypt the output of command 2 | No |
| 4 | Encrypt with a key from a slot | Yes |
| 5 | Encrypt with a key of this console | Yes |
| 6 | Encrypt with a user key | Yes |
| 7 | Decrypt the output of command 4 | No |
| 8 | Decrypt the output of command 5 | No |
| 9 | Decrypt the output of command 6 | No |
| 10 | Examine the header of a signed block, without decryption | No |
| 11 | Calculate a SHA-1 hash | No |
| 12 | Make a pair of ECDSA keys | Yes |
| 13 | Multiply an ECDSA point | No |
| 14 | Make a random number of 20 bytes | Yes |
| 15 | Set the seed of the random number generator | No |
| 16 | Make an ECDSA signature | Yes |
| 17 | Examine an ECDSA signature | No |
| 18 | Examine a certificate of this console. See [Data layout of command 18](#data-layout-of-command-18) | No |

Any other number gives the result `0xD`. `documented` [4]

### Commands for the start sequence

| Step | Commands | Evidence |
|---|---|---|
| The boot ROM decrypts the IPL | 1 | `documented` [5] |
| The kernel starts its KIRK driver | 15 | `inferred` from [3], `InitSys` |
| The kernel decrypts and examines modules | 7 and 11. Some module types also use 8 | `inferred` from [3] |
| A different driver decrypts modules and updaters | 1, 3, 7, 11 and 17 | `inferred` from [6] |
| The kernel examines the console ID | 11 and 18 | `inferred` from [7] |

The drivers in [3], [6] and [7] are from later firmware than our first targets. For 1.00 and 1.50, we looked for command numbers near the calls in the decrypted modules. This search can miss some of them. `inferred` from the modules in the table

| Module | Firmware | Commands |
|---|---|---|
| `memlmd` | 1.00 and 1.50 | 1, 7, 11, 15 |
| `mesg_led` | 1.00 and 1.50 | 1, 7, 11, 14 |
| `openpsid` | 1.00 and 1.50 | 18 |
| `chkreg` | 1.50 | 18 |
| `semawm` | 1.00 and 1.50 | 14 |
| `chnnlsv` | 1.00 and 1.50 | 4, 5, 7, 8, 14 |
| `memab` | 1.00 and 1.50 | 4, 7, 11 to 14, 16 to 18. The entry Game Sharing of the 1.50 menu sends 14 through `memlmd`, one time |

`reboot.prx` also uses KIRK, but we do not know its commands. Log each command during the start to make this list complete.

Implement command 1 first. Then add 15, 7 and 11.

### Data layout of command 1

The input starts with a header of `0x90` bytes. All numbers are little-endian. `inferred` from [4], which changes the byte sequence of each number

The first `0x60` bytes depend on the signature mode.

| Offset | Size | CMAC mode | Evidence |
|---|---|---|---|
| `0x00` | `0x10` | Encrypted data key | `documented` [2] |
| `0x10` | `0x10` | Encrypted CMAC key | `documented` [2] |
| `0x20` | `0x10` | CMAC of the header | `documented` [2] |
| `0x30` | `0x10` | CMAC of the header and the data | `documented` [2] |
| `0x40` | `0x20` | Not used | `documented` [2] |

| Offset | Size | ECDSA mode | Evidence |
|---|---|---|---|
| `0x00` | `0x10` | Encrypted data key | `documented` [2] |
| `0x10` | `0x28` | Signature of the header: `r`, then `s` | `documented` [2] |
| `0x38` | `0x28` | Signature of the header and the data: `r`, then `s` | `documented` [2] |

The remaining part is the same for the two modes.

| Offset | Size | Contents | Evidence |
|---|---|---|---|
| `0x60` | 4 | Mode. It must be 1 | `documented` [4] |
| `0x64` | 4 | Bit 0 selects ECDSA. If it is 0, KIRK uses CMAC | `documented` [4] |
| `0x68` | 4 | Bit 0 erases the input if the data signature is incorrect | `documented` [4] |
| `0x6C` | 4 | Unknown | `documented` [2] |
| `0x70` | 4 | Data size in bytes | `documented` [4] |
| `0x74` | 4 | Data offset: the number of bytes between the header and the data | `documented` [4] |
| `0x78` | `0x18` | Unknown. The signatures include these bytes | `documented` [2] |
| `0x90` | Data offset | Padding. The data signature includes these bytes | `documented` [4] |
| `0x90` + data offset | Data size | Encrypted data | `documented` [4] |

### Operation of command 1

KIRK does these steps in sequence. All steps are `documented` [4].

1. If KIRK is not enabled, the result is 1. This is a fatal error.
2. If the mode is not 1, the result is 2.
3. If the data size is 0, the result is `0x10`.
4. Get the fixed AES key for command 1.
5. Examine the header signature. If it is incorrect, the result is 3.
6. Examine the data signature. If it is incorrect, the result is 4.
7. Decrypt the data key with the fixed key.
8. Decrypt the data with the data key and write it to the destination. The result is 0.

The two signatures use these ranges of the input:

| Signature | Start | Size | Evidence |
|---|---|---|---|
| Header | `0x60` | `0x30` | `documented` [4] |
| Data | `0x60` | `0x30` + data offset + data size, rounded up to 16 bytes | `documented` [4] |

- All encryption is AES-128 in CBC mode, and the first IV is zero. `documented` [4]
- In CMAC mode, the data key and the CMAC key are one CBC sequence of 32 bytes. `documented` [4]
- In ECDSA mode, the hash is SHA-1. The curve and the public key are fixed. `documented` [4]
- KIRK writes only the number of bytes in the data size, without the header. `documented` [4]
- The source and the destination can be the same address. The boot ROM does this. `documented` [5]

Decrypt in blocks of 16 bytes, from the start to the end. If the addresses are the same, each write goes to data that KIRK read before. `inferred` from [4]

The user must supply the fixed AES key and the ECDSA public key in `firmware/keys.txt`. Without the ECDSA key, the emulator cannot examine an ECDSA signature. It then stops with a fault, and it never accepts the signature.

### Data layout of command 7

The input starts with a header of `0x14` bytes. All numbers are little-endian. The output has no header.

| Offset | Size | Contents | Evidence |
|---|---|---|---|
| `0x00` | 4 | Mode. It must be 5 | `documented` [4] |
| `0x04` | 8 | Command 7 does not use these bytes | `documented` [4] |
| `0x0C` | 1 | Key slot, from 0 to `0x7F` | `documented` [4] |
| `0x0D` | 1 | Bits 0 and 1 must be 0. They select the key type of commands 7, 8 and 9 | `documented` [4] |
| `0x0E` | 2 | Command 7 does not use these bytes | `documented` [4] |
| `0x10` | 4 | Data size in bytes | `documented` [4] |
| `0x14` | Data size | Encrypted data | `documented` [4] |

KIRK examines the header in this sequence. All steps are `documented` [4].

1. If the mode is not 5, the result is 2. If bits 0 and 1 of offset `0x0D` are not 0, the result is also 2.
2. If the data size is 0, the result is `0x10`.
3. If the key slot is `0x80` or more, the result is `0xF`.
4. Decrypt the data with the key of the slot, and write it to the destination. The result is 0.

The encryption is AES-128 in CBC mode, and the first IV is zero. `documented` [4]

### Data layout of command 4

Command 4 makes the input of command 7. It uses the [header of command 7](#data-layout-of-command-7), with the mode 4. KIRK examines the header in this sequence. All steps are `documented` [4].

1. If the mode is not 4, the result is 2. If bits 0 and 1 of offset `0x0D` are not 0, the result is also 2.
2. If there is no seed, the result is `0xC`.
3. If the data size is 0, the result is `0x10`.
4. If the key slot is `0x40` or more, the result is `0xE`. Only command 7 can use the slots `0x40` to `0x7F`.
5. Copy the header to the destination and change the mode to 5. Then encrypt the data with the key of the slot, and write it after the header. The result is 0.

The encryption is AES-128 in CBC mode, and the first IV is zero. If the last block is not complete, KIRK fills it with random numbers. `documented` [4]

The updater 1.51 uses command 4 on 1.50, with slot `0x0A`. `inferred` from our runs

### Data layout of commands 5 and 8

Command 5 encrypts data with the [key of the console](#key-of-the-console), and command 8 decrypts it. They use the header of [command 7](#data-layout-of-command-7) with these differences. All of them are `documented` [4].

- For command 5, the mode is 4. For command 8, it is 5.
- The key number at `0x0C` is `0x100`. With a different mode or key type, the result is 2.
- Command 5 needs a seed. Without one, the result is `0xC`.
- The output of command 5 has the header of the input, with the mode 5. Thus it is a correct input for command 8.
- The encryption is AES-128 in CBC mode, and the first IV is zero.

### Data layout of command 11

| Data | Offset | Size | Contents | Evidence |
|---|---|---|---|---|
| Input | `0x00` | 4 | Data size in bytes, little-endian | `documented` [4] |
| Input | `0x04` | Data size | The data | `documented` [4] |
| Output | `0x00` | 20 | The SHA-1 hash | `documented` [4] |

If the data size is 0, the result is `0x10`, and there is no output. `documented` [4]

### Data layout of command 15

The input and the output have the same layout of `0x1C` bytes.

| Offset | Size | Contents | Evidence |
|---|---|---|---|
| `0x00` | 8 | Counter, with the high byte first | `documented` [4] |
| `0x08` | 20 | Seed | `documented` [4] |

1. KIRK adds 1 to the counter.
2. It makes 32 random bytes and calculates their SHA-1 hash.
3. It combines the seed and the hash with XOR, and gives the value to the random number generator.
4. The generator runs one time. It also uses the counter, after an encryption with a key of the console.
5. The output is the new counter and the seed that is in the generator at that time.

All steps are `documented` [4]. The generator changes its seed when it runs. `inferred` from the self-test in [4] Thus the output seed is not only the XOR value of step 3. No source gives the algorithm of the generator.

### Data layout of command 17

This command examines an ECDSA signature. It has no output. The input has `0x64` bytes.

| Offset | Size | Contents | Evidence |
|---|---|---|---|
| `0x00` | `0x28` | The public point: x, then y | `documented` [2] |
| `0x28` | `0x14` | SHA-1 of the data | `documented` [2] |
| `0x3C` | `0x28` | Signature: `r`, then `s` | `documented` [2] |

- If the signature is correct, the result is 0. If not, it is 5. `documented` [2]
- The curve has the same `p` and `a` as the curve of command 1. The number `b`, the order and the base point are different. `documented` [2] These numbers are in the hardware, and the input does not contain them.

`boot2` of 6.61 uses it for the signature at `0x104` of a module of [type 9](../formats/psp-module.md#type-9). `inferred` from its code at `0x8860055C`

1. It copies the signature, and writes 0 to its place in the header.
2. It calculates a SHA-1 with command 11. The data starts at offset 4 of the module and goes to its end.
3. It sends command 17 with a public point from its own data. If the result is not 0, it refuses the module.

### Data layout of command 18

This command examines a certificate of the ID storage. It does not use ECDSA and has no public key. It has no output.

| Offset | Size | Contents | Evidence |
|---|---|---|---|
| `0x00` | `0xA8` | The certificate data | `documented` [4] |
| `0xA8` | `0x10` | CMAC of the certificate data | `documented` [4] |

The CMAC uses AES-128 and a key of this console. KIRK makes this key from three values in its hardware, which are different for each console. `documented` [4] If the CMAC is correct, the result is 0. If not, the result is 5. `documented` [4]

Thus a console accepts only a certificate that was made for it. `inferred` from [4] An emulator needs the three hardware values of that console, or the key that comes from them. These values identify the console, so do not commit them.

### Effects of command 18 in 1.50

All facts of this section are `inferred` from the modules of 1.50. Of the 125 modules in the updater, only three send the command. Each one reads the certificate from the ID storage, and reads the backup leaf if the first read fails.

| Module | Leaf, backup | Offset | Error after a result that is not 0 |
|---|---|---|---|
| `chkreg` | `0x100`, `0x120` | `0x38` | `0x80000108` |
| `memab` | `0x100`, `0x120` | `0xF0` | -262 |
| `openpsid` | `0x101`, `0x121`, and then `0x102`, `0x122` | `0x1D0`, and then 0 | `0xC0530001` |

The certificate of `openpsid` starts in the last 48 bytes of one leaf and continues in the next one.

- **`chkreg`** gives a code of the console from the certificate to `vshmain` and `update_plugin`, through `vshbridge`. After an error, it gives no code. It sends the command again at each call.
  - `vshmain` asks one time and keeps the code. After an error, it writes a message to the debug output and uses the code 4. It uses the code only as a parameter when it makes the settings (the registry) again. Thus the result can change the initial settings, but it does not stop the start sequence.
  - `update_plugin` uses the code minus 3, with a minimum of 0. We did not examine what it does after an error.
- **`memab`** has the functions for `pspnet_adhoc_auth`, so the result is important for ad hoc connections between consoles. We did not examine this module more.
- **`openpsid`** gives an ID of the console to programs. After an error, there is no ID. We do not know which games ask for it.

`chkreg` gives the error `0x80000025` if it cannot read a leaf and its backup. This can be the certificate or a leaf of the region table. The updaters 1.51 and 6.61 show this code with an invented ID storage that has no certificate. In the run with 6.61, the invented region table was there, so the read of the certificate failed. `inferred` from the code of `chkreg` 1.50, which has only these two causes for the error.

The result has no effect on the disc. `umdman` does not send a KIRK command, and the comparison of the regions in `chkreg` reads the leaves `0x102` to `0x106` without KIRK. See [UMD](umd.md#authentication).

### Result codes

| Code | Meaning | Evidence |
|---|---|---|
| `0x0` | No error | `documented` [4] |
| `0x1` | KIRK is not enabled | `documented` [4] |
| `0x2` | Incorrect mode in the header | `documented` [4] |
| `0x3` | Incorrect signature of the header | `documented` [4] |
| `0x4` | Incorrect signature of the data | `documented` [4] |
| `0x5` | Incorrect ECDSA data or certificate | `documented` [4] |
| `0x6` to `0xB` | Unknown. The KIRK ROM does not use them | `inferred` from [4] |
| `0xC` | The random number generator has no seed | `documented` [4] |
| `0xD` | Unknown command | `documented` [4] |
| `0xE` | Incorrect key slot for command 4 | `documented` [4] |
| `0xF` | Incorrect key slot for command 7 | `documented` [4] |
| `0x10` | The data size is zero | `documented` [4] |

### Timing

No source gives the time of a command. As a `guess`, a command that ends immediately is sufficient for the start sequence. Measure command 1 with one IPL block on a console to get the real time.

## Differences between models

- The third version of the boot ROM changes the mode word before it uses command 1. It also uses commands 7, 11 and 17 to examine the IPL. `documented` [5] We do not know which boot ROM version is in our PSP-1001.
- The KIRK ROM changes the keys of some slots with an internal value. `documented` [4]
  - It always changes the first word of the key. Bit 31 of the internal value only controls the inversion of the last word.
  - For command 7, the code does this for slots `0x28` to `0x2F` and `0x74` to `0x7B`. A comment in the same source gives `0x27` and `0x73` as the start.
  - For command 4, it changes the first word for slots `0x28` to `0x2F`, and it can invert the last word for slots `0x20` to `0x2F`.
  - We do not know the internal value of each model.

## What we do not emulate

- **The KIRK processor and its ROM.** We emulate KIRK at the protocol level. The registers, the memory contents and the result codes must be correct.
- **The self-test.** The CPU cannot start it with a command. `inferred` from [4]
- **Unknown registers and results.** Log them or stop. Do not invent a value.

## Emulation

The module is `crates/psp-core/src/kirk`. It has the commands 1, 4, 5, 7, 8, 11, 14, 15, 17 and 18.

- A write of 1 to the [error register](#error-register) clears all registers and the random numbers immediately, and the register always gives 0. This is a `guess`. Each other value is a fault.
- A command ends immediately. This is a `guess`. See [Timing](#timing). Thus the start register always gives 0. The IPL of 6.61 waits until bit 0 of it is 0. `inferred` from that IPL, part 2, at `0x040051A0`
- The status is 1 after each command, also after an error result. This is a `guess`. The KIRK ROM sets internal state 1 in the two cases, and [Phase 2](#phase-2) gives the limits of this.
- A write to the command end register does not change the status. The next start clears it. This is a `guess`. The write also stops the interrupt line. See [Interrupt](#interrupt).
- Command 1 has the two signature modes. ECDSA uses the key `kirk1-ecdsa` from `firmware/keys.txt`. When the emulator reads that file, it examines if the seven numbers agree with each other. The code can only examine a signature and cannot make one.
- Command 18 compares the CMAC with the optional key `kirk18` from `firmware/keys.txt`. Without this key, the result is 5, with a warning. The emulated console then has no value in its hardware, so no certificate is for it. With the option `--accept-certificates`, the result is always 0, with a warning, and the key has no effect. No console does this. In a test run of 1.50, the results 0 and 5 gave the same picture. See [Effects of command 18 in 1.50](#effects-of-command-18-in-150) for the other effects.
- Command 17 uses the curve `kirk17-curve` from `firmware/keys.txt`. Without this line, the command is a fault. A public point that is not on the curve gives the result 5. This is a `guess`. No option accepts an incorrect signature.
- Command 4 stops with a fault if the size is not a multiple of 16, because we do not know the random numbers of a console.
- Commands 5 and 8 stop with a fault for each mode, key number and size that is not correct, so that we see it. Hardware gives the result 2 for an incorrect mode.
- A fixed seed replaces the random hardware, so that each run gives the same result.
- **Random numbers.** Command 14 uses our own algorithm, because no source gives the real one. The first number is the SHA-1 hash of the output seed of command 15, and each next number is the hash of the last one. Thus equal runs get equal numbers. Do not use them for a real secret.
- The output seed of command 15 is only the XOR value. A console gives a different value. Firmware probably cannot find the difference, because the value is random. This is a `guess`.

### Key of the console

Each console has its own key for commands 5 and 8. `documented` [4] The emulated console is a console of its own, so it has its own key. This key is invented, and it is a `guess`. It is a readable text in `keys.rs`, and it is not from a real console. We do not calculate it from the [fuse ID](sysreg.md#fuse-id). Each use gives a warning.

A program cannot see this difference if it uses the two commands only as a pair. But a NAND dump of a real console with 2.00 or later does not start, because its modules have a [layer](../formats/psp-module.md#layer-of-the-console) with the key of that console.

## Open questions

- **How do the status bits agree with the internal states?** Send correct, incorrect and unknown commands on a console. Record the status after each one.
- **When does KIRK need phase 2?** The same test answers this.
- **Which value do the signature and version registers have?** Read them two times on a console: first with the bus clock on, then with it off.
- **What does a write of 1 to `0x1DE00008` clear?** Write known values to all registers, write 1, and read them. Count how long the register gives 1.
- **Does the write to `0x1DE00028` change the status?** Read the status before and after the write.
- **What is the algorithm of the random number generator?** Record many outputs of command 14 with known seeds.
- **What do `0x1DE00020` and `0x1DE00024` do?** Read them before and after a write, with different masks.
- **When does start register bit 0 become 0?** iplsdk waits for this, but the boot ROM does not. Read the register continuously during a command.
- **Does the IPL of 1.00 use ECDSA signatures?** The 55 IPL blocks in the 1.50 updater use CMAC. `inferred` from the 1.50 updater. The 1.00 updater has no IPL. Examine offset `0x64` of each IPL block in a NAND dump of 1.00. This word is not encrypted, so no key is necessary.
- **Which other commands do 1.00 and 1.50 use?** Log them in the emulator. See [Commands for the start sequence](#commands-for-the-start-sequence).

### Where the sources disagree

| Subject | First value | Second value |
|---|---|---|
| Signature register | PSPTEK: the text `KIRK` [1] | The author of PSPTEK read `0x00000001` on a PSP-1001 [1] |
| Version register | PSPTEK: the text `0010` [1] | The same author read `0x00000001` [1] |
| `0x1DE00020` | uOFW: a mask that the driver writes [3] | iplsdk: a mask that the driver reads. It combines it with the status [8] |
| `0x1DE00028` | PSPTEK: a register that contains the previous status [1] | uOFW: the write completes the command [5] |
| Command 1 without a seed | KIRK ROM: permitted [4] | libkirk: result `0xC` [2] |
| Bit 0 of offset `0x64` | KIRK ROM: examines only this bit [4] | libkirk: compares the full first byte with 1 [2] |
| Size of the ECDSA data hash | KIRK ROM: uses the data size and offset [4] | libkirk: uses the size of the input buffer [2] |
| Result `0xE` | KIRK ROM: incorrect slot for encryption [4] | libkirk and the uOFW header: incorrect seed code [2] [9] |
| Result `0xF` | KIRK ROM: incorrect slot for decryption [4] | libkirk and the uOFW header: incorrect size [2] [9] |

For the behavior of a command, prefer the KIRK ROM, because it comes from the hardware. libkirk is a different implementation.

## Sources

Some of these files contain keys. Do not copy keys from them.

1. [PSPTEK](https://uofw.github.io/upspd/docs/hardware/PSPTEK.htm), "PSP KIRK Crypto Controller" and "PSP Interrupt Management Controller"
2. PPSSPP, [`ext/libkirk`](https://github.com/hrydgard/ppsspp/tree/96a3b9134c58dc2760afe3b9f7fe12bd8efe0580/ext/libkirk)
3. uOFW, [`src/kd/memlmd/memlmd_02.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/memlmd/memlmd_02.c)
4. uOFW, [`src/kirk/kirk-rom.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kirk/kirk-rom.c), a description of the KIRK ROM
5. uOFW, `src/preipl/payload.S`. The author of our boot ROM must not open it.
6. uOFW, [`src/kd/mesg_led/mesg_led.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/mesg_led/mesg_led.c)
7. uOFW, [`src/kd/chkreg/chkreg.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/kd/chkreg/chkreg.c)
8. iplsdk, [`src/kirk/kirk.c`](https://github.com/DaveeFTW/iplsdk/blob/ca02f07c4e068fff84d3336d63d2db7b220e4bd5/src/kirk/kirk.c)
9. uOFW, [`include/crypto/kirk.h`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/include/crypto/kirk.h)
