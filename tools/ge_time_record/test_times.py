"""Tests for times.py. All times here are invented."""

import struct
import subprocess
import sys
import tempfile
import unittest
import zlib
from pathlib import Path

import times
from times import DamagedFile, Shape

HERE = Path(__file__).resolve().parent


def record(name="flat", unit="pixel", work=1000, calls=(1, 2, 4, 8), time=None, late=0, lcd=1):
    """One case. `time` gives the microseconds for a number of calls and a repeat."""
    time = time or (lambda count, repeat: 20 + 100 * count)
    pairs = [value for repeat in range(times.REPEATS) for count in calls
             for value in (time(count, repeat), time(count, repeat) + late)]
    body = struct.pack("<24s8s5I4I40I", name.encode(), unit.encode(), work, 222, 111, lcd,
                       0x402010, *calls, *pairs)
    return body + struct.pack("<I", zlib.crc32(body))


def file(*records, version=1):
    start = struct.pack("<8s3I", b"PSPGETM\0", version, 0x06060010, 0x200000)
    return start + b"".join(records)


END = record("END", "", 0, (0,) * 4, lambda count, repeat: 0)


def only(data):
    [case] = times.read(data).cases
    return case


class ReaderTest(unittest.TestCase):
    def test_a_file_has_its_cases_in_sequence(self):
        found = times.read(file(record(), record("blended", lcd=0), END))
        self.assertTrue(found.is_complete)
        self.assertEqual((found.firmware, found.graphics_memory), (0x06060010, 0x200000))
        self.assertEqual([case.name for case in found.cases], ["flat", "blended"])
        self.assertEqual([case.has_picture for case in found.cases], [True, False])

    def test_a_case_keeps_each_single_time(self):
        case = only(file(record(time=lambda count, repeat: 10 * count + repeat, late=3), END))
        self.assertEqual(case.finish[2], (40, 41, 42, 43, 44))
        self.assertEqual(case.done[2], (43, 44, 45, 46, 47))

    def test_a_file_that_stops_keeps_its_complete_cases(self):
        good = file(record(), END)
        for size in (len(good) - 1, len(good) - len(END)):
            found = times.read(good[:size])
            self.assertFalse(found.is_complete)
            self.assertEqual(len(found.cases), 1)

    def test_a_damaged_file_is_an_error(self):
        changed = bytearray(file(record(), END))
        changed[60] ^= 1
        for data, reason in [(changed, "checksum"), (b"PSPGETM\0", "too short"),
                             (file(END, version=2), "this version")]:
            with self.assertRaisesRegex(DamagedFile, reason):
                times.read(bytes(data))


class LineTest(unittest.TestCase):
    def test_the_slope_is_the_cost_of_one_unit_and_the_start_is_the_fixed_time(self):
        line = times.fit(only(file(record(), END)))
        self.assertAlmostEqual(line.nanoseconds, 100)
        self.assertAlmostEqual(line.cycles, 11.1)
        self.assertAlmostEqual(line.start, 20)
        self.assertEqual((line.spread, line.shape), (0, Shape.LINE))

    def test_one_slow_repeat_changes_the_spread_and_not_the_slope(self):
        slow = lambda count, repeat: 20 + 100 * count + (50 if repeat == 3 else 0)
        line = times.fit(only(file(record(time=slow), END)))
        self.assertAlmostEqual(line.nanoseconds, 100)
        self.assertEqual((line.spread, line.shape), (50, Shape.LINE))

    def test_points_that_are_not_on_a_line_are_found(self):
        curve = lambda count, repeat: 100 * count + 20 * count * count
        self.assertEqual(times.fit(only(file(record(time=curve), END))).shape, Shape.CURVE)
        knee = lambda count, repeat: max(400, 100 * count)
        self.assertEqual(times.fit(only(file(record(time=knee), END))).shape, Shape.CURVE)

    def test_a_time_that_does_not_grow_has_no_cost(self):
        same = lambda count, repeat: 30 + repeat
        self.assertEqual(times.fit(only(file(record(time=same), END))).shape, Shape.NO_COST)

    def test_an_empty_list_has_only_a_start(self):
        empty = record("empty list", "list", 0, (0,) * 4, lambda count, repeat: 30 + repeat)
        line = times.fit(only(file(empty, END)))
        self.assertEqual((line.start, line.spread, line.shape), (32, 4, Shape.EMPTY))

    def test_a_finish_before_the_end_of_the_drawing_is_found(self):
        late = lambda count, repeat: 20 + 50 * count
        body = bytearray(record(time=late))
        pairs = [value for _ in range(5) for n in (1, 2, 4, 8) for value in (late(n, 0), 90 * n)]
        struct.pack_into("<40I", body, 68, *pairs)
        struct.pack_into("<I", body, len(body) - 4, zlib.crc32(bytes(body[:-4])))
        self.assertTrue(times.fit(only(file(bytes(body), END))).finish_is_early)
        self.assertFalse(times.fit(only(file(record(late=9), END))).finish_is_early)


