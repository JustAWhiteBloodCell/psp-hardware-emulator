#!/bin/sh
# Tests the dump of the boot ROM. The first argument is the emulator. See docs/rom-dump.md#tests
set -eu
program=$(readlink -f "$1")
cd "$(dirname "$0")"
make -s host
python3 -I tests/test_dump.py
export PSP_PREFIX="${PSP_PREFIX:-$HOME/pspdev/bin/psp-}"
if command -v "${PSP_PREFIX}gcc" >/dev/null; then
    make -s
    version=$("${PSP_PREFIX}gcc" -dumpfullversion)
    # A different compiler gives a different file, and that is not an error.
    if [ "$version" = 15.2.0 ] && ! cmp build/ipl.bin ipl.bin; then
        echo "ROM dump: ipl.bin does not agree with its source. Copy build/ipl.bin to it" >&2
        exit 1
    fi
    make -s -C ../../bootrom build/bootrom.bin
    python3 -I tests/run.py "$program"
else
    echo "ROM dump: SKIPPED, ${PSP_PREFIX}gcc is absent"
fi
