#!/bin/sh
# Tests for the scripts in this folder, using made-up files in a temp folder.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
tmp=$(mktemp -d)
failed=0 complete=0
finish() {
    rm -rf "$tmp"
    [ "$complete" -eq 1 ] || { echo "FAIL the tests stopped early" >&2; exit 1; }
}
trap finish EXIT
# A commit hook sets these; they would point the scratch repo at the real one.
unset GIT_DIR GIT_INDEX_FILE GIT_WORK_TREE GIT_PREFIX

expect() { # expected-exit description command...
    want=$1 what=$2
    shift 2
    got=0
    "$@" >"$tmp/out" 2>&1 || got=$?
    if [ "$got" -ne "$want" ]; then
        echo "FAIL $what: exit $got, wanted $want" >&2
        cat "$tmp/out" >&2
        failed=1
        return 0
    fi
    echo "ok   $what"
}

fw=$tmp/fw
mkdir -p "$fw/updaters" "$fw/nand"
inventory() { python3 -I "$here/fw_inventory.py" "$fw"; }
expect 2 "inventory: empty folder is not a pass" inventory
python3 -I - "$fw/updaters/a.PBP" <<'PY'
import struct, sys
sfo = struct.pack("<4s4I", b"\0PSF", 0x101, 36, 48, 1) + struct.pack("<HHIII", 0, 0x204, 5, 8, 0)
sfo += b"UPDATER_VER\0" + b"9.99\0\0\0\0"
end = 40 + len(sfo)
open(sys.argv[1], "wb").write(b"\0PBP" + struct.pack("<9I", 0x10000, 40, *[end] * 7) + sfo + b"PSAR" + bytes(16))
PY
expect 0 "inventory: valid updater" inventory
cp "$tmp/out" "$tmp/seen"
expect 0 "inventory: reads the version" grep -q "firmware '9.99'" "$tmp/seen"
head -c 60 "$fw/updaters/a.PBP" >"$fw/updaters/b.PBP"
expect 1 "inventory: truncated updater" inventory

cd "$tmp"
git init -q -b work repo
cd repo
echo hi >ok.txt
git add ok.txt
expect 0 "guard: clean tree" "$here/guard.sh"
cp "$fw/updaters/a.PBP" "innocent name.dat"
git add .
expect 1 "guard: renamed PBP" "$here/guard.sh"
git rm -q -f "innocent name.dat"
for name in game.iso GAME.ISO game.cso game.chd; do
    echo x >"$name"
    git add -f "$name"
    expect 1 "guard: disc image $name" "$here/guard.sh"
    git rm -q -f "$name"
    expect 0 "gitignore: ignores $name" git -C "$here" check-ignore -q "$name"
done
for magic in CISO MComprHD; do
    printf %s "$magic" >"innocent name.dat"
    git add "innocent name.dat"
    expect 1 "guard: renamed $magic disc image" "$here/guard.sh"
    git rm -q -f "innocent name.dat"
done
printf PSPNANDC >"innocent name.dat"
git add "innocent name.dat"
expect 1 "guard: renamed NAND changes" "$here/guard.sh"
git rm -q -f "innocent name.dat"
expect 0 "gitignore: ignores NAND changes" git -C "$here/.." check-ignore -q firmware/nand/test.changes
printf PSPCLOCK >"innocent name.dat"
git add "innocent name.dat"
expect 1 "guard: renamed syscon state" "$here/guard.sh"
git rm -q -f "innocent name.dat"
expect 0 "gitignore: ignores the syscon state" git -C "$here/.." check-ignore -q firmware/nand/test.syscon
printf PSPMSCHG >"innocent name.dat"
git add "innocent name.dat"
expect 1 "guard: renamed Memory Stick changes" "$here/guard.sh"
git rm -q -f "innocent name.dat"
expect 0 "gitignore: ignores Memory Stick changes" git -C "$here" check-ignore -q stick.changes
for name in stick.img STICK.IMG; do
    echo x >"$name"
    git add -f "$name"
    expect 1 "guard: Memory Stick image $name" "$here/guard.sh"
    git rm -q -f "$name"
    expect 0 "gitignore: ignores $name" git -C "$here" check-ignore -q "$name"
done
{ head -c 510 /dev/zero; printf '\125\252'; head -c 512 /dev/zero; } >"innocent name.dat"
git add "innocent name.dat"
expect 1 "guard: renamed Memory Stick image" "$here/guard.sh"
git rm -q -f "innocent name.dat"
printf PSPSTATE >"innocent name.dat"
git add "innocent name.dat"
expect 1 "guard: renamed saved state" "$here/guard.sh"
git rm -q -f "innocent name.dat"
expect 0 "gitignore: ignores saved states" git -C "$here/.." check-ignore -q crates/test.state
for mark in '<<<<<<<' '>>>>>>>'; do
    printf 'one\n%s HEAD\ntwo\n' "$mark" >"a page.md"
    git add "a page.md"
    expect 1 "guard: the conflict marker $mark" "$here/guard.sh"
