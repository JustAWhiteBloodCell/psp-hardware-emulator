"""Start the emulator for the programs of the feature suite.

See docs/feature-suite.md#start-on-any-firmware.
"""
import re
import shutil
import subprocess
import tempfile
from dataclasses import dataclass
from pathlib import Path

import stick_changes
import stick_image
from feature_results import Kind, Outcome
from suite_cases import STEPS_PER_FRAME, describe_stop

DISC_SECTOR = 2048
DISC, STICK = "disc", "Memory Stick"
# On 1.50, a disc program starts before frame 900. The frames after the start are for the checks.
DISC_FRAMES = 1300
FRAMES_AFTER_PRESSES = 1000
PRESS_FRAMES = 4
NEEDS_DISC = {"files-disc"}
FRAMES_BEFORE_DISC = 150
# The program of this feature waits for all buttons.
NEEDS_BUTTONS = {"buttons"}
BUTTONS = ("up", "right", "down", "left", "triangle", "circle", "cross", "square", "select",
           "start", "l", "r")
STICK_PLACES = ((0, 128), (255, 128), (128, 0), (128, 255))
PRESS_INTERVAL = 20
# The second round finds a program that started late.
ROUNDS = 2
FRAMES_BEFORE_BUTTONS = 300
FRAMES_AFTER_BUTTONS = 100
# The program of this feature sleeps until a press of the power switch.
NEEDS_WAKE_UP = {"sleep"}
# On 1.50, the sleep starts approx. 500 frames after the last press for the stick.
FRAMES_BEFORE_WAKE_UP = 800
FRAMES_AFTER_WAKE_UP = 600
# The program of this feature shows one dialog after the other. Each group of presses is for one
# step of a dialog. See docs/feature-suite.md#dialogs
NEEDS_ANSWERS = {"dialogs"}
# The button that closes a message is different in some regions, so a message gets the two buttons.
# Square and triangle change the text of the keyboard in the same way in all regions.
DIALOG_PRESSES = (("cross", "circle"), ("cross", "circle"), ("cross",), ("cross",), ("circle",),
                  ("start",), ("square", "triangle"), ("start",))
FRAMES_BEFORE_ANSWERS = 800
FRAMES_BETWEEN_ANSWERS = 180
FRAMES_AFTER_ANSWERS = 300
# On 1.50, the program of a disc starts before this frame.
DISC_START = 900
PICTURE_INTERVAL = 60
PRESS = re.compile(r"([a-z-]+) ([1-9][0-9]*)")
RANGE = re.compile(r"(\d+)(?:-(\d+))?")


class RunError(Exception):
    pass


@dataclass(frozen=True)
class Setup:
    """The files that all runs use. `folder` gets the files of each run."""
    program: Path
    boot_rom: Path
    keys: Path
    console: Path
    folder: Path
    environment: dict
    presses: tuple | None = None
    # The files that the firmware needs on each stick.
    stick_files: Path | None = None


@dataclass(frozen=True)
class End:
    """What the emulator did in a run that gave no result file."""
    code: int
    text: str
    # The first and the last sector of the program on its medium.
    program: tuple
    is_picture_new: bool


def read_presses(text):
    """Give the button and the frame of each line."""
    lines = [line for line in text.splitlines() if line.strip() and not line.startswith("#")]
    presses = [PRESS.fullmatch(line.strip()) for line in lines]
    if None in presses:
        raise RunError(f'"{lines[presses.index(None)]}" is not a button and a frame')
    return tuple((press[1], int(press[2])) for press in presses)


def sectors_of(image, content, size):
    """Give the first and the last sector of a file that is in one piece."""
    at = image.find(content)
    while at >= 0 and at % size:
        at = image.find(content, at + 1)
    if at < 0:
        raise RunError("the image does not have the program in one piece")
    return at // size, (at + len(content) - 1) // size


