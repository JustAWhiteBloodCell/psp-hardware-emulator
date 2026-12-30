#!/usr/bin/env python3
"""Tests for disk_target.py. The disks are invented, and no test opens a real one."""
import os
import stat
import sys
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import disk_target as tool


def part(name="sdb1", **changes):
    return {"kname": name, "type": "part", "fstype": "vfat", "mountpoints": [None], **changes}


def disk(*parts, **changes):
    """A stick in a usual reader."""
    return {"kname": "sdb", "maj:min": "8:16", "type": "disk", "size": 2_000_000_000, "rm": True,
            "ro": False, "tran": "usb", "model": "Invented reader ", "log-sec": 512, "fstype": None,
            "mountpoints": [None], "children": list(parts or [part()]), **changes}


class ExamineTest(unittest.TestCase):
    def refuse(self, facts, text, **options):
        with self.assertRaisesRegex(tool.TargetError, text):
            tool.examine_disk(facts, **options)

    def test_accepts_a_stick_that_is_not_mounted(self):
        tool.examine_disk(disk())
        tool.examine_disk(disk(part(fstype=None)))

    def test_refuses_a_disk_that_is_not_removable(self):
        for bus in ("sata", "nvme", "virtio", None):
            self.refuse(disk(rm=False, tran=bus), "not a removable disk")
            self.refuse(disk(rm=False, tran=bus), "not a removable disk", accepts_fixed=True)

    def test_a_fixed_usb_reader_needs_the_option(self):
        self.refuse(disk(rm=False), "--fixed-reader")
        tool.examine_disk(disk(rm=False), accepts_fixed=True)
        tool.examine_disk(disk(rm=False, tran=None, kname="mspblk0"), accepts_fixed=True)

    def test_the_option_for_a_reader_does_not_permit_a_used_disk(self):
        self.refuse(disk(part(mountpoints=["/home"]), rm=False), "the system uses", accepts_fixed=True)

    def test_refuses_a_mounted_partition(self):
        for place in ("/media/ana/PSP", "/run/media/ana/PSP", "/mnt"):
            self.refuse(disk(part(), part("sdb2", mountpoints=[None, place])), "sdb2 is mounted.*Unmount")

    def test_refuses_a_disk_of_the_system(self):
        for place in ("/", "/home", "/boot/efi", "[SWAP]", "/data"):
            self.refuse(disk(part(mountpoints=[place])), "the system uses sdb1")
            self.refuse(disk(mountpoints=[place]), "the system uses sdb ")
        self.refuse(disk(part(mountpoints=["/media/ana/PSP", "/"])), "the system uses")

    def test_refuses_the_parts_of_a_different_use(self):
        for form in ("swap", "LVM2_member", "crypto_LUKS", "linux_raid_member", "ext4"):
            self.refuse(disk(part(fstype=form)), form)
            self.refuse(disk(fstype=form), form)
        self.refuse(disk(part(type="crypt", fstype=None)), "crypt")
        self.refuse(disk(part(children=[part("dm-0", type="lvm")])), "no Memory Stick")

    def test_refuses_a_disk_with_write_protection(self):
        self.refuse(disk(ro=True), "write protection")


class FindTest(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.top = Path(temporary.name)
        self.file = self.top / "stick.img"
        self.file.write_bytes(bytes(1024))

    def find_disk(self, facts):
        """The file takes the place of a disk."""
        with mock.patch.object(tool.stat, "S_ISREG", lambda _: False), \
                mock.patch.object(tool.stat, "S_ISBLK", lambda _: True):
            return tool.find_target(self.file, lambda _: facts)

    def test_finds_an_image(self):
        target, facts = tool.find_target(self.file)
        self.assertEqual((target.name, target.sectors, target.device, facts), ("stick.img", 2, None, None))

    def test_refuses_a_file_without_full_sectors(self):
        for size in (0, 511, 1025):
            self.file.write_bytes(bytes(size))
            with self.assertRaisesRegex(tool.TargetError, "full sectors"):
                tool.find_target(self.file)

    def test_refuses_a_folder(self):
        with self.assertRaisesRegex(tool.TargetError, "Give the disk, and not its folder"):
            tool.find_target(self.top)

    def test_finds_a_disk_with_its_name_and_model(self):
        target, _ = self.find_disk(disk())
        self.assertEqual((target.name, target.model, target.size, target.device),
                         ("sdb", "Invented reader", 2_000_000_000, "8:16"))
        self.assertEqual(self.find_disk(disk(model=None))[0].model, "model unknown")

    def test_refuses_a_partition(self):
        for kind in ("part", "loop", "crypt", "lvm", "raid1", "rom"):
            with self.assertRaisesRegex(tool.TargetError, "sdb1 is not a full disk"):
                self.find_disk(disk(kname="sdb1", type=kind))

    def test_refuses_a_disk_with_other_sectors(self):
        with self.assertRaisesRegex(tool.TargetError, "sectors of 512"):
            self.find_disk(disk(**{"log-sec": 4096}))

    def test_an_error_of_lsblk_stops_the_script(self):
        for answer in ({"side_effect": FileNotFoundError("lsblk")},
                       {"return_value": SimpleNamespace(stdout='{"blockdevices": []}')},
                       {"return_value": SimpleNamespace(stdout="no JSON")}):
            with mock.patch.object(tool.subprocess, "run", **answer), \
                    self.assertRaisesRegex(tool.TargetError, "lsblk cannot read"):
                tool.disk_facts("/dev/sdb")


class OpenTest(unittest.TestCase):
    """The kernel examines O_EXCL only for a disk, so the test examines the flags."""

    def open(self, target, writes, number=os.makedev(8, 16)):
        state = SimpleNamespace(st_rdev=number, st_mode=stat.S_IFBLK, st_size=0)
        with mock.patch.object(tool.os, "open", return_value=99) as opened, \
                mock.patch.object(tool.os, "close") as closed, \
                mock.patch.object(tool.os, "fstat", return_value=state):
            try:
                with tool.open_target(target, writes):
                    pass
            finally:
                closed.assert_called_once_with(99)
        return opened.call_args.args[1] & ~os.O_CLOEXEC

    def test_a_write_locks_the_disk(self):
        target = tool.disk_target(Path("/dev/sdb"), disk())
        self.assertEqual(self.open(target, writes=True), os.O_RDWR | os.O_EXCL)
        self.assertEqual(self.open(target, writes=False), os.O_RDONLY)

    def test_refuses_a_different_disk_with_the_same_name(self):
        target = tool.disk_target(Path("/dev/sdb"), disk())
        with self.assertRaisesRegex(tool.TargetError, "changed during the check"):
            self.open(target, writes=True, number=os.makedev(8, 32))


if __name__ == "__main__":
    unittest.main()
