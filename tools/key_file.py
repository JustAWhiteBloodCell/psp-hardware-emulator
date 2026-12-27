"""Change firmware/keys.txt, and never leave a part of a file. See firmware/README.md#keys."""
import contextlib
import shutil
import tempfile

FIRST_LINE = "# Do not share this file. See firmware/README.md."


def key_lines(file):
    lines = file.read_text().splitlines() if file.exists() else []
    names = {}
    for line in lines:
        if "=" in line and line[0] != "#":
            names.setdefault(line.split("=")[0].strip(), line)
    return names


@contextlib.contextmanager
def new_file(out):
    """The file gets its name only when it is complete."""
    part = out.with_name(out.name + ".new")
    part.unlink(missing_ok=True)
    try:
        yield part
        part.replace(out)
    finally:
        part.unlink(missing_ok=True)


def remove_double_names(file):
    """The tools refuse a name that comes two times. The first line of a name stays."""
    text = file.read_text() if file.exists() else ""
    names = key_lines(file)
    lines = [line for line in text.splitlines() if "=" not in line or line[0] == "#"]
    if len(lines) + len(names) == len(text.splitlines()):
        return
    with tempfile.NamedTemporaryFile(dir=file.parent, prefix="keys-old-", suffix=".txt", delete=False) as old:
        old.write(text.encode())
    print(f"keys.txt had names that came two times. The old file is {old.name}")
    with new_file(file) as part:
        part.write_text("\n".join([*lines, *names.values(), ""]))
        shutil.copymode(file, part)


def add_lines(file, new):
    """Add the lines with absent names. A name that is there does not change."""
    old = key_lines(file)
    is_there = file.exists()
    text = file.read_text() if is_there else FIRST_LINE
    lines = [line for name, line in new.items() if name not in old]
    with new_file(file) as part:
        part.write_text("\n".join([text.rstrip("\n"), *lines, ""]))
        if is_there:
            shutil.copymode(file, part)