def read_all(text, medium, program):
    """Tell if the guest read all sectors of the program."""
    line = re.search(rf"^{medium}: the guest read the sectors (.*)$", text, re.MULTILINE)
    first, last = program
    ranges = RANGE.findall(line[1]) if line else []
    return any(int(start) <= first and last <= int(end or start) for start, end in ranges)


def judge(end, medium):
    """A refusal needs three facts. See docs/feature-suite.md#refusal."""
    if end.code:
        return Outcome(Kind.NOT_STARTED, describe_stop(end.code, end.text))
    if " steps, the CPU is at " not in end.text:
        return Outcome(Kind.NOT_STARTED, "the emulator did not complete the run")
    if not read_all(end.text, medium, end.program):
        return Outcome(Kind.NOT_STARTED, "the firmware did not read the complete program")
    if not end.is_picture_new:
        return Outcome(Kind.NOT_STARTED, "the picture does not change")
    return Outcome(Kind.REFUSED, "the firmware read the program. The last picture has the reason")


def run(setup, guest, way):
    """Give the files of the stick after the run, or an outcome without a result file."""
    if reason := reason_for_no_run(setup, guest, way):
        return Outcome(Kind.NOT_RUN, reason)
    folder = setup.folder / f"{guest.name}-{way}"
    folder.mkdir(parents=True)
    image, changes = folder / "stick.img", folder / "stick.changes"
    try:
        copy_console(setup.console, folder)
        make_stick(setup, guest, way, image)
        code, text = start(setup, folder, options(setup, guest, way))
        files = read_files(image, changes)
        if any(name.upper().startswith("SUITE/") for name in files):
            return files
        medium = DISC if way == "disc" else STICK
        program = program_sectors(guest, image, way)
        return judge(End(code, text, program, has_new_picture(folder)), medium)
    finally:
        clean(folder)


def reason_for_no_run(setup, guest, way):
    if not guest.is_dir():
        return "no program exists"
    if way != "disc" and setup.presses is None:
        return "the menu of the firmware needs --presses"
    if not all(path.exists() for path in (disc_of(guest), package_of(guest))):
        return "the program is not built. Run guest/test.sh"
    return None


def make_stick(setup, guest, way, image):
    """Put the program and the files of the firmware on a stick. An ISO is the only game on it."""
    with tempfile.TemporaryDirectory(dir=image.parent) as folder:
        stick = Path(folder)
        if setup.stick_files:
            shutil.copytree(setup.stick_files, stick, dirs_exist_ok=True)
        if any(path.name.upper() == "SUITE" for path in stick.iterdir()):
            raise RunError(f"{setup.stick_files} has old results in the folder SUITE")
        if way == "iso":
            (stick / "ISO").mkdir(exist_ok=True)
            shutil.copy(disc_of(guest), stick / "ISO")
        else:
            shutil.copytree(guest / "build/stick", stick, dirs_exist_ok=True)
        stick_image.make_image(stick, image)


def disc_of(guest):
    return guest / f"build/{guest.name.upper()}.ISO"


def package_of(guest):
    return guest / f"build/stick/PSP/GAME/{guest.name.upper()}/EBOOT.PBP"


def copy_console(console, folder):
    if not (console / "nand.bin").is_file():
        raise RunError(f"{console / 'nand.bin'} is absent. See docs/playing.md")
    for name in ("nand.changes", "syscon"):
        if (console / name).exists():
            shutil.copy(console / name, folder)


