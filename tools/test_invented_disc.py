#!/usr/bin/env python3
"""Tests for invented_disc.py and param_sfo.py. The reader here does not use the code of the tool."""
import contextlib
import io
import struct
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import invented_disc as tool
import param_sfo

SECTOR = 2048
FOLDER = 2


def sector(image, at):
    return image[at * SECTOR:(at + 1) * SECTOR]


def read_record(data):
    """Give the name, the flags, the sector, the size and the bytes after the name."""
    at, at_big, size, size_big = struct.unpack_from("<I", data, 2) + struct.unpack_from(">I", data, 6) \
        + struct.unpack_from("<I", data, 10) + struct.unpack_from(">I", data, 14)
    assert (at, size) == (at_big, size_big)
    end = 33 + data[32]
    return data[33:end], data[25], at, size, data[end + (end & 1):data[0]]


def read_folder(image, at):
    data, records = sector(image, at), []
    while data[0]:
        records.append(read_record(data[:data[0]]))
        data = data[data[0]:]
    return records


def read_files(image, at, path=""):
    files = {}
    for name, flags, start, size, _ in read_folder(image, at)[2:]:
        full = f"{path}/{name.decode()}"
        if flags & FOLDER:
            files |= read_files(image, start, full)
        else:
            files[full] = image[start * SECTOR:start * SECTOR + size]
    return files


def root_of(image):
    return read_record(sector(image, 16)[156:190])[2]


def read_table(image, field, order):
    volume = sector(image, 16)
    size, = struct.unpack_from("<I", volume, 132)
    at, = struct.unpack_from(order + "I", volume, field)
    data, rows = image[at * SECTOR:at * SECTOR + size], []
    while data:
        start, parent = struct.unpack_from(order + "IH", data, 2)
        rows.append((data[8:8 + data[0]], start, parent))
        data = data[8 + data[0] + (data[0] & 1):]
    return rows


def read_sfo(data):
    magic, _, keys, values, count = struct.unpack_from("<4s4I", data)
    assert magic == b"\0PSF"
    result = {}
    for at in range(count):
        key, kind, size, _, value = struct.unpack_from("<HHIII", data, 20 + 16 * at)
        name = data[keys + key:data.index(b"\0", keys + key)].decode()
        raw = data[values + value:values + value + size]
        result[name] = struct.unpack("<I", raw)[0] if kind == 0x404 else raw[:-1].decode()
    return result


class ParamSfoTest(unittest.TestCase):
    def test_keeps_the_text_and_the_numbers_with_sorted_names(self):
        values = {"TITLE": "Invented", "BOOTABLE": 1, "CATEGORY": "UG"}
        read = read_sfo(param_sfo.make(values))
        self.assertEqual(read, values)
        self.assertEqual(list(read), sorted(values))


