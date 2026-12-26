//! The wizard with the real tools/start.py. See docs/launcher.md#trial-with-the-real-setup

mod common;

use common::{Project, Shown};
use std::path::PathBuf;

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
    for number in 0..MOST_QUESTIONS {
        shown.picture(&format!("real-setup-{number}"));
        shown.act(|launcher, cx| launcher.answer(true, cx));
    }
    shown.picture("real-setup-end");
    let consoles = project.consoles();
    assert_eq!(consoles.len(), 1);
    assert!(consoles[0].join("nand.bin").is_file());
    assert!(consoles[0].join("stick.img").is_file());
}