done
printf 'Title\n=======\n<<<<<<<<< nine\ntext >>>>>>> text\n' >"a page.md"
git add "a page.md"
expect 0 "guard: text that is almost a conflict marker" "$here/guard.sh"
git rm -q -f "a page.md"
mkdir firmware
echo x >firmware/keys.txt
git add -f firmware/keys.txt
expect 1 "guard: forced key file" "$here/guard.sh"
mkdir tools
cp "$here/guard.sh" tools/
git config core.hooksPath "$here/../.githooks"
commit() { git -c user.name=t -c user.email=t@example.invalid commit -qm "Add a test file"; }
expect 1 "hook: blocks the commit" commit
git rm -q --cached firmware/keys.txt
expect 0 "hook: allows a clean commit" commit

# commit rules
echo more >>ok.txt
git add ok.txt
git checkout -q -b main
echo more >>ok.txt
git add ok.txt
expect 1 "hook: blocks a direct commit on main" commit
git reset -q --hard

# worktrees
wt=$tmp/repo.worktrees
cp "$here/wt.sh" "$here/fw_inventory.py" tools/
printf '/firmware/*\n!/firmware/README.md\n' >.gitignore
git add . && git -c core.hooksPath=/dev/null -c user.name=t -c user.email=t@example.invalid commit -qm tools
expect 1 "wt: refuses a bad branch name" tools/wt.sh new Stuff
expect 0 "wt: makes a worktree" tools/wt.sh new fix/nand-ecc
expect 0 "wt: puts it beside the repo" test -f "$wt/fix-nand-ecc/ok.txt"
expect 0 "wt: works from inside a worktree" sh -c "cd '$wt/fix-nand-ecc' && tools/wt.sh new docs/two"
expect 0 "wt: keeps one common folder" test -d "$wt/docs-two"
expect 0 "wt: makes a review worktree" tools/wt.sh review fix/nand-ecc
expect 1 "wt: the review worktree has no branch" git -C "$wt/review-fix-nand-ecc" symbolic-ref -q HEAD
expect 0 "wt: removes a review worktree" tools/wt.sh done review-fix-nand-ecc
mkdir -p "$tmp/repo/firmware/updaters"
cp "$fw/updaters/a.PBP" "$tmp/repo/firmware/updaters/"
expect 0 "inventory: a worktree uses the main firmware folder" python3 -I "$wt/fix-nand-ecc/tools/fw_inventory.py"
expect 0 "inventory: the environment variable has priority" \
    sh -c "PSP_FIRMWARE_DIR='$tmp/none' python3 -I tools/fw_inventory.py; test \$? -eq 2"
echo x >"$wt/fix-nand-ecc/new.txt"
expect 1 "wt: refuses to remove unsaved work" tools/wt.sh done fix/nand-ecc
git -C "$wt/fix-nand-ecc" add new.txt
git -C "$wt/fix-nand-ecc" -c user.name=t -c user.email=t@example.invalid commit -qm "Add a file"
expect 1 "wt: refuses to remove unmerged work" tools/wt.sh done fix/nand-ecc
git -c user.name=t -c user.email=t@example.invalid merge -q --ff-only fix/nand-ecc
mkdir -p "$wt/fix-nand-ecc/firmware"
echo x >"$wt/fix-nand-ecc/firmware/keys.txt"
expect 1 "wt: refuses to remove local firmware files" tools/wt.sh done fix/nand-ecc
rm "$wt/fix-nand-ecc/firmware/keys.txt"
expect 0 "wt: removes merged work" tools/wt.sh done fix/nand-ecc
expect 1 "wt: removes the merged branch" git show-ref --verify -q refs/heads/fix/nand-ecc

# shaders, with an invented compiler
shaders=$tmp/shaders
mkdir -p "$shaders" "$tmp/bin"
printf '#!/bin/sh
shift
cat "$3" >"$2"
' >"$tmp/bin/glslc"
chmod +x "$tmp/bin/glslc"
build() { PATH="$tmp/bin:$PATH" "$here/shaders.sh" build "$shaders"; }
check() { "$here/shaders.sh" check "$shaders"; }
expect 1 "shaders: an empty folder is not a pass" check
echo one >"$shaders/a.vert"
expect 1 "shaders: finds a source without a result" check
expect 0 "shaders: compiles" build
expect 0 "shaders: writes the result" test -f "$shaders/a.vert.spv"
expect 0 "shaders: accepts new results" check
echo two >"$shaders/a.vert"
expect 1 "shaders: finds an old result" check
expect 0 "shaders: compiles again" build
echo bad >"$shaders/a.vert.spv"
expect 1 "shaders: finds a changed result" check
expect 0 "shaders: compiles after a change" build
echo one >"$shaders/b.frag"
expect 1 "shaders: finds a new source" check
build
echo one >"$shaders/c.glsl"
expect 1 "shaders: finds a new part of a source" check
expect 0 "shaders: compiles with a part" build
expect 1 "shaders: a part has no result" test -f "$shaders/c.glsl.spv"
echo two >"$shaders/c.glsl"
expect 1 "shaders: finds an old part" check

complete=1
exit "$failed"
