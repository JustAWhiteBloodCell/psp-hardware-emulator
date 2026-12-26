//! Uses the app only with clicks, keys and selected files. See docs/launcher.md#tests

mod common;
#[path = "../../core/tests/common/disc.rs"]
mod disc;

use common::Project;
use gpui::{Modifiers, TestAppContext, VisualTestContext, px, size};
use launcher::app::Launcher;
use launcher_core::place::Place;
use std::{fs, os::unix::fs::PermissionsExt, path::Path, thread, time::Duration};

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
        let path = path.to_owned();
        self.0.simulate_path_prompt_response(|_| Some(vec![path]));
        self.0.run_until_parked();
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
    window.click(&["Show the files", "Programs", "Add a file"]);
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
    window.click(&["Delete", "Delete it", "Add a folder"]);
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
