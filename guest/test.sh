#!/bin/sh
# Builds our own programs for the PSP and examines their form. It needs the PSP toolchain.
set -eu
cd "$(dirname "$0")"
export PSPDEV="${PSPDEV:-$HOME/pspdev}"
if [ -x "$PSPDEV/bin/psp-gcc" ]; then
    for program in colors tones; do
        make -s -C "$program" stick >/dev/null
    done
    for program in suite/module suite/threads suite/files-stick suite/files-disc \
            suite/graphics suite/memory suite/sound suite/save-data suite/clock suite/exit suite/sleep \
            suite/vfpu suite/display suite/buttons suite/shading suite/vertices suite/texels \
            suite/dialogs suite/buffers suite/sound-synthesis; do
        make -s -C "$program" stick iso >/dev/null
    done
    python3 -I check_stick.py
else
    echo "guest programs: SKIPPED, $PSPDEV/bin/psp-gcc is absent"
fi
