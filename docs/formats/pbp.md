# PBP package

A PBP file is a container with eight sections. Sony updaters and homebrew programs use it. The container has no encryption and no checksum, but its sections can be encrypted.

## Layout

All values are little-endian and 32 bits long. The layout agrees with the 56 updaters that we examined.

| Offset | Contents |
|---|---|
| `0x00` | The magic value: a zero byte, then `PBP` |
| `0x04` | Version. It is `0x10000` in all of them |
| `0x08` | Eight offsets, one for each section |
| `0x28` | The first section |

The sections follow each other with no gaps. A section ends where the next one starts. The last section ends at the end of the file. A section with no data has the same offset as the next one.

| Number | Name | Contents |
|---|---|---|
| 0 | `PARAM.SFO` | Title, version and other parameters |
| 1 | `ICON0.PNG` | Icon |
| 2 | `ICON1.PMF` | Icon with movement |
| 3 | `PIC0.PNG` | Information picture |
| 4 | `PIC1.PNG` | Background picture |
| 5 | `SND0.AT3` | Background sound |
| 6 | `DATA.PSP` | The program. It is encrypted in updaters |
| 7 | `DATA.PSAR` | Archive. In updaters, it contains the firmware and is encrypted |

## Limits

The file does not contain its own length. Thus a tool cannot find a truncated last section. Compare the SHA-256 to be sure.

## Tool

| Command | Function |
|---|---|
| `python3 -I tools/pbp.py list FILE` | Shows the sections |
| `python3 -I tools/pbp.py extract FILE FOLDER` | Writes the sections to a new folder |
| `python3 -I tools/pbp.py build FOLDER FILE` | Makes a new package from that folder |
| `python3 -I tools/pbp.py verify FILE...` | Examines the structure and shows the SHA-256 |

To change a package, extract it, replace a file and build it. The tool does not write over existing files.

Extract Sony files only into `firmware/`, because Git ignores that folder. Use changed packages for experiments only. The firmware suite uses the original files.

## Sources

The section names and their sequence agree with PPSSPP, [Core/ELF/PBPReader.h](https://github.com/hrydgard/ppsspp/blob/29f0a23d470b160606fe0c25f0f663baa3b8d226/Core/ELF/PBPReader.h#L27-L42). For 1.00, we also examined the file type of each PNG and sound section.
