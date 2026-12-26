# Syscon state

This file keeps the data that [syscon](../hardware/syscon.md) of a real console keeps while the console is off: the clock, the alarm and the 32 bytes of the scratchpad. The format is our own. The code is `crates/psp/src/syscon_state.rs`, and `KeptState` in `psp-core`. `KeptState` uses the functions of the [saved state](saved-state.md#values) for its values.

**Do not commit the file.** It has the date that the user set. Put it in `firmware/nand/`, for example as `NAME.syscon`. Git ignores this folder, and `tools/guard.sh` finds the file by its first bytes.

## Use

```bash
cargo run --profile fast -p psp -- --boot BOOT_ROM firmware/nand/NAME.bin firmware/keys.txt STEPS --nand-changes firmware/nand/NAME.changes --syscon-state firmware/nand/NAME.syscon
```

- **Start.** If the file exists, the clock continues from the time in the file, which is usually the end of the last run. If it does not exist, the clock is 0 and the console has no date.
- **End.** The program writes the file at the same times as the [NAND changes](nand-changes.md#use).
- **Without the option**, the clock is 0 at each start, and its value is lost at the end.
- **Use the two files together.** The NAND has the settings, and this file has the date. If only one of them continues, the firmware can ask for the date again.
- **Equal runs stay equal.** The clock moves only with the CPU cycles of the emulator. Two runs with a copy of the same file give the same result. Only the time of the host in the new files is different.
- **`--add-closed-time`** adds the time of the host that passed after the write of the file, as on a real console that is off. Then two runs are not equal. If the time of the host went back, the program adds nothing and gives a warning.

## What the file does not have

The [battery parameter](../hardware/syscon.md#battery-parameter) and the reason of the start are not in the file, because the file is for a console that starts again from its boot ROM with an empty main RAM. The 1.50 IPL writes the parameter at each such start, before a program reads it. `inferred` from our run We did not examine this for the other versions. If a program reads the parameter first, it gets 0.

A run that ends during a [sleep](../design.md#sleep) thus continues with a cold start. Use a [saved state](../design.md#saved-states) to continue the sleep itself.

## Layout

All numbers are little-endian.

| Offset | Size | Contents |
|---|---|---|
| `0x00` | 8 | The magic value `PSPCLOCK` |
| `0x08` | 4 | The version of the format: 1 |
| `0x0C` | 4 | The [clock](../hardware/syscon.md#clock-and-alarm) in half seconds |
| `0x10` | 4 | The part of the present half second, in cycles of 222 MHz. It is less than 111,000,000 |
| `0x14` | 4 | The alarm, or `0xFFFFFFFF` if it is off |
| `0x18` | 32 | The [scratchpad](../hardware/syscon.md#scratchpad) |
| `0x38` | 8 | The time of the host at the write of the file, in microseconds after 1 January 1970 UTC. Only `--add-closed-time` uses it |
| `0x40` | 20 | The SHA-1 of all bytes before it |

## Errors

The run does not start if the file is damaged or has a different version. If the time of the host is before 1970 at the end, the program gives an error and does not write the file. A failure during the write keeps the old file, as for the [NAND changes](nand-changes.md#errors).

## Sources

The format is our own. All facts about it come from our code, `crates/psp/src/syscon_state.rs` and `KeptState` in `psp-core`. The fact about the battery parameter comes from a run of the firmware 1.50 in the emulator. The sources for the functions of syscon are on its [page](../hardware/syscon.md#sources).
