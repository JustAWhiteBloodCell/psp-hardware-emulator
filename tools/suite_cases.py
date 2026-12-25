"""The cases of the firmware suite for 1.50. See docs/testing.md#cases."""
import subprocess
import sys
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import suite_files
import suite_results

# The program uses the same number. If they are different, a picture is absent.
STEPS_PER_FRAME = 3_703_700
PICTURE_INTERVAL = 60
OUTPUT = "output.txt"
PRESS_FRAMES = 4


@dataclass(frozen=True)
class Run:
    """The files that all cases use. Each case has its own folder in `folder`."""
    folder: Path
    program: Path
    files: suite_files.Files
    environment: dict

    @property
    def nand(self):
        return self.folder / "nand.bin"


@dataclass(frozen=True)
class Case:
    name: str
    last_frame: int
    # Our name of the screen for each frame that the suite examines.
    pictures: dict
    presses: tuple
    # Gives the other options of the program.
    options: Callable = lambda run, folder: []

    def start(self, run):
        """Run the program. Give the result, or nothing if the program stopped early."""
        folder = run.folder / self.name
        folder.mkdir()
        done = subprocess.run(self.command(run, folder), env=run.environment, text=True,
                              errors="replace", stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        (folder / OUTPUT).write_text(done.stdout)
        steps, warnings = suite_results.read_text(done.stdout)
        if done.returncode or steps is None:
            return None
        pictures = {frame: suite_files.sha256(path) for frame in self.pictures
                    if (path := picture(folder, frame)).exists()}
        return suite_results.Result(steps, warnings, pictures)

    def command(self, run, folder):
        steps = self.last_frame * STEPS_PER_FRAME
        command = [run.program, "--boot", run.files.boot_rom, run.nand, run.files.keys, steps]
        for button, frame in self.presses:
            command += ["--press", button, frame, frame + PRESS_FRAMES]
        command += ["--pictures", folder / "pictures", PICTURE_INTERVAL]
        return [str(part) for part in command + self.options(run, folder)]


def picture(folder, frame):
    return folder / "pictures" / f"frame-{frame:08}.ppm"


def new_kept_files(run, folder):
    return ["--nand-changes", folder / "nand.changes", "--syscon-state", folder / "syscon"]


# The NAND image has no settings, so the firmware repairs them and asks the first questions.
FIRST_PRESSES = (("circle", 440), ("right", 910), ("right", 970), ("right", 1030),
                 ("right", 1090), ("cross", 1150))

CASES = (
    Case(
        name="first-start",
        last_frame=1500,
        pictures={420: "repair message", 900: "language", 1140: "list of the settings",
                  1500: "menu, Game"},
        presses=FIRST_PRESSES,
        options=new_kept_files,
    ),
)
