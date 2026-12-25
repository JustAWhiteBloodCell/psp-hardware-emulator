#!/bin/sh
# Refuse firmware, dumps, games, key files and merge conflicts in git. Checks the index, so it sees
# exactly what a commit would contain, including files forced past .gitignore.
set -eu
cd "$(git rev-parse --show-toplevel)"
list=$(mktemp)
trap 'rm -f "$list"' EXIT
git -c core.quotePath=false ls-files --cached >"$list"

bad=0
refuse() { echo "guard: $1: $2" >&2; bad=1; }

while IFS= read -r f; do
    lower=$(printf %s "$f" | tr '[:upper:]' '[:lower:]')
    case $lower in
        firmware/readme.md) ;;
        firmware/*) refuse "$f" "firmware/ is for local files only"; continue ;;
        *.pbp | *.prx | *.psar) refuse "$f" "firmware file type"; continue ;;
        *.iso | *.cso | *.chd) refuse "$f" "disc image"; continue ;;
        *.img) refuse "$f" "Memory Stick image"; continue ;;
        */keys.txt | keys.txt) refuse "$f" "key file"; continue ;;
    esac
    # NUL, ~ and P are kept by name: PBP "\0PBP", modules "~PSP", archives "PSAR".
    # Our own files are "PSPNANDC", "PSPCLOCK", "PSPMSCHG" and "PSPSTATE".
    # Disc images keep the start of "CISO" and "MComprHD". An ISO is over the size limit.
    magic=$(git cat-file blob ":$f" 2>/dev/null | od -An -tx1 -N4 | tr -d ' \n')
    case $magic in
        00504250) refuse "$f" "PBP package" ;;
        7e505350) refuse "$f" "encrypted PSP module" ;;
        50534152) refuse "$f" "PSAR archive" ;;
        5053504e) refuse "$f" "NAND changes" ;;
        50535043) refuse "$f" "syscon state" ;;
        5053504d) refuse "$f" "Memory Stick changes" ;;
        50535053) refuse "$f" "saved state" ;;
        4349534f | 4d436f6d) refuse "$f" "compressed disc image" ;;
    esac
    # An MBR and a boot sector have these bytes at the end of their first sector.
    mark=$(git cat-file blob ":$f" 2>/dev/null | od -An -tx1 -j510 -N2 2>/dev/null | tr -d ' \n')
    [ "$mark" != 55aa ] || refuse "$f" "image with a boot sector"
    size=$(git cat-file -s ":$f" 2>/dev/null || echo 0)
    [ "$size" -le 4194304 ] || refuse "$f" "over 4 MiB, possible dump"
done <"$list"

# A line of only "=" is not an error, because it can be a title in Markdown.
git -c core.quotePath=false grep --cached -lIE '^(<{7}|>{7}) ' >"$list" || [ $? -eq 1 ]
while IFS= read -r f; do
    refuse "$f" "marker of a merge conflict"
done <"$list"

[ "$bad" -eq 0 ] && echo "guard: ok"
exit "$bad"
