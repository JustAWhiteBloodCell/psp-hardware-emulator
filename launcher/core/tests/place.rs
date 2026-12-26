mod common;

use common::Folder;
use launcher_core::place::Place;
use std::path::Path;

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
