#!/usr/bin/env python3
"""Start real firmware and compare the results. See docs/testing.md#tier-3-firmware-suite.

Exit codes: 0 all cases passed, 1 a case failed, 2 a file is absent or a case did not run.
"""
import argparse
import filecmp
import shutil
import subprocess
import sys
import tempfile
import time
from concurrent.futures import FIRST_COMPLETED, ThreadPoolExecutor, wait
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import invented_disc
import invented_stick
import region_leaves
import suite_cases
import suite_driver
import suite_files
import suite_programs
import suite_results
from fw_inventory import default_root
from suite_cases import CASES

REPO = Path(__file__).resolve().parent.parent
EXPECTED = REPO / "tools/firmware_suite/150.txt"
PASS, FAIL, NOT_COMPLETE = 0, 1, 2
MOST_RUNS = 3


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
    leaves = region_leaves.make_leaves(region_leaves.CODES)
    run.nand_with_regions.write_bytes(suite_files.make_nand_image(files, leaves))
    run.disc.write_bytes(invented_disc.make_image("Invented disc", "1.00"))
    invented_stick.make_image(folder / "stick", run.stick, "Invented program")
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
        self.inputs = inputs
        self.expected_inputs = expected_inputs
        self.expected = expected
        self.is_update = is_update
        self.results = {}
        self.examined = set()
        self.failed = set()
        self.kept = set()

    def examine(self, case, run, result):
        self.examined.add(case.name)
        folder = run.folder / case.name
        if isinstance(result, str):
            self.keep(folder, sorted(folder.glob("pictures/*"))[-1:])
            return self.fail(case, [result])
        self.results[case.name] = result
        absent = [f"picture {frame} is absent or cut off"
                  for frame in sorted(case.pictures.keys() - result.pictures.keys())]
        absent += [f"the file {name} is absent" for name in case.files if name not in result.files]
        if absent:
            self.keep(folder, [])
            return self.fail(case, absent)
        different = [(name, paths) for name, *paths in case.pairs(run, folder)
                     if not filecmp.cmp(*paths, shallow=False)]
        for name, paths in different:
            self.keep(folder, paths)
            self.fail(case, [f"the {name} is different: {' and '.join(map(str, paths))}"])
        if not different:
            self.compare(case, folder, result)

    def compare(self, case, folder, result):
        """Compare with the expected results. A difference is the purpose of an update."""
        if case.name in self.expected:
            expected = self.expected[case.name]
            found = suite_results.differences(expected, result)
            frames = [key for key, *_ in suite_results.changes(expected.pictures, result.pictures)]
            names = [key for key, *_ in suite_results.changes(expected.files, result.files)]
        else:
            found = ["there are no expected results"]
            frames, names = list(case.pictures), case.files
        if not found:
            return print(f"PASS {case.name}", flush=True)
        new = [suite_cases.picture(folder, frame) for frame in frames]
        self.keep(folder, [*new, *(folder / name for name in names)])
        found += self.changed_inputs() + [f"look at {path}" for path in new]
        if self.is_update:
            return show("NEW ", case, found)
        self.fail(case, found)

    def changed_inputs(self):
        """A different driver or boot ROM can be the reason, but the case fails also then."""
        return [f"{name} is {value}, but the expected results have {self.expected_inputs[name]}"
                for name, value in self.inputs.items()
                if self.expected_inputs.get(name, value) != value]

    def keep(self, folder, paths):
        self.kept |= {folder / suite_cases.OUTPUT, *paths}

    def fail(self, case, reasons):
        self.failed.add(case.name)
        show("FAIL", case, reasons)

    def next_cases(self, waiting):
        """Give the cases that can start, and remove the ones that cannot run from the list."""
        ready = []
        for case in list(waiting):
            if case.needs in self.examined and case.needs not in self.results:
                print(f"SKIP {case.name}: it needs {case.needs}, which is not complete")
                self.examined.add(case.name)
                waiting.remove(case)
            elif case.needs is None or case.needs in self.results:
                ready.append(case)
                waiting.remove(case)
        return ready


def show(word, case, reasons):
    print(f"{word} {case.name}")
    for reason in reasons:
        print(f"     {reason}", flush=True)


def run_cases(suite, run, names):
    waiting, running = [case for case in CASES if case.name in names], {}
    with ThreadPoolExecutor(MOST_RUNS) as pool:
        try:
            while waiting or running:
                for case in suite.next_cases(waiting):
                    running[pool.submit(case.start, run)] = case
                for future in wait(running, return_when=FIRST_COMPLETED).done:
                    suite.examine(running.pop(future), run, future.result())
        finally:
            # After an error or a signal, the pool waits for programs that still run.
            run.programs.stop()


def with_needs(names):
    """Add the cases that these cases need. A case is always after the one that it needs."""
    names = set(names)
    for case in reversed(CASES):
        if case.name in names and case.needs:
            names.add(case.needs)
    return names


def read_expected():
    if not EXPECTED.exists():
        return {}, {}
    return suite_results.read(EXPECTED.read_text())


def update(suite, reason):
    """Write the expected results only if each case is complete."""
    labels = {case.name: case.pictures for case in CASES}
    if suite.failed or len(suite.results) < len(CASES):
        raise SuiteError("wrote no expected results, because a case failed or is not complete")
    results = {case.name: suite.results[case.name] for case in CASES}
    text = suite_results.write({**suite.inputs, "reason": reason}, results, labels)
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
    if len(suite.results) < len(CASES):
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
    suite_programs.handle_termination()
    start = time.monotonic()
    try:
        code = run_suite(with_needs(args.cases or names), args.update)
    except (suite_files.AbsentFile, suite_driver.DriverError) as error:
        print(f"SKIP all cases: {error}")
        code = NOT_COMPLETE
    except KeyboardInterrupt:
        print("NOT COMPLETE: a person or a program stopped the suite")
        code = NOT_COMPLETE
    except (SuiteError, suite_files.ToolError, suite_results.ResultsError, OSError,
            subprocess.CalledProcessError) as error:
        print(f"FAIL {error}")
        code = FAIL
    print(f"total time {time.monotonic() - start:.0f} s")
    return code


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
