//! Makes the pictures of docs/use-the-app.md. All names in them are invented.

mod common;
#[path = "../../core/tests/common/disc.rs"]
mod disc;

use common::{Project, Shown};
use launcher::app::Page;
use launcher_core::sticks::Home;
use std::fs::File;

#[test]
fn a_picture_shows_the_page_for_the_updater() {
    let project = Project::new("guide-new");
    let mut shown = Shown::with_height(&project, 330.0);
    shown.act(|launcher, cx| launcher.open_wizard(None, cx));
    shown.picture("app-new-console");
}

#[test]
fn a_picture_shows_the_page_for_the_folder_of_ark() {
    let project = Project::new("guide-ark");
    let updater = project.write("EBOOT.PBP", b"ark");
    let mut shown = Shown::with_height(&project, 290.0);
    shown.act(|launcher, cx| launcher.use_file(&updater, cx));
    shown.picture("app-ark-folder");
}

#[test]
fn a_picture_shows_the_first_run_of_a_console() {
    let project = Project::new("guide-consoles");
    for version in ["1.50", "2.50"] {
        let console = format!("firmware/consoles/PSP {version}");
        project.write(&format!("{console}/nand.bin"), b"");
        let file = format!("{console}/firmware-version");
        project.write(&file, version.as_bytes());
    }
    let running = project.folder().join("firmware/consoles/PSP 2.50/lock");
    let emulator = File::create(running).unwrap();
    emulator.try_lock().unwrap();
    let mut shown = Shown::with_height(&project, 465.0);
    shown.picture("app-consoles");
}

#[test]
fn a_picture_shows_the_files_of_a_stick() {
    let project = Project::new("guide-stick");
    project.use_real_tools();
    let game = project.write("contents/PSP/SAVEDATA/OWN00001/DATA.BIN", b"saved");
    let contents = project.folder().join("contents");
    assert!(game.starts_with(&contents));
    let mut shown = Shown::with_height(&project, 290.0);
    shown.act(|launcher, _| launcher.show(Page::Sticks));
    shown.act(|launcher, cx| launcher.make_stick(Some(contents), None, cx));
    let home = Home::Free("Memory Stick".to_owned());
    shown.act(|launcher, cx| launcher.open_folder(home, "PSP/SAVEDATA".to_owned(), cx));
    shown.picture("app-stick-files");
}

#[test]
fn a_picture_shows_the_discs() {
    let project = Project::new("guide-discs");
    for (title, version) in [("Our first disc", "1.50"), ("Our second disc", "2.50")] {
        let sfo = disc::param_sfo(&[("PSP_SYSTEM_VER", version), ("TITLE", title)]);
        project.write(&format!("firmware/games/{title}.iso"), &disc::iso(&sfo));
    }
    let mut shown = Shown::with_height(&project, 290.0);
    shown.act(|launcher, _| launcher.show(Page::Discs));
    shown.picture("app-discs");
}
