mod common;

use common::Folder;
use launcher_core::placement::folder_for;
use std::path::Path;

#[test]
fn a_package_gets_its_own_folder() {
    let package = Path::new("/home/me/Clock/eboot.pbp");
    for open in ["", "PSP/GAME"] {
        assert_eq!(folder_for(package, open), "PSP/GAME/Clock");
    }
    assert_eq!(folder_for(Path::new("/EBOOT.PBP"), ""), "PSP/GAME/PROGRAM");
    // The person opened a folder for it.
    assert_eq!(folder_for(package, "PSP/GAME/Own"), "PSP/GAME/Own");
}

#[test]
fn each_other_file_goes_into_the_open_folder() {
    assert_eq!(
        folder_for(Path::new("/a/photo.jpg"), "PSP/PHOTO"),
        "PSP/PHOTO"
    );
    assert_eq!(folder_for(Path::new("/a/program"), "PSP/GAME"), "PSP/GAME");
}

#[test]
fn the_folder_of_a_program_goes_to_the_programs() {
    let folder = Folder::new();
    folder.write("COLORS%/EBOOT.PBP", b"");
    folder.write("Pictures/1.png", b"");
    let program = folder.path().join("COLORS%");
    assert_eq!(folder_for(&program, ""), "PSP/GAME");
    assert_eq!(folder_for(&program, "PSP/GAME/Tools"), "PSP/GAME/Tools");
    assert_eq!(folder_for(&folder.path().join("Pictures"), ""), "");
}
