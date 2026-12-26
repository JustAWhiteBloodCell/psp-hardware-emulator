//! Uses the app only with clicks, keys and selected files. See docs/launcher.md#tests

mod common;
#[path = "../../core/tests/common/disc.rs"]
mod disc;

use common::Project;
use gpui::{Modifiers, TestAppContext, VisualTestContext, px, size};
use launcher::app::Launcher;
use launcher_core::place::Place;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

struct Window(VisualTestContext);

impl Window {
    fn new(project: &Project) -> Self {
        let mut cx = TestAppContext::single();
        let place = Place::above(project.folder()).unwrap();
        let window = cx.open_window(size(px(960.0), px(640.0)), |_, cx| Launcher::new(place, cx));
        cx.run_until_parked();
        Self(VisualTestContext::from_window(window.into(), &cx))
    }

    /// Clicks each button in the middle. If two have the same text, it takes the last one.
    fn click(&mut self, names: &[&'static str]) {
        for name in names {
            let bounds = self.0.debug_bounds(name);
            let bounds = bounds.unwrap_or_else(|| panic!("there is no button \"{name}\""));
            self.0.simulate_click(bounds.center(), Modifiers::none());
            self.0.run_until_parked();
        }
    }

    /// Answers the dialog of the system.
    fn select(&mut self, path: &Path) {
        self.select_all(vec![path.to_owned()]);
    }

    fn select_all(&mut self, paths: Vec<PathBuf>) {
        self.0.simulate_path_prompt_response(|_| Some(paths));
        self.0.run_until_parked();
    }

    /// Writes a new name into the field in place of the old one.
    fn write(&mut self, old: &str, new: &str) {
        for _ in old.chars() {
            self.0.simulate_keystrokes("backspace");
        }
        self.0.simulate_input(new);
    }
}

fn console(project: &Project) {
    project.use_real_tools();
    project.write("firmware/consoles/PSP 1.50/nand.bin", b"");
}

#[test]
fn a_new_stick_goes_into_a_console() {
    let project = Project::new("click-stick");
    console(&project);
    let mut window = Window::new(&project);
    window.click(&["Memory Sticks", "New Memory Stick", "1 GB"]);
    assert!(project.has("firmware/sticks/Memory Stick.img"));
    window.click(&["More", "Put it in \"PSP 1.50\""]);
    assert!(project.has("firmware/consoles/PSP 1.50/stick.img"));
    assert!(!project.has("firmware/sticks/Memory Stick.img"));
    // The next stick gets the same name, and its menu is closed.
    window.click(&["New Memory Stick", "1 GB"]);
    assert_eq!(window.0.debug_bounds("Less"), None);
    window.click(&["Memory Sticks", "More", "Delete", "Delete it"]);
    window.click(&["More", "Take it out"]);
    assert!(project.has("firmware/sticks/PSP 1.50.img"));
}

#[test]
fn a_program_and_a_saved_game_go_to_their_places() {
    let project = Project::new("click-files");
    console(&project);
    let saved = project.write("contents/PSP/SAVEDATA/OWN00001/DATA.BIN", b"saved");
    let program = project.write("Clock/EBOOT.PBP", b"program");
    let mut window = Window::new(&project);
    window.click(&["Memory Sticks", "New Memory Stick", "Select a folder"]);
    window.select(&project.folder().join("contents"));
    window.click(&["Show the files", "Programs", "Add files"]);
    window.select(&program);
    window.click(&["Copy to the computer"]);
    let copy = project.folder().join("copy");
    fs::create_dir(&copy).unwrap();
    window.select(&copy);
    assert_eq!(fs::read(copy.join("Clock/EBOOT.PBP")).unwrap(), b"program");
    window.click(&["Saved games", "Copy to the computer"]);
    window.select(&copy);
    let data = fs::read(copy.join("OWN00001/DATA.BIN")).unwrap();
    assert_eq!(data, fs::read(saved).unwrap());
    // The saved game comes back.
    window.click(&["Delete", "Delete it", "Add folders"]);
    window.select(&copy.join("OWN00001"));
    window.click(&["Open", "Copy to the computer"]);
    window.select(&copy);
    assert_eq!(fs::read(copy.join("DATA.BIN")).unwrap(), data);
    window.click(&["All Memory Sticks", "More", "Make a backup copy"]);
    assert!(project.has("firmware/sticks/Memory Stick 2.img"));
}

#[test]
fn a_copy_of_a_console_comes_and_goes() {
    let project = Project::new("click-console");
    console(&project);
    let mut window = Window::new(&project);
    window.click(&["More", "Duplicate"]);
    assert!(project.has("firmware/consoles/PSP 1.50 2/nand.bin"));
    window.click(&["More", "Delete", "Keep it"]);
    assert!(project.has("firmware/consoles/PSP 1.50 2/nand.bin"));
    window.click(&["Delete", "Delete it"]);
    assert!(!project.has("firmware/consoles/PSP 1.50 2"));
    assert!(project.has("firmware/consoles/PSP 1.50/nand.bin"));
}

/// A small script takes the place of the emulator.
#[test]
fn a_disc_starts_in_the_console() {
    let project = Project::new("click-disc");
    console(&project);
    let emulator = project.write("target/fast/psp", b"#!/bin/sh\necho \"$4\" > started\n");
    fs::set_permissions(emulator, fs::Permissions::from_mode(0o755)).unwrap();
    let sfo = disc::param_sfo(&[("PSP_SYSTEM_VER", "1.50"), ("TITLE", "Our disc")]);
    let iso = project.write("disc.iso", &disc::iso(&sfo));
    let mut window = Window::new(&project);
    window.click(&["Discs", "Add a disc"]);
    window.select(&iso);
    window.click(&["Play"]);
    let started = project.folder().join("started");
    let text = || fs::read_to_string(&started).unwrap_or_default();
    for _ in 0..100 {
        if text().ends_with('\n') {
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(text().trim(), iso.to_str().unwrap());
}

#[test]
fn a_console_and_a_stick_get_a_new_name() {
    let project = Project::new("click-name");
    console(&project);
    project.write("firmware/consoles/Old/nand.bin", b"");
    let mut window = Window::new(&project);
    // The last console in the list is "PSP 1.50". The first name is in use.
    window.click(&["More", "Change the name"]);
    window.write("PSP 1.50", "Old");
    window.click(&["Save"]);
    assert!(project.has("firmware/consoles/PSP 1.50/nand.bin"));
    window.write("Old", "Zoo 2");
    window.click(&["Save"]);
    assert!(project.has("firmware/consoles/Zoo 2/nand.bin"));
    assert!(!project.has("firmware/consoles/PSP 1.50"));

    window.click(&["Memory Sticks", "New Memory Stick", "1 GB"]);
    window.click(&["More", "Change the name"]);
    window.write("Memory Stick", "My games");
    window.0.simulate_keystrokes("enter");
    assert!(project.has("firmware/sticks/My games.img"));
    assert!(!project.has("firmware/sticks/Memory Stick.img"));
}

#[test]
fn two_folders_of_a_program_go_onto_a_stick_together() {
    let project = Project::new("click-two");
    console(&project);
    let folders = ["COLORS", "COLORS%"].map(|name| {
        let file = project.write(&format!("{name}/EBOOT.PBP"), name.as_bytes());
        file.parent().unwrap().to_owned()
    });
    let mut window = Window::new(&project);
    window.click(&["Memory Sticks", "New Memory Stick", "1 GB"]);
    window.click(&["Show the files", "Programs", "Add folders"]);
    window.select_all(folders.to_vec());
    // The last one in the list is the package.
    window.click(&["Copy to the computer"]);
    let copy = project.folder().join("copy");
    fs::create_dir(&copy).unwrap();
    window.select(&copy);
    let last = fs::read(copy.join("COLORS%/EBOOT.PBP")).unwrap();
    assert_eq!(last, b"COLORS%");
    window.click(&["Delete", "Delete it", "Copy to the computer"]);
    window.select(&copy);
    let first = fs::read(copy.join("COLORS/EBOOT.PBP")).unwrap();
    assert_eq!(first, b"COLORS");
}

#[test]
fn the_app_tells_that_each_console_has_a_stick() {
    let project = Project::new("click-full");
    console(&project);
    let mut window = Window::new(&project);
    window.click(&["Memory Sticks", "New Memory Stick", "1 GB", "More"]);
    assert_eq!(window.0.debug_bounds("no place"), None);
    window.click(&["Put it in \"PSP 1.50\""]);
    window.click(&["New Memory Stick", "1 GB", "More"]);
    assert!(window.0.debug_bounds("no place").is_some());
}