def options(setup, guest, way):
    """Give the last frame and the options that are different for each way."""
    if way == "disc":
        frames, plan = DISC_FRAMES, []
        if guest.name in NEEDS_BUTTONS:
            frames, plan = press_all(DISC_START + FRAMES_BEFORE_BUTTONS)
        if guest.name in NEEDS_WAKE_UP:
            frames, plan = wake_up(DISC_START)
        if guest.name in NEEDS_ANSWERS:
            frames, plan = answer_dialogs(DISC_START)
        return frames, ["--disc", disc_of(guest), *plan]
    presses = [part for button, frame in setup.presses
               for part in ("--press", button, frame, frame + PRESS_FRAMES)]
    last = max((frame for _, frame in setup.presses), default=0)
    if guest.name in NEEDS_DISC and way == "stick":
        # A disc that is inside at the start can start by itself.
        presses += ["--disc", disc_of(guest), "--remove-disc", 1, last + FRAMES_BEFORE_DISC]
    if guest.name in NEEDS_BUTTONS:
        frames, plan = press_all(last + FRAMES_BEFORE_BUTTONS)
        return frames, presses + plan
    if guest.name in NEEDS_WAKE_UP:
        frames, plan = wake_up(last)
        return frames, presses + plan
    if guest.name in NEEDS_ANSWERS:
        frames, plan = answer_dialogs(last)
        return frames, presses + plan
    return last + FRAMES_AFTER_PRESSES, presses


def wake_up(start):
    """Press the power switch when the program sleeps. Give the last frame too."""
    first = start + FRAMES_BEFORE_WAKE_UP
    end = first + PRESS_FRAMES
    return end + FRAMES_AFTER_WAKE_UP, ["--press", "power", first, end]


def answer_dialogs(start):
    """Press the buttons for each dialog in its sequence. Give the last frame too."""
    plan, frame = [], start + FRAMES_BEFORE_ANSWERS
    for buttons in DIALOG_PRESSES:
        for number, button in enumerate(buttons):
            first = frame + number * PRESS_INTERVAL
            plan += ["--press", button, first, first + PRESS_FRAMES]
        frame += FRAMES_BETWEEN_ANSWERS
    return frame + FRAMES_AFTER_ANSWERS, plan


def press_all(first):
    """Press each button alone, and move the stick in each direction. Give the last frame too."""
    steps = [("--press", button) for button in BUTTONS]
    steps += [("--move-stick", *place) for place in STICK_PLACES]
    plan, frame = [], first
    for step in steps * ROUNDS:
        frame += PRESS_INTERVAL
        plan += [*step, frame, frame + PRESS_INTERVAL // 2]
    return frame + FRAMES_AFTER_BUTTONS, plan


def start(setup, folder, way_options):
    """Give the exit code and the text."""
    frames, more = way_options
    command = [setup.program, "--boot", setup.boot_rom, setup.console / "nand.bin", setup.keys,
               frames * STEPS_PER_FRAME, "--nand-changes", folder / "nand.changes",
               "--syscon-state", folder / "syscon", "--memory-stick", folder / "stick.img",
               "--memory-stick-changes", folder / "stick.changes", "--show-reads",
               "--pictures", folder / "pictures", PICTURE_INTERVAL, *more]
    result = subprocess.run([str(part) for part in command], env=setup.environment, text=True,
                            errors="replace", stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    (folder / "output.txt").write_text(result.stdout)
    return result.returncode, result.stdout


def read_files(image, changes):
    data = image.read_bytes()
    if changes.exists():
        data = stick_changes.apply(data, changes.read_bytes())
    return stick_changes.read_files(data)


def program_sectors(guest, image, way):
    if way == "disc":
        program = (guest / "build/EBOOT.BIN").read_bytes()
        return sectors_of(disc_of(guest).read_bytes(), program, DISC_SECTOR)
    program = disc_of(guest) if way == "iso" else package_of(guest)
    return sectors_of(image.read_bytes(), program.read_bytes(), stick_changes.SECTOR)


def has_new_picture(folder):
    """The menu always moves. The last picture of a program and a stopped firmware do not."""
    last = sorted(folder.glob("pictures/*.ppm"))[-2:]
    return len(last) == 2 and last[0].read_bytes() != last[1].read_bytes()


def clean(folder):
    """Keep the output, the changes and the last picture. The image of the stick is large."""
    (folder / "stick.img").unlink(missing_ok=True)
    for path in sorted(folder.glob("pictures/*.ppm"))[:-1]:
        path.unlink()
