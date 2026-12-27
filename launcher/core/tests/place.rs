mod common;

use common::Folder;
use launcher_core::place::Place;
use std::{path::Path, process::Command};

#[test]
fn the_app_finds_the_project_above_its_own_file() {
    let folder = Folder::new();
    folder.write("tools/start.py", b"");
    let app = folder.write("launcher/target/release/app", b"");
    let place = Place::above(&app).unwrap();
    assert_eq!(place.consoles(), folder.path().join("firmware/consoles"));
    // The folder for temporary files can itself be in a project.
    assert!(Place::above(Path::new("/no project/app")).is_none());
}

#[test]
fn the_setup_gets_the_folder_of_ark_only_if_there_is_one() {
    let folder = Folder::new();
    folder.write("tools/start.py", b"");
    let place = Place::above(folder.path()).unwrap();
    let (updater, ark) = (Path::new("/E.PBP"), Path::new("/ARK4"));
    let last = |command: Command, count: usize| {
        let all: Vec<_> = command.get_args().map(ToOwned::to_owned).collect();
        all[all.len() - count..].to_vec()
    };
    assert_eq!(last(place.check(updater, None), 2), ["--check", "/E.PBP"]);
    let with_ark = ["--ark", "/ARK4", "/E.PBP"];
    assert_eq!(last(place.check(updater, Some(ark)), 3), with_ark);
    assert_eq!(last(place.setup(updater, Some(ark), "PSP"), 3), with_ark);
    let without = last(place.setup(updater, None, "PSP"), 3);
    assert_eq!(without[0], "--console");
}

#[test]
fn the_commands_use_the_folder_of_the_console() {
    let folder = Folder::new();
    folder.write("tools/start.py", b"");
    let place = Place::above(folder.path()).unwrap();
    let command = place.emulator("My PSP", None);
    let arguments: Vec<_> = command
        .get_args()
        .map(|a| a.to_str().unwrap().to_owned())
        .collect();
    let console = folder.path().join("firmware/consoles/My PSP");
    assert_eq!(arguments, ["--console", console.to_str().unwrap()]);
    assert_eq!(command.get_program(), folder.path().join("target/fast/psp"));
    assert_eq!(command.get_current_dir(), Some(folder.path()));
}
