# Reviews

Each change gets a review before it goes to `main`. An author does not review their own work. If an agent does the review, use a new session. That session sees the change and this repo, but not the reasoning of the author.

Only the owner merges.

## Procedure

1. The **author** runs `tools/check.sh` and completes the pull request template.
2. The **reviewer** makes a review worktree: `tools/wt.sh review <branch>`.
3. The reviewer removes the new code in the review worktree, but keeps the test, and runs the test. It must fail for the correct reason. Then the reviewer puts the code back.
4. The reviewer goes to the last commit and runs `tools/check.sh`.
5. The reviewer reads the change and reports findings. Each finding has a severity.
6. The author corrects each finding, or answers it with evidence.
7. The reviewer examines the corrections. If there is no agreement after two rounds, the owner decides.
8. The **owner** merges with `git merge --ff-only`. If this fails, the author rebases the branch first. If that rebase had a conflict, go back to step 4.

## More steps for some changes

| Change | More steps |
|---|---|
| Documents and comments | Omit step 3 |
| CPU or device behavior | The reviewer opens the source and compares it with the change |
| Boot ROM, KIRK, CPU exceptions or memory map | The same, and the owner also reads the change |
| A change that completes a feature | The author runs its program of the [feature suite](feature-suite.md#when-a-feature-is-complete) and gives the result |
| Code that the firmware suite uses | The author runs the suite and gives the result, or writes that it did not run |

## What to examine, in this sequence

1. **Forbidden content.** Look for Sony code or data, keys, console data and copied code.
2. **Evidence.** Does the source agree with the change? Is the label correct?
3. **Tests.** Did the test come first? Does each bug have a regression test? Is a test weaker than before?
4. **Hidden gaps.** Does the code log unknown behavior, or does it invent a value?
5. **Special code.** Look for code that depends on a firmware version, address or hash.
6. **Correct operation.** Examine limits, sizes, signs, sequence and interrupts.
7. **Clear code.** Is each part small, with one job? Do the names explain it? Can a page in `docs/` replace a long comment? Does Rust code agree with [rust.md](rust.md)? Is each new `#[expect]` necessary?
8. **Documents.** Does the hardware page agree with the code? Do the links from the code operate?
9. **Language.** Is all text in STE?

## Severity

| Level | Meaning | Can we merge? |
|---|---|---|
| `block` | Forbidden content, wrong behavior, a false statement, or a missing or weaker test | No |
| `fix` | A real problem with a small effect | Correct it, or open an issue that the owner accepts |
| `optional` | A preference | The author decides |

A finding gives the file, the line, the problem and an input that shows it. "This looks dangerous" is not a finding. If there are no findings, the reviewer lists what they examined.
