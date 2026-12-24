# Worktrees

One task has one branch, one worktree and one author. An author is a person or an agent session. Thus two authors never change the same folder.

## Layout

| Folder | Use |
|---|---|
| `psp-hardware-emulator/` | Stays on `main`. Nobody edits files here. Your firmware files are here |
| `psp-hardware-emulator.worktrees/fix-nand-ecc/` | The worktree for the branch `fix/nand-ecc` |
| `psp-hardware-emulator.worktrees/review-fix-nand-ecc/` | A review worktree. It has no branch, so a reviewer cannot commit to the work by accident |

The worktrees are adjacent to the repo, not in it. Thus search tools and Cargo do not find a second copy of the code.

## Branch names

Use `<type>/<name>` in lowercase, with hyphens.

| Type | Use |
|---|---|
| `feat` | New behavior |
| `fix` | A bug. It must have a regression test |
| `docs` | Documents only |
| `tool` | Scripts, checks and hooks |
| `spike` | An experiment. It answers a question and we never merge it |

## Procedure

1. Make the worktree: `tools/wt.sh new fix/nand-ecc`.
2. Go to the new folder and do the task there. Use tests first.
3. Run `tools/check.sh`.
4. If `main` changed, run `git rebase main` in the worktree. Then run `tools/check.sh` again.
5. Ask for a review. The reviewer runs `tools/wt.sh review fix/nand-ecc`.
6. The owner runs `git merge --ff-only fix/nand-ecc` in the main folder. This makes no merge commit. If it fails, do step 4 again. If that rebase had a conflict, the reviewer examines the change again.
7. Remove the worktrees: `tools/wt.sh done fix/nand-ecc`, then `tools/wt.sh done review-fix-nand-ecc`.

`tools/wt.sh list` shows all worktrees.

The `done` command stops if the work is not committed or not merged. It also stops if the worktree contains local firmware files.

## Rules

- **Parallel work.** Two tasks can run at the same time if they change different files. If they must change the same file, do them in sequence.
- **Shared contracts first.** If two tasks use a new interface, merge a small change with that interface first.
- **Update often.** When `main` changes, rebase your branch on `main` before the review.
- **Rebase. Do not make merge commits.** The history of `main` is one line.
- **Put a test and its code in one commit.** See [testing.md](testing.md#test-driven-development).
- **Rebase only your own branch.** Do not rebase `main`. If the branch is on GitHub, ask the owner before you push it with `--force-with-lease`.
- **Shared firmware.** All worktrees read `firmware/` from the main folder. Do not copy firmware into a worktree. Set `PSP_FIRMWARE_DIR` to use a different folder.
- **Disk space.** Each worktree has its own build folder. Remove a worktree when its task is complete.
- **Spikes.** Write the answer in a document or an issue. Then ask the owner before you delete the branch.
