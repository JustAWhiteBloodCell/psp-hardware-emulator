//! The stick page with a stick of the firmware. See docs/launcher.md#trial-with-real-sticks

mod common;

use common::{Project, Shown};
use launcher::app::Page;
use launcher_core::sticks::{Home, Sticks};
use std::path::PathBuf;

const PROGRAMS: &str = "PSP/GAME";

fn add_programs(shown: &mut Shown, home: &Home, sources: &[PathBuf], picture: &str) {
    shown.act(|launcher, _| launcher.show(Page::Sticks));
    shown.act(|launcher, cx| launcher.open_folder(home.clone(), String::new(), cx));
    shown.picture(&format!("{picture}-before"));
    shown.act(|launcher, cx| launcher.add_files(sources.to_vec(), cx));
    shown.act(|launcher, cx| launcher.open_folder(home.clone(), PROGRAMS.to_owned(), cx));
    shown.picture(&format!("{picture}-after"));
}

/// PROJECT has the consoles "old", with a used stick, and "new", without a stick.
#[test]
#[ignore = "it needs a stick that the firmware wrote"]
fn programs_go_onto_a_used_stick_and_a_new_one() {
    let variable = |name| PathBuf::from(std::env::var_os(name).expect(name));
    let project = Project::existing(variable("PROJECT"));
    let programs = variable("PROGRAM");
    let name = programs.file_name().unwrap().to_str().unwrap();
    let sources = [
        programs.clone(),
        programs.with_file_name(format!("{name}%")),
    ];
    let mut shown = Shown::new(&project);
    let used = Home::Console("old".to_owned());
    add_programs(&mut shown, &used, &sources, "used-stick");

    let new = Home::Free("Memory Stick".to_owned());
    shown.act(|launcher, cx| launcher.make_stick(None, Some(1024), cx));
    add_programs(&mut shown, &new, &sources, "new-stick");
    let firmware = project.folder().join("firmware");
    let store = Sticks::new(&firmware.join("consoles"), &firmware.join("sticks"));
    store.give("Memory Stick", "new").unwrap();
    assert!(project.has("firmware/consoles/new/stick.img"));
}
