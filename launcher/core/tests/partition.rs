mod common;

use common::Folder;
use launcher_core::partition::{Error, StickFiles};
use std::{
    fs,
    io::{Read, Seek, SeekFrom, Write},
};

const SECTOR: usize = 512;
const FIRST: usize = 8;
const COUNT: usize = 32;

/// One partition, and one free sector after it. The bytes tell their sector.
fn image() -> Vec<u8> {
    let mut image: Vec<u8> = (0..(FIRST + COUNT + 1) * SECTOR)
        .map(|at| (at / SECTOR) as u8)
        .collect();
    image[446..512].fill(0);
    image[450] = 0x06;
    image[454] = FIRST as u8;
    image[458] = COUNT as u8;
    image[510..512].copy_from_slice(b"\x55\xaa");
    image
}

fn stick() -> (Folder, StickFiles) {
    let folder = Folder::new();
    let files = StickFiles::new(
        &folder.write("stick.img", &image()),
        &folder.path().join("stick.changes"),
    );
    (folder, files)
}

#[test]
fn a_read_starts_at_the_partition() {
    let (_folder, files) = stick();
    let mut partition = files.open().unwrap();
    let mut bytes = Vec::new();
    partition.read_to_end(&mut bytes).unwrap();
    assert!(bytes == image()[FIRST * SECTOR..(FIRST + COUNT) * SECTOR]);
}

#[test]
fn a_write_goes_into_the_changes_and_not_into_the_image() {
    let (folder, files) = stick();
    let mut partition = files.open().unwrap();
    partition.seek(SeekFrom::Start(500)).unwrap();
    partition.write_all(&[0xAA; 600]).unwrap();
    partition.save().unwrap();

    let mut bytes = Vec::new();
    let mut again = files.open().unwrap();
    again.read_to_end(&mut bytes).unwrap();
    let mut expected = image()[FIRST * SECTOR..(FIRST + COUNT) * SECTOR].to_vec();
    expected[500..1100].fill(0xAA);
    assert!(bytes == expected);
    assert!(fs::read(folder.path().join("stick.img")).unwrap() == image());
}

#[test]
fn a_write_without_a_save_has_no_effect() {
    let (folder, files) = stick();
    files.open().unwrap().write_all(b"new").unwrap();
    assert!(!folder.path().join("stick.changes").exists());
}

#[test]
fn a_write_cannot_leave_the_partition() {
    let (_folder, files) = stick();
    let mut partition = files.open().unwrap();
    partition.seek(SeekFrom::End(-2)).unwrap();
    assert!(partition.write_all(b"long").is_err());
    assert!(partition.seek(SeekFrom::Current(-(1 << 20))).is_err());
}

#[test]
fn an_image_without_a_correct_partition_is_an_error() {
    let folder = Folder::new();
    let changes = folder.path().join("stick.changes");
    let (mut unsigned, mut empty, mut large) = (image(), image(), image());
    unsigned[510] = 0;
    empty[454] = 0;
    large[458] = 200;
    for (name, bytes) in [("unsigned", unsigned), ("empty", empty), ("large", large)] {
        let path = folder.write(name, &bytes);
        let result = StickFiles::new(&path, &changes).open();
        assert!(matches!(result, Err(Error::NoPartition)), "{name}");
    }
}

#[test]
fn the_changes_of_a_different_image_are_an_error() {
    let (folder, files) = stick();
    let mut partition = files.open().unwrap();
    partition.write_all(b"new").unwrap();
    partition.save().unwrap();
    let mut other = image();
    other[FIRST * SECTOR] ^= 1;
    folder.write("stick.img", &other);
    assert!(matches!(files.open(), Err(Error::Files(_))));
}