class DiscTest(unittest.TestCase):
    def setUp(self):
        self.image = tool.make_image("Invented disc", "1.00")

    def test_the_volume_descriptor_gives_the_size(self):
        volume = sector(self.image, 16)
        self.assertEqual(volume[:7], b"\1CD001\1")
        self.assertEqual(volume[1024:1032], b"CD-XA001")
        sectors, = struct.unpack_from("<I", volume, 80)
        self.assertEqual(len(self.image), sectors * SECTOR)
        self.assertEqual(sector(self.image, 17)[:7], b"\xffCD001\1")

    def test_has_the_files_of_a_game(self):
        files = read_files(self.image, root_of(self.image))
        self.assertEqual(set(files), {
            "/UMD_DATA.BIN", "/PSP_GAME/PARAM.SFO", "/PSP_GAME/SYSDIR/EBOOT.BIN"})
        self.assertEqual(files["/UMD_DATA.BIN"].split(b"|")[3].strip(), b"G")
        self.assertEqual(len(files["/UMD_DATA.BIN"]), 48)
        self.assertEqual(set(files["/PSP_GAME/SYSDIR/EBOOT.BIN"]), {0}, "there is no program")

    def test_can_have_a_program_and_files(self):
        program, data = b"\x7fELF" + bytes(range(256)) * 20, {"B.BIN": b"b" * 2049, "A.TXT": b"a"}
        image = tool.make_image("A program", "1.00", program, data)
        files = read_files(image, root_of(image))
        self.assertEqual(files["/PSP_GAME/SYSDIR/EBOOT.BIN"], program)
        self.assertEqual({name: files.get(f"/PSP_GAME/USRDIR/{name}") for name in data}, data)
        sectors, = struct.unpack_from("<I", sector(image, 16), 80)
        self.assertEqual(len(image), sectors * SECTOR)
        self.assertEqual([name for name, _, _ in read_table(image, 140, "<")],
                         [b"\0", b"PSP_GAME", b"SYSDIR", b"USRDIR"])

    def test_an_empty_file_is_on_the_disc(self):
        image = tool.make_image("A program", "1.00", b"x", {"EMPTY.BIN": b"", "NEXT.BIN": b"n"})
        files = read_files(image, root_of(image))
        self.assertEqual(files["/PSP_GAME/USRDIR/EMPTY.BIN"], b"")
        self.assertEqual(files["/PSP_GAME/USRDIR/NEXT.BIN"], b"n")

    def test_refuses_names_and_numbers_of_files_that_do_not_fit(self):
        many = {f"FILE{at:04}.BIN": b"x" for at in range(40)}
        for files in [{"lower.bin": b""}, {"A/B.BIN": b""}, {"NAMELONGER.BIN": b""}, many]:
            with self.assertRaises(tool.DiscError):
                tool.make_image("a", "1.00", b"x", files)

    def test_the_parameters_have_the_title_and_the_version(self):
        image = tool.make_image("A title", "6.00")
        values = read_sfo(read_files(image, root_of(image))["/PSP_GAME/PARAM.SFO"])
        self.assertEqual((values["TITLE"], values["PSP_SYSTEM_VER"]), ("A title", "6.00"))
        self.assertEqual(values["CATEGORY"], "UG")

    def test_each_record_has_the_data_of_cd_xa(self):
        for name, flags, _, _, rest in read_folder(self.image, root_of(self.image)):
            self.assertEqual(len(rest), 14, name)
            self.assertEqual(rest[4:8], b"\x8d\x55UA" if flags & FOLDER else b"\x0d\x55UA", name)

    def test_the_path_tables_agree_with_the_folders(self):
        root = root_of(self.image)
        little, big = read_table(self.image, 140, "<"), read_table(self.image, 148, ">")
        self.assertEqual(little, big)
        self.assertEqual([(name, parent) for name, _, parent in little],
                         [(b"\0", 1), (b"PSP_GAME", 1), (b"SYSDIR", 2)])
        for _, start, parent in little:
            own, up = read_folder(self.image, start)[:2]
            self.assertEqual((own[2], up[2]), (start, little[parent - 1][1]))
        self.assertEqual(little[0][1], root)

    def test_refuses_a_bad_version_and_a_long_title(self):
        for title, version in [("a", "1.5"), ("a", "x.00"), ("a", "1.000"), ("", "1.00"), ("a" * 128, "1.00")]:
            with self.assertRaises(tool.DiscError):
                tool.make_image(title, version)


class CommandTest(unittest.TestCase):
    def run_tool(self, *arguments):
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            return tool.main([str(argument) for argument in arguments])

    def test_reads_the_program_and_the_files_from_the_host(self):
        with tempfile.TemporaryDirectory() as folder:
            program, data, out = (Path(folder, name) for name in ["test.elf", "data", "disc.iso"])
            program.write_bytes(b"program")
            data.mkdir()
            (data / "A.BIN").write_bytes(b"a")
            self.assertEqual(self.run_tool(out, "--program", program, "--files", data), 0)
            self.assertEqual(out.read_bytes(), tool.make_image(
                "Invented disc", "1.00", b"program", {"A.BIN": b"a"}))

    def test_writes_a_new_file_and_keeps_an_old_one(self):
        with tempfile.TemporaryDirectory() as folder:
            out = Path(folder, "disc.iso")
            self.assertEqual(self.run_tool(out, "--system-version", "6.00"), 0)
            image = out.read_bytes()
            self.assertEqual(image, tool.make_image("Invented disc", "6.00"))
            self.assertEqual(self.run_tool(out), 1)
            self.assertEqual(out.read_bytes(), image)


if __name__ == "__main__":
    unittest.main()
