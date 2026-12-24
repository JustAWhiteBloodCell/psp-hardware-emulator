# Your firmware files

Git ignores all files in this folder, but not this one. You do not need them for usual development. Put them in the main folder only. All worktrees read them from there.

| Path | Contents | Use |
|---|---|---|
| `updaters/*.PBP` | Sony updater `EBOOT.PBP` files, with names of your choice | Firmware suite |
| `keys.txt` | KIRK keys. The format is not decided | Decrypts updaters and IPLs |
| `bootrom.bin` | A 4096-byte dump of the boot ROM | Optional. The 2.60 IPL needs it |
| `nand/*.bin` | A NAND dump with spare data. For a PSP-1000 this is 34,603,008 bytes | Optional |

A NAND dump contains data that identifies your console. Do not share it.

To list the files that the suite can use, run this command:

```bash
python3 -I tools/fw_inventory.py
```