class PredictionTest(unittest.TestCase):
    def test_a_scene_has_the_sum_and_the_slowest_stage(self):
        """Vertices: 2 us. Pixels: 3 us. Others: 1 us. The scene has them one after the other."""
        costs = {"v": 2.0, "p": 3.0, "o": 1.0}
        scene = [("vertex", "v", 1000), ("pixel", "p", 1000), ("other", "o", 1000)]
        self.assertEqual(times.predict(scene, costs), (6.0, 4.0))

    def test_an_absent_case_gives_no_prediction(self):
        self.assertIsNone(times.predict([("vertex", "v", 1)], {}))


class ProgramTest(unittest.TestCase):
    """The program runs on this computer with a model of the GE. test_program.c gives its costs."""

    PARTS = ("short", "vertices", "pixels", "textures", "clock")

    @classmethod
    def setUpClass(cls):
        cls.folder = tempfile.TemporaryDirectory()
        cls.program = Path(cls.folder.name) / "model"
        flags = ["-no-pie", "-O2", "-Wall", "-Wextra", "-Werror", f"-I{HERE}",
                 f"-I{HERE.parent / 'vfpu_record'}"]
        on_console = {HERE / "main.c", HERE / "console.c"}
        sources = [*sorted(set(HERE.glob("*.c")) - on_console),
                   HERE.parent / "vfpu_record" / "stream.c"]
        subprocess.run(["cc", *flags, *sources, "-lm", "-o", cls.program], check=True)
        cls.files = {part: times.read(cls.run_model(part).stdout) for part in cls.PARTS}

    @classmethod
    def tearDownClass(cls):
        cls.folder.cleanup()

    @classmethod
    def run_model(cls, *arguments):
        found = subprocess.run([cls.program, *arguments], capture_output=True, timeout=100)
        if found.returncode not in (0, 1):
            raise AssertionError(found.stderr.decode())
        return found

    def test_each_part_is_complete_and_each_case_has_its_own_name(self):
        for part, found in self.files.items():
            self.assertTrue(found.is_complete, part)
            names = [(case.name, case.cpu, case.bus, case.has_picture) for case in found.cases]
            self.assertEqual(len(names), len(set(names)), part)

    def test_the_first_part_is_not_long(self):
        self.assertLessEqual(len(self.files["short"].cases), 30)

    def test_the_smallest_list_is_long_enough_for_the_clock(self):
        for part, found in self.files.items():
            for case in found.cases:
                if case.work:
                    self.assertGreaterEqual(min(case.finish[0]), 500, (part, case.name))

    def test_each_case_is_on_a_line(self):
        for part, found in self.files.items():
            for case in found.cases:
                expected = Shape.LINE if case.work else Shape.EMPTY
                self.assertIs(times.fit(case).shape, expected, (part, case.name))

    def test_the_tool_finds_the_invented_costs(self):
        """The invented costs: 10 ns for a command, 40 for a vertex, 2 for a pixel."""
        costs = times.costs(self.files["short"])
        self.assertAlmostEqual(costs["no operation"], 10, delta=0.2)
        self.assertAlmostEqual(costs["vertex float"], 40, delta=1)
        self.assertAlmostEqual(costs["flat"], 2, delta=0.1)

    def test_the_scenes_have_the_amounts_of_the_prediction(self):
        """The model has no parallel parts, so the sum must be the time of the scene."""
        costs = times.costs(self.files["short"])
        for name, scene in times.SCENES.items():
            total, slowest = times.predict(scene, costs)
            self.assertAlmostEqual(costs[name] / 1000 / total, 1, delta=0.03, msg=name)
            self.assertLess(slowest, total)

    def test_only_the_part_for_the_clock_changes_the_clock(self):
        for part, found in self.files.items():
            clocks = {(case.cpu, case.bus) for case in found.cases}
            if part == "clock":
                self.assertEqual(clocks, {(222, 111), (333, 166), (333, 111), (222, 166)})
            else:
                self.assertEqual(clocks, {(222, 111)}, part)

    def test_a_clock_that_the_console_refuses_has_no_cases(self):
        found = times.read(self.run_model("clock", "-1", "1", "333").stdout)
        self.assertTrue(found.is_complete)
        self.assertEqual({(case.cpu, case.bus) for case in found.cases}, {(222, 111), (222, 166)})

    def test_the_pixel_shows_that_a_case_drew(self):
        """The model draws one pixel, with the depth test. The clear has its own color."""
        pixels = {case.name: case.pixel for part in ("short", "pixels", "vertices")
                  for case in self.files[part].cases}
        clear = pixels["clear all"]
        for name in ("empty list", "vertex float", "depth fails", "outside the screen"):
            self.assertEqual(pixels[name], clear, name)
        for name in ("flat", "depth passes", "side 8", "pixel scene 3D", "scene 3D", "scene 2D"):
            self.assertNotEqual(pixels[name], clear, name)

    def test_only_two_cases_have_no_picture(self):
        off = [case.name for found in self.files.values() for case in found.cases
               if not case.has_picture]
        self.assertEqual(off, ["flat", "8888"])

    def test_a_ge_that_stops_gives_a_file_that_is_not_complete(self):
        for lists in (0, 1, 40, 200):
            found = self.run_model("short", str(lists))
            self.assertEqual(found.returncode, 1)
            self.assertFalse(times.read(found.stdout).is_complete)

    def test_a_ge_without_time_ends_with_small_lists(self):
        found = times.read(self.run_model("short", "-1", "0").stdout)
        self.assertTrue(found.is_complete)
        for case in found.cases:
            self.assertIn(times.fit(case).shape, (Shape.NO_COST, Shape.EMPTY))
            self.assertLessEqual(case.calls[3], 8)


