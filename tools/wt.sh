#!/bin/sh
# Make and remove worktrees. See docs/worktrees.md.
set -eu

main=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")
base=$main.worktrees

die() { echo "wt: $*" >&2; exit 1; }
folder() { printf '%s/%s\n' "$base" "$(printf %s "$1" | tr / -)"; }
usage() {
    echo "usage: tools/wt.sh new <type>/<name> | review <branch> | list | done <branch or review folder>" >&2
    exit 1
}

case ${1:-} in
new)
    [ $# -eq 2 ] || usage
    printf %s "$2" | grep -Eq '^(feat|fix|docs|tool|spike)/[a-z0-9]+(-[a-z0-9]+)*$' ||
        die "the name must be like fix/nand-ecc. The types are feat, fix, docs, tool and spike"
    git -C "$main" worktree add -b "$2" "$(folder "$2")" main
    ;;
review)
    [ $# -eq 2 ] || usage
    # Detached, because git does not let two worktrees use one branch.
    git -C "$main" worktree add --detach "$(folder "review-$2")" "$2"
    ;;
list)
    git -C "$main" worktree list
    ;;
done)
    [ $# -eq 2 ] || usage
    dir=$(folder "$2")
    [ -d "$dir" ] || die "there is no worktree at $dir"
    # Git removes ignored files with no warning, so look for them here.
    local_files=$(find "$dir/firmware" -type f ! -path "$dir/firmware/README.md" 2>/dev/null || true)
    [ -z "$local_files" ] || die "move these files first: $local_files"
    branch=$(git -C "$dir" symbolic-ref -q --short HEAD || true)
    [ -z "$branch" ] || git -C "$main" merge-base --is-ancestor "$branch" main ||
        die "$branch is not merged into main"
    # This stops if there are changes that are not committed.
    git -C "$main" worktree remove "$dir" || die "commit or remove the changes in $dir first"
    [ -z "$branch" ] || git -C "$main" branch -D "$branch"
    ;;
*) usage ;;
esac
