# Boot sequence

We did not verify these facts on our console yet.

## Sequence

1. The CPU starts at `0xBFC00000`, in the 4 KiB boot ROM. `documented` [1]
2. The boot ROM copies its second stage to the scratchpad at `0x80010000` and runs it. `documented` [1]
3. GPIO pin 4 selects the source. Low selects the NAND. High selects the Memory Stick, for service mode. `documented` [2]
4. The boot ROM reads the NAND from page 128, in steps of 32 pages. It looks for the ID `0x6DC64A38` in the spare data. That page is a table of 16-bit block numbers. `documented` [2]
5. The boot ROM reads each 4 KiB block of the IPL to `0xBFD00000`. KIRK command 1 decrypts the block in the same location. `documented` [2]
6. A decrypted block starts with four words. They are the load address, the size, the entry point and a checksum. Only the last block has an entry point that is not zero. The checksum is the sum of the data words in the previous block. `documented` [2]
7. The boot ROM jumps to the entry point. In the 2.60 IPL, this is `0x040F0000`. `documented` [3]

## Why the boot ROM is important

It is a mask ROM in the CPU, so no updater contains it. We recreate its behavior. But some firmware also uses its exact bytes.

**The 2.60 IPL uses 640 bytes of the boot ROM, from `0xBFC00040`, to decrypt its own second stage.** `documented` [3] A recreated boot ROM has different bytes, so this IPL cannot start with it.

- Firmware before 2.60, with version 1.00: a recreated boot ROM is probably sufficient. This is a `guess` until we read those IPLs.
- Firmware 2.60: a dump of the real boot ROM is necessary. We do not know which other versions do the same.
- Do not patch the IPL to prevent this problem. The firmware must stay unchanged.

A software reset removes the boot ROM from the memory map. The SRAM at `0xBFD00000` then shows at the reset vector. This is `inferred` from the 2.60 IPL, which writes a jump there and resets the CPU [3].

## Open questions

- Can the console of the owner dump its boot ROM? Which tool can do this?
- Is our 1.00 updater the same firmware that consoles had from the factory? Its title is `APP00(balloon)` and its disc ID is `ABCD-00000`, so it does not look like a public release. A NAND dump from a console with 1.00 can answer this.
- Which KIRK keys and formats does each updater version use?

## Sources

1. uOFW, [`src/preipl/loader.S`](https://github.com/uofw/uofw/blob/master/src/preipl/loader.S)
2. uOFW, [`src/preipl/payload.S`](https://github.com/uofw/uofw/blob/master/src/preipl/payload.S)
3. uOFW, [`src/ipl/ipl.c`](https://github.com/uofw/uofw/blob/master/src/ipl/ipl.c)
