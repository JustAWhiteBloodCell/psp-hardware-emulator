"""The cases of the firmware suite for 1.50. See docs/testing.md#cases."""
import shutil
import signal
import sys
from collections.abc import Callable
from dataclasses import dataclass, field
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import suite_files
import suite_results
from suite_programs import Programs

# The program uses the same number. If they are different, a picture is absent.
STEPS_PER_FRAME = 3_703_700
PICTURE_INTERVAL = 60
OUTPUT = "output.txt"
PRESS_FRAMES = 4
PICTURE_SIZE = len(b"P6\n480 272\n255\n") + 480 * 272 * 3


@dataclass(frozen=True)
class Run:
    """The files that all cases use. Each case has its own folder in `folder`."""
    folder: Path
    program: Path
    files: suite_files.Files
    environment: dict
    programs: Programs = field(default_factory=Programs)

    @property
    def nand(self):
        return self.folder / "nand.bin"

    @property
    def nand_with_regions(self):
        return self.folder / "nand-regions.bin"

    @property
    def disc(self):
        return self.folder / "disc.iso"

    @property
    def stick(self):
        return self.folder / "stick.img"

    def file(self, case, name):
        return self.folder / case / name


@dataclass(frozen=True)
class Case:
    name: str
    last_frame: int
    # Our name of the screen for each frame that the suite examines.
    pictures: dict
    presses: tuple
    # Gives the other options of the program.
    options: Callable = lambda run, folder: []
    # This case uses files of the case with this name.
    needs: str | None = None
    has_regions: bool = False
    # Gives the files that must be equal, in pairs.
    pairs: Callable = lambda run, folder: []
    # The names of the files that must have the expected SHA-256.
    files: tuple = ()

    def start(self, run):
        """Run the program. Give the result, or a text with the reason of an early stop."""
        folder = run.folder / self.name
        folder.mkdir()
        code, text = run.programs.run(self.command(run, folder), run.environment)
        self.write_output(folder, text)
        steps, warnings = suite_results.read_text(text)
        if code or steps is None:
            return f"the program stopped early, with {describe_stop(code, text)}"
        pictures = {frame: suite_files.sha256(path) for frame in self.pictures
                    if is_complete(path := picture(folder, frame))}
        files = {name: suite_files.sha256(path) for name in self.files
                 if (path := folder / name).exists()}
        return suite_results.Result(steps, warnings, pictures, files)

    def write_output(self, folder, text):
        (folder / OUTPUT).write_text(text)

    def command(self, run, folder):
        steps = self.last_frame * STEPS_PER_FRAME
        nand = run.nand_with_regions if self.has_regions else run.nand
        command = [run.program, "--boot", run.files.boot_rom, nand, run.files.keys, steps]
        for button, frame in self.presses:
            command += ["--press", button, frame, frame + PRESS_FRAMES]
        command += ["--pictures", folder / "pictures", PICTURE_INTERVAL]
        return [str(part) for part in command + self.options(run, folder)]


def picture(folder, frame):
    return folder / "pictures" / f"frame-{frame:08}.ppm"


# The NAND image has no settings, so the firmware repairs them and asks the first questions.
FIRST_PRESSES = (("circle", 440), ("right", 1100), ("right", 1160), ("right", 1220),
                 ("right", 1280), ("cross", 1340))
FIRST_FRAMES = 1740
MENU_PRESSES = (("left", 1750), ("left", 1780), ("left", 1810), ("left", 1840),
                ("down", 1890), ("down", 1920), ("cross", 1950))
MENU_FRAMES = 2040
# The first press starts a sleep, and the second one ends it. The drive sleeps only before the
# second sleep. See docs/hardware/umd.md#sleep-of-the-drive
SLEEP_PRESSES = (("power", 1750), ("power", 1830), ("left", 1930),
                 ("power", 1990), ("power", 2070), ("right", 2160))
# The first title, and then System Settings, "Format Memory Stick" and two times "Yes".
STICK_PRESSES = (("down", 1890), ("cross", 1920), ("circle", 1990),
                 ("left", 2020), ("left", 2045), ("left", 2070), ("left", 2095),
                 ("down", 2140), ("down", 2165), ("cross", 2190),
                 ("down", 2240), ("down", 2265), ("down", 2290), ("cross", 2320),
                 ("left", 2370), ("cross", 2400), ("left", 2450), ("cross", 2480))
