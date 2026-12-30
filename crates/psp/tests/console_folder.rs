//! The option `--console`, which finds all files of one console in its folder.

#[path = "program/temporary.rs"]
mod temporary;

use psp::console_folder::{ConsoleFolder, take_boot_rom};
use std::{fs, thread, time::Duration};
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
    open_with(place, None)
}

fn open_with(place: &Temporary, boot_rom: Option<&str>) -> Result<ConsoleFolder, String> {
    let folder = format!("{}/console", place.text());
    ConsoleFolder::open(place.path(), &folder, boot_rom).map_err(|error| error.to_string())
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

/// The window goes away before the program wrote its files, and the user starts it again.
#[test]
fn a_new_start_waits_for_the_end_of_the_first_program() {
    let place = make("console-wait", &["nand.bin"]);
    let first = open(&place).unwrap();
    thread::scope(|scope| {
        scope.spawn(|| {
            thread::sleep(Duration::from_millis(200));
            drop(first);
        });
        assert!(open(&place).is_ok());
    });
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

#[test]
fn a_different_boot_rom_replaces_only_this_file() {
    let place = make("console-boot-rom", &["nand.bin"]);
    fs::remove_file(place.path().join("bootrom/build/bootrom.bin")).unwrap();
    let dump = format!("{}/dump.bin", place.text());
    fs::write(&dump, [0; 4096]).unwrap();
    let folder = open_with(&place, Some(&dump)).unwrap();
    let start = place.text();
    let nand = format!("{start}/console/nand.bin");
    let keys = format!("{start}/firmware/keys.txt");
    assert_eq!(*folder.files(), [dump, nand, keys]);
}

/// A dump that is not complete stops the first program of the firmware without a clear reason.
#[test]
fn a_different_boot_rom_must_exist_and_have_the_size_of_the_memory() {
    let place = make("console-boot-rom-size", &["nand.bin"]);
    let dump = format!("{}/dump.bin", place.text());
    let error = open_with(&place, Some(&dump)).err().unwrap();
    assert!(error.contains("dump.bin does not exist"), "{error}");
    for size in [0, 4095, 4097] {
        fs::write(&dump, vec![0; size]).unwrap();
        let error = open_with(&place, Some(&dump)).err().unwrap();
        let expected = format!("dump.bin has {size} bytes, and a boot ROM has 4096");
        assert!(error.contains(&expected), "{error}");
    }
}

#[test]
fn the_boot_rom_can_be_at_each_place_in_the_options() {
    for (options, others) in [
        (vec!["--boot-rom", "a", "--disc", "b"], vec!["--disc", "b"]),
        (vec!["--disc", "b", "--boot-rom", "a"], vec!["--disc", "b"]),
    ] {
        assert_eq!(take_boot_rom(&options).unwrap(), (Some("a"), others));
    }
    let others = ["--disc", "b"];
    assert_eq!(take_boot_rom(&others).unwrap(), (None, others.to_vec()));
}

#[test]
fn the_boot_rom_needs_one_file() {
    for options in [&["--boot-rom"][..], &["--boot-rom", "a", "--boot-rom", "b"]] {
        let error = take_boot_rom(options).unwrap_err().to_string();
        assert_eq!(error, "use --boot-rom one time, with one file");
    }
}
