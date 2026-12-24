#!/bin/sh
# Compiles the shaders, or finds a SPIR-V file that does not agree with its source.
# The check compares hashes, so it does not need glslc.
# A .glsl file is a part that a shader includes. It has no result.
# Usage: tools/shaders.sh build|check [FOLDER]
set -eu
here=$(cd "$(dirname "$0")" && pwd)
command=${1:-}
cd "${2:-$here/../crates/psp/shaders}"

sources() { find . -name '*.vert' -o -name '*.frag' -o -name '*.comp' | LC_ALL=C sort; }
parts() { find . -name '*.glsl' | LC_ALL=C sort; }
hashes() {
    sources | while IFS= read -r source; do sha256sum "$source" "$source.spv"; done
    parts | while IFS= read -r part; do sha256sum "$part"; done
}

case $command in
    build)
        sources | while IFS= read -r source; do
            glslc -O -o "$source.spv" "$source"
        done
        hashes >SHA256SUMS
        ;;
    check)
        [ -n "$(sources)" ] || { echo "shaders: no sources in $PWD" >&2; exit 1; }
        if [ "$(hashes 2>/dev/null)" != "$(cat SHA256SUMS 2>/dev/null)" ]; then
            echo "shaders: a result does not agree with its source. Run tools/shaders.sh build" >&2
            exit 1
        fi
        echo "shaders: ok"
        ;;
    *)
        echo "usage: tools/shaders.sh build|check [FOLDER]" >&2
        exit 2
        ;;
esac
