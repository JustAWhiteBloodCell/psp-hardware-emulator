//! The wizard with the real tools/start.py. See docs/launcher.md#trial-with-the-real-setup

mod common;

use common::{Project, Shown};
use std::{
    fs,
    path::{Path, PathBuf},
};

const MOST_QUESTIONS: usize = 3;

/// The test permits the network for each question.
#[test]
#[ignore = "it needs an updater, the network and some minutes"]
fn the_real_setup_makes_a_console() {
    let variable = |name| PathBuf::from(std::env::var_os(name).expect(name));
    let project = Project::existing(variable("CLONE"));
    let updater = variable("UPDATER");
    let mut shown = Shown::new(&project);
    shown.act(|launcher, cx| launcher.use_file(&updater, cx));
    let ark = std::env::var_os("ARK").map(PathBuf::from);
    if let Some(ark) = &ark {
        give_ark(&mut shown, &project, ark);
    }
    for number in 0..MOST_QUESTIONS {
        shown.picture(&format!("real-setup-{number}"));
        shown.act(|launcher, cx| launcher.answer(true, cx));
    }
    shown.picture("real-setup-end");
    let consoles = project.consoles();
    assert_eq!(consoles.len(), 1);
    assert!(consoles[0].join("nand.bin").is_file());
    assert!(consoles[0].join("stick.img").is_file());
    assert_eq!(consoles[0].join("custom-firmware").is_file(), ark.is_some());
}

/// Gives a folder without the files first, to see the real list of the absent names.
fn give_ark(shown: &mut Shown, project: &Project, ark: &Path) {
    let empty = project.folder().join("firmware/empty");
    fs::create_dir_all(&empty).unwrap();
    shown.picture("real-setup-ark");
    shown.act(|launcher, cx| launcher.use_file(&empty, cx));
    shown.picture("real-setup-absent");
    assert!(!project.has("firmware/consoles"));
    shown.act(|launcher, cx| launcher.use_file(ark, cx));
}
