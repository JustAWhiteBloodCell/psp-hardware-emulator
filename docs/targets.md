# Firmware targets

The firmware suite uses these six versions, in this sequence. Other versions are optional. Do not add special code for a version.

| Version | Reason | SHA-256 of our updater |
|---|---|---|
| 1.50 | The first target. Its updater contains the IPL | `8c1510e901c0891cc761c546967540f7fd4a148144583e852fa9da218e505801` |
| 1.00 | It is not a public release. Its updater has no IPL, so it needs a NAND dump | `1e1741559f867d102ccc8730520f917a1e0e0d7f197f5a7158af89170a9e6eec` |
| 1.00 | The first target. It is not a public release. Its programs have log messages, but no symbol tables and no debug sections. Its updater has no IPL | `1e1741559f867d102ccc8730520f917a1e0e0d7f197f5a7158af89170a9e6eec` |
| 1.50 | The first version after 1.00 that we have | `8c1510e901c0891cc761c546967540f7fd4a148144583e852fa9da218e505801` |
| 2.71 | The last target before 3.x | `ff9e9ad487de79e0827e21f91d6f7deac2f648ffdc5476b2572c9092657876ee` |
| 3.52 | The target for 3.x | `8cebe7978607e68300d1a42e63c80bde5c013da775f5d27f6b733de01185c8c6` |
| 5.50 | The target for 5.x | `be3147e9b413099f952552a2610b67cc387a069492255ece01857d2410130094` |
| 6.61 | The latest version | `dc23a6dabdaed40bbfaad811d1f170346b911ba9750478fe5928d9f10c94f552` |

We calculated these hashes from our own files. We did not compare them with an official list.

The modules of 1.00 and 1.50 have no symbol tables and no debug sections. The updater program of 1.00 has log messages.

## Boot ROM

Firmware from 2.60 needs the exact bytes of the real boot ROM. Thus a dump is probably necessary for 2.71, 3.52, 5.50 and 6.61. See [hardware/boot.md](hardware/boot.md#why-the-boot-rom-is-important).

## Open questions

- Which IPLs use the boot ROM as key material? Decrypt the first stage of each IPL to answer this.
