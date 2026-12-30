# Boot sequence

We did not verify these facts on our console yet.

## Sequence

1. The CPU starts at `0xBFC00000`, in the 4 KiB boot ROM. `documented` [1]
2. The boot ROM copies its second stage to the scratchpad at `0x80010000` and runs it. `documented` [1]
3. GPIO pin 4 selects the source. Low selects the NAND. High selects the Memory Stick, for service mode. `documented` [2]
4. The boot ROM finds the IPL, decrypts each block with KIRK and copies it to its load address. [boot-rom.md](boot-rom.md) gives all details of our version, and [boot-rom-psp-1001.md](boot-rom-psp-1001.md) tells what a real one does.
5. The boot ROM jumps to the entry point. In the 2.60 IPL, this is `0x040F0000`. `documented` [3]

[ipl-1.50.md](ipl-1.50.md) lists the hardware that the 1.50 IPL uses after that.

This diagram shows which program starts the next one for 1.50. The page [What the IPL leaves for the kernel](ipl-handover.md#sequence) has the evidence for the steps after the IPL.

```mermaid
flowchart TD
    rom["Boot ROM at 0xBFC00000"] --> second["Second stage in the scratchpad"]
    second --> pin{"GPIO pin 4"}
    pin -- low --> nand["IPL blocks from the NAND"]
    pin -- high --> stick["IPL blocks from the Memory Stick"]
    nand --> kirk["KIRK decrypts each block"]
    stick --> kirk
    kirk --> ipl["IPL"]
    ipl -- "calls, and gets control back" --> sysmem["sysmem"]
    ipl -- "jumps" --> loadcore["loadcore"]
    loadcore -- "starts the other modules, then" --> init["init"]
```

## Why the boot ROM is important

It is a mask ROM in the CPU, so no updater contains it. We recreate its behavior. But some firmware also uses its exact bytes.

**The 2.60 IPL uses 640 bytes of the boot ROM, from `0xBFC00040`, to decrypt its own second stage.** `documented` [3] A recreated boot ROM has different bytes, so this IPL cannot start with it.

- Firmware before 2.60: a recreated boot ROM is probably sufficient. This is `inferred` from [4], which says that Sony started to use the bytes in 2.60. Decrypt the 1.00 and 1.50 IPLs to make sure.
- Firmware from 2.60: a dump of the real boot ROM is necessary. `documented` [4] We examined two later versions. The IPL of 2.71 uses the same 640 bytes, and the IPL of 6.61 uses all 4096 bytes. `inferred` from these IPLs. In the two versions, the CPU calculates a hash, and the results are different. See [Hash of the boot ROM](cfw-start.md#hash-of-the-boot-rom)
- Do not patch the IPL to prevent this problem. The firmware must stay unchanged.

A software reset removes the boot ROM from the memory map. The SRAM at `0xBFD00000` then shows at the reset vector. The address `0xBFD00000` is then not valid. `documented` [4] The 1.50 IPL does this reset at its start.

## Open questions

- **A real dump of the PSP-1001 boot ROM is an open item.** Firmware from 2.60 is not complete before it passes with the dump. The owner plans no dump for the other models.
- Can the console of the owner dump its boot ROM? [Dump of the boot ROM](boot-rom-dump.md) compares the methods.
- Is our 1.00 updater the same firmware that consoles had from the factory? Its title is `APP00(balloon)` and its disc ID is `ABCD-00000`, so it does not look like a public release. A NAND dump from a console with 1.00 can answer this.
- Which KIRK keys and formats does each updater version use?

## Sources

1. uOFW, [`src/preipl/loader.S`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/preipl/loader.S)
2. uOFW, [`src/preipl/payload.S`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/preipl/payload.S)
3. uOFW, [`src/ipl/ipl.c`](https://github.com/uofw/uofw/blob/f7b0623168842f02cddbdbf9437ac0c2380c51c8/src/ipl/ipl.c#L16-L58)
4. moonlight, [custom IPL sample](https://forums.ps2dev.org/viewtopic.php?t=8850), 2007
