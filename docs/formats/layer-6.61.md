# Files of 6.61 with the layer of the console

These 73 files of `flash0` have the [layer of the console](psp-module.md#layer-of-the-console) on a PSP-1000 with firmware 6.61. The page has only their paths.

`tools/nand_image.py` reads the block below for 6.61. Thus the key of the list `kd/pspbtcnf.bin` is not necessary to make an image. For all other versions, the tool reads the lists of the firmware. If you change the block, you change the image.

The updater of 6.61 has no layer on its files, so the tool must know where to put it.

## Paths

```text
kd/amctrl.prx
kd/ata.prx
kd/audio.prx
kd/avcodec.prx
kd/chkreg.prx
kd/chnnlsv.prx
kd/clockgen.prx
kd/codec_01g.prx
kd/codepage.prx
kd/ctrl.prx
kd/display_01g.prx
kd/dmacman.prx
kd/exceptionman.prx
kd/fatms.prx
kd/ge.prx
kd/hpremote_01g.prx
kd/idstorage.prx
kd/impose_01g.prx
kd/init.prx
kd/interruptman.prx
kd/iofilemgr.prx
kd/iofilemgr_dnas.prx
kd/isofs.prx
kd/led.prx
kd/lfatfs.prx
kd/libatrac3plus.prx
kd/loadcore.prx
kd/loadexec_01g.prx
kd/lowio.prx
kd/me_wrapper.prx
kd/mediaman.prx
kd/mediasync.prx
kd/memlmd_01g.prx
kd/mesg_led_01g.prx
kd/mgr.prx
kd/mlnbridge.prx
kd/mlnbridge_msapp.prx
kd/modulemgr.prx
kd/msaudio.prx
kd/msstor.prx
kd/np9660.prx
kd/npdrm.prx
kd/openpsid.prx
kd/popsman.prx
kd/power_01g.prx
kd/pspbtcnf.bin
kd/registry.prx
kd/rtc.prx
kd/semawm.prx
kd/syscon.prx
kd/sysmem.prx
kd/systimer.prx
kd/threadman.prx
kd/umd9660.prx
kd/umdman.prx
kd/usb.prx
kd/usersystemlib.prx
kd/utility.prx
kd/vaudio.prx
kd/vshbridge.prx
kd/vshbridge_msapp.prx
kd/wlan.prx
kd/wlanfirm_01g.prx
vsh/module/common_gui.prx
vsh/module/common_util.prx
vsh/module/libfont_hv.prx
vsh/module/libpspvmc.prx
vsh/module/mcore.prx
vsh/module/mlnapp_proxy.prx
vsh/module/mlncmn.prx
vsh/module/paf.prx
vsh/module/pafmini.prx
vsh/module/vshmain.prx
```

## Evidence

- The [binary list](psp-module.md#binary-list) `kd/pspbtcnf.bin` in the archive of the updater 6.61 marks 72 different files. The list itself also has the layer. `inferred` from this list and from `boot2` of 6.61
- 6.61 with ARK-4 starts with the layer on these 73 files. `inferred` from a [run in the emulator](../hardware/cfw-start.md#trial-with-the-files-of-661)
- We did not compare the paths with the flash memory of a console. A dump of a PSP-1000 with 6.61 can give the answer: decrypt each module with the key of that console, and see which ones are correct.

This page has no contents, sizes or hashes of the files.

## Sources

1. The archive in the official updater of 6.61, and its list `kd/pspbtcnf.bin`: the paths. We examined them with `tools/psar.py` and `tools/console_layer.py`
2. `boot2` of 6.61: the layer on the list
