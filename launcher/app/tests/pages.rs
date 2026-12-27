//! Draws each page without a display. With PAGES=FOLDER, the test keeps the pictures.

mod common;

use common::{Project, Shown};
use launcher::app::Page;
use launcher_core::sticks::Home;
use std::fs;

#[test]
fn each_page_draws_its_contents() {
    let project = Project::new("pages");
    let mut shown = Shown::new(&project);
    shown.picture("no-consoles");
    for console in ["PSP 1.50", "PSP 2.50"] {
        project.write(&format!("firmware/consoles/{console}/nand.bin"), b"");
        let version = &console.as_bytes()[4..];
        project.write(
            &format!("firmware/consoles/{console}/firmware-version"),
            version,
        );
    }
    project.write("firmware/consoles/Second try/stick.img", b"");
    let running = project.folder().join("firmware/consoles/PSP 2.50/lock");
    let emulator = fs::File::create(running).unwrap();
    emulator.try_lock().unwrap();

    let mut shown = Shown::new(&project);
    shown.picture("consoles");
    shown.act(|launcher, _| assert!(launcher.has_help("PSP 2.50")));
    // The settings come during the first run, but the person still needs the help.
    project.write("firmware/consoles/PSP 2.50/nand.changes", b"");
    shown.act(|launcher, _| {
        launcher.load();
        assert!(launcher.has_help("PSP 2.50"));
    });
    // A program that a different test starts can have a copy of the file for a moment.
    emulator.unlock().unwrap();
    shown.act(|launcher, _| {
        launcher.load();
        assert!(!launcher.has_help("PSP 2.50"));
    });
    shown.act(|launcher, _| launcher.show(Page::Discs));
    shown.picture("discs");
}

#[test]
fn one_file_makes_a_console() {
    let project = Project::new("setup");
    let updater = project.write("EBOOT.PBP", b"slow");
    let mut shown = Shown::new(&project);
    shown.act(|launcher, cx| launcher.open_wizard(None, cx));
    shown.picture("setup-file");
    shown.act(|launcher, cx| launcher.use_file(&updater, cx));
    shown.picture("setup-question");
    shown.act(|launcher, cx| launcher.answer(true, cx));
    shown.picture("setup-progress");
    assert!(!project.has("firmware/consoles/PSP 2.50/nand.bin"));
    shown.act(|launcher, cx| launcher.answer(true, cx));
    shown.picture("setup-ready");
    assert!(project.has("firmware/consoles/PSP 2.50/nand.bin"));
    // A second console gets a different name.
    shown.act(|launcher, cx| launcher.use_file(&updater, cx));
    assert!(project.has("firmware/consoles/PSP 2.50 2/setup-updater"));
}

#[test]
fn a_firmware_that_cannot_start_makes_no_console() {
    let project = Project::new("refused");
    let updater = project.write("EBOOT.PBP", b"new");
    let mut shown = Shown::new(&project);
    shown.act(|launcher, cx| launcher.use_file(&updater, cx));
    shown.picture("setup-refused");
    assert!(!project.has("firmware/consoles"));
}

#[test]
fn the_page_shows_the_absent_files_of_ark() {
    let project = Project::new("ark-page");
    let updater = project.write("EBOOT.PBP", b"ark");
    let folder = project.folder().join("empty");
    fs::create_dir(&folder).unwrap();
    let mut shown = Shown::new(&project);
    shown.act(|launcher, cx| launcher.use_file(&updater, cx));
    shown.act(|launcher, cx| launcher.use_file(&folder, cx));
    shown.picture("setup-ark-files");
    shown.act(|launcher, cx| launcher.use_file(&project.ark("ARK4"), cx));
    shown.act(|launcher, cx| launcher.answer(true, cx));
    shown.picture("setup-ark-ready");
    shown.act(|launcher, _| launcher.show(Page::Consoles));
    shown.picture("consoles-ark");
}

#[test]
fn a_setup_with_an_error_continues_in_the_same_folder() {
    let project = Project::new("error");
    let updater = project.write("EBOOT.PBP", b"absent");
    let mut shown = Shown::new(&project);
    shown.act(|launcher, cx| launcher.use_file(&updater, cx));
    shown.picture("setup-error");
    // The person installed the program.
    project.write("EBOOT.PBP", b"good");
    shown.act(|launcher, cx| launcher.open_wizard(Some("PSP 2.50".to_owned()), cx));
    shown.act(|launcher, cx| launcher.answer(true, cx));
    assert!(project.has("firmware/consoles/PSP 2.50/nand.bin"));
    assert!(!project.has("firmware/consoles/PSP 2.50 2"));
}