# This is not the end of a frame, because a state must be correct after each step.
MIDDLE_STEP = 1880 * STEPS_PER_FRAME + 12_345
END, MIDDLE = "end.state", "middle.state"
CHANGES, SYSCON, STICK_CHANGES = "nand.changes", "syscon", "stick.changes"


def describe_stop(code, text):
    """A program that a signal ended has no last line with the reason."""
    end = f"signal {signal.Signals(-code).name}" if code < 0 else f"exit code {code}"
    return ": ".join([end, *text.strip().splitlines()[-1:]])


def is_complete(path):
    """A full disk can cut off a picture."""
    return path.exists() and path.stat().st_size == PICTURE_SIZE


def kept_files(folder):
    return ["--nand-changes", folder / CHANGES, "--syscon-state", folder / SYSCON]


def save_end(folder, frames):
    return ["--save-state", folder / END, frames * STEPS_PER_FRAME]


def first_start(run, folder):
    return kept_files(folder) + save_end(folder, FIRST_FRAMES)


def menu(run, folder):
    return ["--load-state", run.file("first-start", END),
            "--save-state", folder / MIDDLE, MIDDLE_STEP, *save_end(folder, MENU_FRAMES)]


def sleep(run, folder):
    return ["--load-state", run.file("first-start", END)]


def memory_stick(run, folder):
    """The stick is outside until the end of the first start, and then one more time."""
    options = ["--load-state", run.file("first-start", END), "--memory-stick", run.stick,
               "--memory-stick-changes", folder / STICK_CHANGES]
    for first, last in ((1, FIRST_FRAMES), (1801, 1860)):
        options += ["--remove-memory-stick", first, last]
    return options


def saved_state(run, folder):
    return ["--load-state", run.file("menu", MIDDLE), *save_end(folder, MENU_FRAMES)]


def second_start(run, folder):
    for name in (CHANGES, SYSCON):
        shutil.copy(run.file("first-start", name), folder)
    return kept_files(folder)


CASES = (
    Case(
        name="first-start",
        last_frame=FIRST_FRAMES,
        pictures={420: "repair message", 1080: "language", 1320: "list of the settings",
                  1740: "menu, Game"},
        presses=FIRST_PRESSES,
        options=first_start,
    ),
    Case(
        name="menu",
        last_frame=MENU_FRAMES,
        pictures={1860: "menu, Settings", 2040: "System Settings"},
        presses=MENU_PRESSES,
        options=menu,
        needs="first-start",
    ),
    Case(
        name="memory-stick",
        last_frame=2580,
        pictures={1800: "menu, Game, with a stick", 1860: "menu, Game, without a stick",
                  1980: "title on the stick", 2580: "format completed"},
        presses=STICK_PRESSES,
        options=memory_stick,
        needs="first-start",
        files=(STICK_CHANGES,),
    ),
    Case(
        name="sleep",
        last_frame=2220,
        pictures={1920: "menu, Game, after a sleep", 1980: "menu, Video",
                  2160: "menu, Video, after a second sleep", 2220: "menu, Game"},
        presses=SLEEP_PRESSES,
        options=sleep,
        needs="first-start",
    ),
    Case(
        name="second-start",
        last_frame=600,
        pictures={180: "company name", 600: "menu, Game"},
        presses=(),
        options=second_start,
        needs="first-start",
    ),
    Case(
        name="saved-state",
        last_frame=MENU_FRAMES,
        pictures={2040: "System Settings"},
        presses=MENU_PRESSES,
        options=saved_state,
        needs="menu",
        pairs=lambda run, folder: [("end state", run.file("menu", END), folder / END)],
    ),
    Case(
        name="disc",
        last_frame=FIRST_FRAMES,
        pictures={1740: "menu, title of the disc"},
        presses=FIRST_PRESSES,
        options=lambda run, folder: ["--disc", run.disc],
        has_regions=True,
    ),
)
