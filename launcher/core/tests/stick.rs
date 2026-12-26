//! The reader in tools/ examines each result, because it is not from fatfs.

mod common;

use common::Folder;
use launcher_core::{
    partition::StickFiles,
    stick::{self, Error},
};
use std::{
    collections::BTreeMap,
    fmt::Write,
    fs::{self, File},
    path::{Path, PathBuf},
    process::Command,
};

const FAT16: &str = "128";
const FAT32: &str = "4096";
const LONG: &str = "A long name with spaces, and more than one entry.txt";

struct Stick {
    folder: Folder,
    files: StickFiles,
}

impl Stick {
    /// The stick has one saved game.
    fn new(megabytes: &str) -> Self {
        let folder = Folder::new();
        folder.write("contents/PSP/SAVEDATA/GAME0/DATA.BIN", &large());
        let image = folder.path().join("stick.img");
        python(
            "../../tools/stick_image.py",
            &[
                &folder.path().join("contents"),
                &image,
                "--megabytes".as_ref(),
                megabytes.as_ref(),
            ],
        );
        let files = StickFiles::new(&image, &folder.path().join("stick.changes"));
        Self { folder, files }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    /// Each path with its contents in hexadecimal digits.
    fn read(&self) -> BTreeMap<String, String> {
        let output = python(
            "tests/read_stick.py",
            &[&self.path("stick.img"), &self.path("stick.changes")],
        );
        let lines = output.lines().map(|line| line.split_once('\t').unwrap());
        lines
            .map(|(path, hex)| (path.to_owned(), hex.to_owned()))
            .collect()
    }
}

fn python(script: &str, arguments: &[&Path]) -> String {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join(script);
    let output = Command::new("python3")
        .arg("-I")
        .arg(script)
        .args(arguments)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

/// More than one cluster.
fn large() -> Vec<u8> {
    (0..100_000_u32).map(|at| (at % 251) as u8).collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").unwrap();
        text
    })
}

fn add_and_delete(megabytes: &str) {
    let stick = Stick::new(megabytes);
    let image = File::open(stick.path("stick.img"))
        .unwrap()
        .metadata()
        .unwrap()
        .modified()
        .unwrap();
    stick.folder.write("Program/EBOOT.PBP", &large());
    stick.folder.write(&format!("Program/data/{LONG}"), b"text");
    stick::add(&stick.files, &[stick.path("Program")], "PSP/GAME").unwrap();
    let mut expected = BTreeMap::from([
        ("PSP/SAVEDATA/GAME0/DATA.BIN".to_owned(), hex(&large())),
        ("PSP/GAME/Program/EBOOT.PBP".to_owned(), hex(&large())),
        (format!("PSP/GAME/Program/data/{LONG}"), hex(b"text")),
    ]);
    assert!(stick.read() == expected, "after add");

    // A new program with a smaller file replaces the old one.
    stick.folder.write("Program/EBOOT.PBP", b"new");
    stick::add(
        &stick.files,
        &[stick.path("Program/EBOOT.PBP")],
        "PSP/GAME/Program",
    )
    .unwrap();
    expected.insert("PSP/GAME/Program/EBOOT.PBP".to_owned(), hex(b"new"));
    assert!(stick.read() == expected, "after replace");

    stick::delete(&stick.files, "PSP/GAME/Program").unwrap();
    expected.retain(|path, _| path.contains("SAVEDATA"));
    assert!(stick.read() == expected, "after delete");
    let after = fs::metadata(stick.path("stick.img"))
        .unwrap()
        .modified()
        .unwrap();
    assert_eq!(image, after);
}

#[test]
fn a_fat16_stick_gets_and_loses_a_program() {
    add_and_delete(FAT16);
}

#[test]
fn a_fat32_stick_gets_and_loses_a_program() {
    add_and_delete(FAT32);
}

#[test]
fn a_saved_game_comes_out_of_the_stick() {
    let stick = Stick::new(FAT16);
    let out = stick.path("GAME0");
    stick::get(&stick.files, "PSP/SAVEDATA/GAME0", &out).unwrap();
    assert!(fs::read(out.join("DATA.BIN")).unwrap() == large());
    // The copy never replaces a file of the person.
    assert!(stick::get(&stick.files, "PSP/SAVEDATA/GAME0", &out).is_err());
}

#[test]
fn the_list_starts_with_the_folders() {
    let stick = Stick::new(FAT16);
    let sources = [
        stick.folder.write("a.txt", b"12345"),
        stick.folder.write("Z/b.txt", b""),
    ];
    stick::add(&stick.files, &[sources[0].clone(), stick.path("Z")], "").unwrap();
    let list = stick::list(&stick.files, "").unwrap();
    let names: Vec<_> = list
        .iter()
        .map(|entry| (entry.name.as_str(), entry.is_folder))
        .collect();
    assert_eq!(names, [("PSP", true), ("Z", true), ("a.txt", false)]);
    assert_eq!(list[2].size, 5);
}

#[test]
fn a_full_stick_keeps_its_old_contents() {
    let stick = Stick::new(FAT16);
    let small = stick.folder.write("small.txt", b"small");
    stick::add(&stick.files, std::slice::from_ref(&small), "").unwrap();
    let before = fs::read(stick.path("stick.changes")).unwrap();
    File::create(stick.path("huge"))
        .unwrap()
        .set_len(140 << 20)
        .unwrap();
    let result = stick::add(&stick.files, &[small, stick.path("huge")], "PSP");
    assert!(matches!(result, Err(Error::Full)), "{result:?}");
    assert!(fs::read(stick.path("stick.changes")).unwrap() == before);
}

#[test]
fn the_changes_from_before_the_app_stay_in_a_copy() {
    let stick = Stick::new(FAT16);
    let file = stick.folder.write("a.txt", b"a");
    let copy = stick.path("stick.changes.first");
    stick::add(&stick.files, std::slice::from_ref(&file), "").unwrap();
    assert!(!copy.exists(), "there was no old file");
    let first = fs::read(stick.path("stick.changes")).unwrap();
    for folder in ["B", "C"] {
        stick::add(&stick.files, std::slice::from_ref(&file), folder).unwrap();
        assert!(fs::read(&copy).unwrap() == first);
    }
}

#[test]
fn a_new_stick_has_empty_folders_for_programs_and_saved_games() {
    let stick = Stick::new(FAT16);
    assert!(matches!(stick::list(&stick.files, "PSP/GAME"), Ok(list) if list.is_empty()));
    assert!(matches!(
        stick::list(&stick.files, "PSP/PHOTO"),
        Err(Error::Io(_))
    ));
}
