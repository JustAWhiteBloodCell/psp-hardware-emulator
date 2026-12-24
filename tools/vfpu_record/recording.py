"""Reads a recording of the VFPU. See tools/vfpu_record/README.md."""


class DamagedFile(Exception):
    """The file is not a recording, or its contents changed."""


class Section:
    name = ""
    count = 0

    def operands(self, index):
        return []

    def results(self, index):
        return ()


class Recording:
    version = 0
    firmware = 0
    is_complete = None
    sections = (Section(),)


def mix(value):
    return -1


def read(data):
    return Recording()
