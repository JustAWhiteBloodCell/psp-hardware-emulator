//! The option `--console`, which finds all files of one console in its folder.

#[path = "program/temporary.rs"]
mod temporary;

use psp::console_folder::ConsoleFolder;
use std::fs;
use temporary::Temporary;

/// A place with the common files, and a folder with these files of a console.
fn make(name: &str, names: &[&str]) -> Temporary {
    let place = Temporary::new(name);
    for folder in ["bootrom/build", "firmware", "console"] {
        fs::create_dir_all(place.path().join(folder)).unwrap();
    }
    let common = ["bootrom/build/bootrom.bin", "firmware/keys.txt"].map(str::to_owned);
    let names = names.iter().map(|name| format!("console/{name}"));
    for name in common.into_iter().chain(names) {
        fs::write(place.path().join(name), "data").unwrap();
    }
    place
}

fn open(place: &Temporary) -> Result<ConsoleFolder, String> {
    let folder = format!("{}/console", place.text());
    ConsoleFolder::open(place.path(), &folder).map_err(|error| error.to_string())
}

fn refuse(place: &Temporary) -> String {
    open(place).err().expect("the folder is not refused")
}

#[test]
fn the_folder_gives_the_files_and_the_options_of_a_player() {
    let place = make("console-full", &["nand.bin", "stick.img"]);
    let folder = open(&place).unwrap();
    let start = place.text();
    let files = [
        "bootrom/build/bootrom.bin",
        "console/nand.bin",
        "firmware/keys.txt",
    ];
    assert_eq!(*folder.files(), files.map(|file| format!("{start}/{file}")));
    let options = format!(
        "--window --add-closed-time --nand-changes {start}/console/nand.changes \
         --syscon-state {start}/console/syscon --menu-state {start}/console/menu.state \
         --memory-stick {start}/console/stick.img \
         --memory-stick-changes {start}/console/stick.changes"
    );
    assert_eq!(folder.options().join(" "), options);
}

#[test]
fn a_console_can_have_no_stick() {
    let place = make("console-alone", &["nand.bin"]);
    let options = open(&place).unwrap().options().join(" ");
    assert!(options.contains("--menu-state"), "{options}");
    assert!(!options.contains("--memory-stick"), "{options}");
}

/// Without this, the game does not find its data, and the player does not know why.
#[test]
fn changes_of_a_stick_without_its_image_are_an_error() {
    let place = make("console-lost-stick", &["nand.bin", "stick.changes"]);
    let error = refuse(&place);
    assert!(
        error.contains("console/stick.img does not exist"),
        "{error}"
    );
}

/// Two programs with one folder write over the data of each other.
#[test]
fn a_folder_in_use_is_an_error_until_the_first_program_ends() {
    let place = make("console-in-use", &["nand.bin"]);
    let first = open(&place).unwrap();
    let error = refuse(&place);
    assert!(
        error.contains("console is in use by a different program"),
        "{error}"
    );
    drop(first);
    assert!(open(&place).is_ok());
}

#[test]
fn an_absent_file_is_an_error_that_names_it_and_the_page() {
    for file in [
        "console/nand.bin",
        "firmware/keys.txt",
        "bootrom/build/bootrom.bin",
    ] {
        let place = make("console-absent", &["nand.bin"]);
        fs::remove_file(place.path().join(file)).unwrap();
        let error = refuse(&place);
        assert!(error.contains(&format!("{file} does not exist")), "{error}");
        assert!(error.contains("docs/playing.md"), "{error}");
    }
}

#[test]
fn an_absent_folder_is_an_error_that_names_only_the_folder() {
    let place = make("console-no-folder", &[]);
    fs::remove_dir(place.path().join("console")).unwrap();
    let error = refuse(&place);
    assert!(error.contains("console does not exist"), "{error}");
}
