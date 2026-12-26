//! Draws each page without a display. With PAGES=FOLDER, the test keeps the pictures.

mod common;

use common::{Project, Shown};
use launcher::app::Page;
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
    assert!(project.has("firmware/consoles/PSP 2.50 2/updater-path"));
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
    let path = fs::read_to_string(consoles[0].join("updater-path")).unwrap();
    assert_eq!(path, new.to_str().unwrap());
}
