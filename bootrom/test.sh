#!/bin/sh
# Tests the recreated boot ROM. It builds the image only if psp-gcc is present.
set -eu
cd "$(dirname "$0")"
export PSP_PREFIX="${PSP_PREFIX:-$HOME/pspdev/bin/psp-}"
make -s test-host
if command -v "${PSP_PREFIX}gcc" >/dev/null; then
    make -s test-image
else
    echo "bootrom image: SKIPPED, ${PSP_PREFIX}gcc is absent"
fi
