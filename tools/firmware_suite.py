#!/usr/bin/env python3
"""Start real firmware and compare the results. See docs/testing.md#tier-3-firmware-suite.

Exit codes: 0 all cases passed, 1 a case failed, 2 a file is absent or a case did not run.
"""
import argparse
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import suite_cases
import suite_driver
import suite_files
import suite_results
from fw_inventory import default_root
from suite_cases import CASES

REPO = Path(__file__).resolve().parent.parent
EXPECTED = REPO / "tools/firmware_suite/150.txt"
PASS, FAIL, NOT_COMPLETE = 0, 1, 2


class SuiteError(Exception):
    pass


def build(out):
    """Build the program and copy it, so that a later build does not change it."""
    target = REPO / "target"
    subprocess.run(["cargo", "build", "--quiet", "--locked", "--profile", "fast", "-p", "psp",
                    "--target-dir", target], cwd=REPO, check=True)
    shutil.copy(target / "fast/psp", out)


def commit():
    text = subprocess.run(["git", "-C", REPO, "describe", "--always", "--dirty=-changed"],
                          capture_output=True, text=True, check=True)
    return text.stdout.strip()


def prepare(folder, files, environment):
    run = suite_cases.Run(folder, folder / "psp", files, environment)
    build(run.program)
    run.nand.write_bytes(suite_files.make_nand_image(files, {}))
    return run


def clean(folder, kept):
    """Remove all files of the run, but not the ones that a person must examine."""
    for path in sorted(folder.rglob("*"), reverse=True):
        if path.is_dir():
            if not any(path.iterdir()):
                path.rmdir()
        elif path not in kept:
            path.unlink()
    if not any(folder.iterdir()):
        folder.rmdir()


class Suite:
    """One run of the suite. It collects the results and the files to keep."""

    def __init__(self, inputs, expected_inputs, expected, is_update):
        # A difference is the purpose of an update.
        self.difference = "NEW " if is_update else "FAIL"
        self.inputs = inputs
        self.expected_inputs = expected_inputs
        self.expected = expected
        self.results = {}
        self.failed = set()
        self.kept = set()

    def examine(self, case, folder, result):
        if result is None:
            text = (folder / suite_cases.OUTPUT).read_text().strip().splitlines()
            self.keep(case, folder, [*sorted(folder.glob("pictures/*"))[-1:]])
            return self.fail(case, ["the program stopped early", *text[-1:]])
        self.results[case.name] = result
        if absent := sorted(case.pictures.keys() - result.pictures.keys()):
            return self.fail(case, [f"picture {frame} is absent" for frame in absent])
        if case.name not in self.expected:
            found = ["there are no expected results"]
            changed = list(case.pictures)
        else:
            found = suite_results.differences(self.expected[case.name], result)
            changed = [frame for frame, _, _ in
                       suite_results.changed_pictures(self.expected[case.name], result)]
        if not found:
            return print(f"PASS {case.name}")
        new = [suite_cases.picture(folder, frame) for frame in changed]
        self.keep(case, folder, new)
        return self.show(case, self.difference, found + self.changed_inputs() + [f"look at {path}" for path in new])

    def changed_inputs(self):
        """A different driver or boot ROM can be the reason, but the case fails also then."""
        return [f"{name} is {value}, but the expected results have {self.expected_inputs[name]}"
                for name, value in self.inputs.items()
                if self.expected_inputs.get(name, value) != value]

    def keep(self, case, folder, paths):
        self.kept |= {folder / suite_cases.OUTPUT, *paths}

    def fail(self, case, reasons):
        self.show(case, "FAIL", reasons)

    def show(self, case, word, reasons):
        self.failed.add(case.name)
        print(f"{word} {case.name}")
        for reason in reasons:
            print(f"     {reason}")


def run_cases(suite, run, names):
    for case in CASES:
        if case.name in names:
            suite.examine(case, run.folder / case.name, case.start(run))


def read_expected():
    if not EXPECTED.exists():
        return {}, {}
    return suite_results.read(EXPECTED.read_text())


def update(suite, reason):
    """Write the expected results only if each case is complete."""
    labels = {case.name: case.pictures for case in CASES}
    for case in CASES:
        result = suite.results.get(case.name)
        if result is None or result.pictures.keys() != case.pictures.keys():
            raise SuiteError(f"wrote no expected results, because {case.name} is not complete")
    text = suite_results.write({**suite.inputs, "reason": reason}, suite.results, labels)
    EXPECTED.write_text(text)
    print(f"wrote {EXPECTED}")
    print("Look at each new picture before you commit this file. Give the reason in the commit.")


def report(suite, names, reason):
    for case in CASES:
        if case.name not in names:
            print(f"SKIP {case.name}: not selected")
    if reason:
        update(suite, reason)
        return PASS
    if suite.failed:
        return FAIL
    if len(names) < len(CASES):
        print("NOT COMPLETE: some cases did not run")
        return NOT_COMPLETE
    return PASS


def run_suite(names, reason):
    firmware = default_root()
    files = suite_files.find(firmware, REPO)
    environment = suite_driver.environment()
    inputs = {"updater": suite_files.sha256(files.updater),
              "bootrom": suite_files.sha256(files.boot_rom),
              "driver": suite_driver.software_driver(environment)}
    suite = Suite(inputs, *read_expected(), is_update=bool(reason))
    print(f"commit {commit()}, recreated boot ROM")
    for name, value in inputs.items():
        print(f"{name} {value}")
    (firmware / "suite").mkdir(exist_ok=True)
    folder = Path(tempfile.mkdtemp(prefix="run-", dir=firmware / "suite"))
    try:
        run_cases(suite, prepare(folder, files, environment), names)
    finally:
        clean(folder, suite.kept)
    if folder.exists():
        print(f"the files to examine are in {folder}")
    return report(suite, names, reason)


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    names = [case.name for case in CASES]
    parser.add_argument("cases", nargs="*", metavar="CASE", help=f"one of {', '.join(names)}")
    parser.add_argument("--update", metavar="REASON", help="write new expected results")
    args = parser.parse_args(argv)
    if unknown := set(args.cases) - set(names):
        parser.error(f"unknown case: {', '.join(sorted(unknown))}")
    if args.update is not None and (args.cases or not args.update.strip()):
        parser.error("--update needs a reason and all cases")
    start = time.monotonic()
    try:
        code = run_suite(set(args.cases or names), args.update)
    except (suite_files.AbsentFile, suite_driver.DriverError) as error:
        print(f"SKIP all cases: {error}")
        code = NOT_COMPLETE
    except (SuiteError, suite_results.ResultsError, subprocess.CalledProcessError) as error:
        print(f"FAIL {error}")
        code = FAIL
    print(f"total time {time.monotonic() - start:.0f} s")
    return code


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
