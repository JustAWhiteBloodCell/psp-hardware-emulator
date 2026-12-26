#!/bin/sh
# Tests our own IPL. The first argument is the emulator. See docs/own-ipl.md#tests
set -eu
program=$(readlink -f "$1")
cd "$(dirname "$0")"
make -s host
python3 -I tests/test_memory.py
python3 -I tests/test_flash.py
python3 -I tests/test_syscon.py
python3 -I tests/test_power.py
python3 -I tests/test_wake.py
python3 -I tests/test_pll.py
export PSP_PREFIX="${PSP_PREFIX:-$HOME/pspdev/bin/psp-}"
if command -v "${PSP_PREFIX}gcc" >/dev/null; then
    make -s
    python3 -I tests/run.py "$program"
else
    echo "own IPL: SKIPPED, ${PSP_PREFIX}gcc is absent"
fi
