//! Makes a console with 6.61 and an invented folder of ARK-4, only with clicks.

mod common;

use common::{Project, Window};
use std::fs;

const CONSOLE: &str = "firmware/consoles/PSP 6.61";

/// Opens the wizard and gives it the updater of 6.61.
fn window_with_updater(project: &Project) -> Window {
    let updater = project.write("EBOOT.PBP", b"ark");
    let mut window = Window::new(project);
    window.click(&["New console", "Select the file"]);
    window.select(&updater);
    window
}

fn text_of(project: &Project, name: &str) -> String {
    fs::read_to_string(project.folder().join(format!("{CONSOLE}/{name}"))).unwrap()
}

#[test]
fn a_console_with_6_61_needs_a_complete_folder_of_ark() {
    let project = Project::new("ark-new");
    let incomplete = project.write("incomplete/cipl_01g.bin", b"");
    let mut window = window_with_updater(&project);
    assert!(!window.shows("absent files"));
    window.click(&["Select the folder"]);
    window.select(incomplete.parent().unwrap());
    assert!(window.shows("absent files"));
    assert!(!project.has("firmware/consoles"));
    window.click(&["Select the folder"]);
    window.select(&project.ark("ARK4"));
    window.click(&["Yes"]);
    assert!(project.has(&format!("{CONSOLE}/nand.bin")));
    assert_eq!(text_of(&project, "custom-firmware"), "ARK-4");
    // The start of 6.61 has no blue page.
    assert!(window.shows("first start"));
    assert!(!window.shows("blue page"));
}

#[test]
fn a_dropped_folder_is_the_folder_of_ark() {
    let project = Project::new("ark-drop");
    let mut window = window_with_updater(&project);
    window.drop_file(&project.ark("ARK4"));
    window.click(&["Yes"]);
    assert!(project.has(&format!("{CONSOLE}/nand.bin")));
}

/// The tool refuses the folder for each other version.
#[test]
fn a_different_updater_does_not_use_the_folder() {
    let project = Project::new("ark-other");
    let other = project.write("other/EBOOT.PBP", b"good");
    let mut window = window_with_updater(&project);
    window.click(&["Select a different updater"]);
    window.select(&other);
    window.click(&["Yes"]);
    assert!(window.shows("blue page"));
    assert!(project.has("firmware/consoles/PSP 2.50/nand.bin"));
    // The folder was correct, and then the setup stopped.
    let mut window = window_with_updater(&project);
    window.drop_file(&project.ark("ARK4"));
    window.click(&["No"]);
    window.drop_file(&other);
    window.click(&["Yes"]);
    assert!(project.has("firmware/consoles/PSP 2.50 2/nand.bin"));
    assert!(!project.has(&format!("{CONSOLE}/nand.bin")));
}

#[test]
fn a_setup_that_stopped_continues_with_the_same_folder() {
    let project = Project::new("ark-continue");
    let ark = project.ark("ARK4");
    let mut window = window_with_updater(&project);
    window.click(&["Select the folder"]);
    window.select(&ark);
    window.click(&["No", "Close", "Continue the setup", "No", "Close"]);
    // Without the folder, the person selects it again.
    let moved = project.folder().join("moved");
    fs::rename(&ark, &moved).unwrap();
    window.click(&["Continue the setup", "Select the folder"]);
    window.select(&moved);
    window.click(&["Yes"]);
    assert!(project.has(&format!("{CONSOLE}/nand.bin")));
    assert!(!project.has("firmware/consoles/PSP 6.61 2"));
}

/// The folder can go away between the check and the setup.
#[test]
fn an_absent_folder_during_the_setup_asks_again() {
    let project = Project::new("ark-again");
    let ark = project.ark("ARK4");
    let mut window = window_with_updater(&project);
    window.drop_file(&ark);
    window.click(&["No"]);
    fs::remove_dir_all(&ark).unwrap();
    window.click(&["Try again"]);
    assert!(window.shows("absent files"));
    window.drop_file(&project.ark("ARK4"));
    window.click(&["Yes"]);
    // A complete console needs no folder.
    assert!(project.has(&format!("{CONSOLE}/nand.bin")));
}