/// The first check must not start a setup with the path of the second file.
#[test]
fn the_last_of_two_files_makes_the_console() {
    let project = Project::new("two-files");
    let old = project.write("old/EBOOT.PBP", b"old");
    let new = project.write("new/EBOOT.PBP", b"slow");
    let mut shown = Shown::new(&project);
    shown.act(|launcher, cx| {
        launcher.use_file(&old, cx);
        launcher.use_file(&new, cx);
    });
    let consoles = project.consoles();
    assert_eq!(
        consoles,
        [project.folder().join("firmware/consoles/PSP 2.50")]
    );
    let path = fs::read_to_string(consoles[0].join("setup-updater")).unwrap();
    assert_eq!(path, new.to_str().unwrap());
}

/// The real tool makes the stick, and the PSP saves nothing here.
#[test]
fn a_program_goes_onto_a_new_stick_and_comes_back() {
    let project = Project::new("sticks");
    project.use_real_tools();
    project.write("firmware/consoles/PSP 1.50/nand.bin", b"");
    let program = project.write("Clock/EBOOT.PBP", b"program");
    let home = Home::Free("Memory Stick".to_owned());
    let mut shown = Shown::new(&project);
    shown.act(|launcher, _| launcher.show(Page::Sticks));
    shown.act(|launcher, cx| launcher.make_stick(None, Some(1024), cx));
    shown.picture("sticks");
    shown.act(|launcher, cx| launcher.open_folder(home.clone(), String::new(), cx));
    shown.act(|launcher, cx| launcher.add_files(vec![program], cx));
    shown.act(|launcher, cx| launcher.open_folder(home, "PSP/GAME".to_owned(), cx));
    shown.picture("stick-files");
    let computer = project.folder().to_owned();
    fs::create_dir(computer.join("copy")).unwrap();
    shown.act(|launcher, cx| {
        launcher.copy_out("PSP/GAME/Clock".to_owned(), &computer.join("copy"), cx);
    });
    let copy = fs::read(computer.join("copy/Clock/EBOOT.PBP")).unwrap();
    assert_eq!(copy, b"program");
}

/// A free stick has no lock, so the files of the job would come to the old place.
#[test]
fn a_stick_does_not_move_during_a_job() {
    let project = Project::new("busy");
    project.use_real_tools();
    project.write("firmware/consoles/PSP 1.50/nand.bin", b"");
    project.write("firmware/consoles/PSP 2.50/nand.bin", b"");
    project.write("firmware/consoles/PSP 2.50/stick.img", b"");
    project.write("firmware/consoles/PSP 2.50/menu.state", b"");
    let program = project.write("Clock/EBOOT.PBP", b"program");
    let home = Home::Free("Memory Stick".to_owned());
    let mut shown = Shown::new(&project);
    shown.act(|launcher, cx| launcher.make_stick(None, Some(1024), cx));
    shown.act(|launcher, cx| launcher.open_folder(home.clone(), String::new(), cx));
    // The job starts only after this function.
    shown.act(|launcher, cx| {
        launcher.add_files(vec![program], cx);
        launcher.take_out("PSP 2.50");
        launcher.give("Memory Stick", "PSP 1.50");
        launcher.delete_stick("Memory Stick");
        assert!(project.has("firmware/consoles/PSP 2.50/stick.img"));
        assert!(!project.has("firmware/consoles/PSP 1.50/stick.img"));
        assert!(project.has("firmware/sticks/Memory Stick.img"));
    });
    assert!(project.has("firmware/sticks/Memory Stick.changes"));
    shown.act(|launcher, _| launcher.give("Memory Stick", "PSP 1.50"));
    assert!(project.has("firmware/consoles/PSP 1.50/stick.changes"));
}

#[test]
fn the_page_tells_about_a_state_and_lost_files() {
    let project = Project::new("notes");
    project.use_real_tools();
    project.write("firmware/consoles/PSP 1.50/nand.bin", b"");
    project.write("firmware/consoles/PSP 1.50/menu.state", b"");
    project.write("firmware/sticks/Old.changes", b"");
    let mut shown = Shown::new(&project);
    shown.act(|launcher, _| launcher.show(Page::Sticks));
    shown.act(|launcher, cx| launcher.make_stick(None, Some(1024), cx));
    shown.act(|launcher, _| launcher.give("Memory Stick", "PSP 1.50"));
    shown.picture("stick-lost");
    let home = Home::Console("PSP 1.50".to_owned());
    shown.act(|launcher, cx| launcher.open_folder(home, String::new(), cx));
    shown.picture("stick-state");
}