class CommandTest(unittest.TestCase):
    def test_the_command_shows_each_case_and_its_problems(self):
        curve = record("bent", time=lambda n, _: 100 * n + 20 * n * n)
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder, "a.bin")
            path.write_bytes(file(record(), curve))
            shown = subprocess.run([sys.executable, HERE / "times.py", path], capture_output=True,
                                   text=True)
        self.assertEqual(shown.returncode, 1)
        self.assertRegex(shown.stdout, r"flat +100\.000 ns/pixel +11\.10 +20\.0 +0\.0")
        self.assertRegex(shown.stdout, r"bent .*NOT ON A LINE")
        self.assertIn("NOT COMPLETE", shown.stdout)

    def test_the_command_finds_a_pixel_that_is_different_in_a_second_file(self):
        other = record("textured").replace(struct.pack("<I", 0x402010), struct.pack("<I", 7))
        other = other[:-4] + struct.pack("<I", zlib.crc32(other[:-4]))
        with tempfile.TemporaryDirectory() as folder:
            first, second = Path(folder, "a.bin"), Path(folder, "b.bin")
            first.write_bytes(file(record(), record("textured"), END))
            second.write_bytes(file(record(), other, END))
            for path, code, line in [(second, 1, "different pixels: textured"),
                                     (first, 0, "all pixels are equal")]:
                shown = subprocess.run([sys.executable, HERE / "times.py", first, "--pixels", path],
                                       capture_output=True, text=True)
                self.assertEqual(shown.returncode, code)
                self.assertIn(line, shown.stdout)


if __name__ == "__main__":
    unittest.main()
