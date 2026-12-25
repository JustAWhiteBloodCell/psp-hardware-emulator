#!/bin/sh
# Builds our own programs for the PSP and examines their form. It needs the PSP toolchain.
set -eu
cd "$(dirname "$0")"
export PSPDEV="${PSPDEV:-$HOME/pspdev}"
if [ -x "$PSPDEV/bin/psp-gcc" ]; then
    make -s -C colors stick >/dev/null
    python3 -I colors/check_stick.py
else
    echo "guest programs: SKIPPED, $PSPDEV/bin/psp-gcc is absent"
fi
