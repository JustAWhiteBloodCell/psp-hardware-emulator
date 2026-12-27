mod common;

use common::Folder;
use launcher_core::{
    consoles::{Consoles, State},
    sticks::{Error, Home, Stick, Sticks},
};
use std::fs::{self, File};

/// The console "A" has a stick with changes. The console "B" has none.
fn sticks() -> (Folder, Sticks) {
    let folder = Folder::new();
    folder.write("consoles/A/nand.bin", b"");
    folder.write("consoles/A/stick.img", b"image");
    folder.write("consoles/A/stick.changes", b"saved game");
    folder.write("consoles/B/nand.bin", b"");
    let sticks = Sticks::new(
        &folder.path().join("consoles"),
        &folder.path().join("sticks"),
    );
    (folder, sticks)
}

fn homes(sticks: &Sticks) -> Vec<Home> {
    sticks
        .list()
        .unwrap()
        .into_iter()
        .map(|stick| stick.home)
        .collect()
}

fn in_console(name: &str) -> Home {
    Home::Console(name.to_owned())
}

fn free(name: &str) -> Home {
    Home::Free(name.to_owned())
}

#[test]
fn a_stick_goes_from_one_console_to_a_different_one_with_its_saved_games() {
    let (folder, sticks) = sticks();
    assert_eq!(
        sticks.list().unwrap(),
        [Stick {
            home: in_console("A"),
            size: 5
        }]
    );
    let name = sticks.take_out("A").unwrap();
    assert_eq!(homes(&sticks), [free("A")]);
    sticks.give(&name, "B").unwrap();
    assert_eq!(homes(&sticks), [in_console("B")]);
    let changes = fs::read(folder.path().join("consoles/B/stick.changes")).unwrap();
    assert_eq!(changes, b"saved game");
    assert!(!folder.path().join("consoles/A/stick.changes").exists());
}

#[test]
fn a_console_keeps_its_stick() {
    let (folder, sticks) = sticks();
    folder.write("sticks/new.img", b"");
    assert!(matches!(sticks.give("new", "A"), Err(Error::HasStick)));
    assert!(matches!(sticks.take_out("B"), Err(Error::NoStick)));
    assert_eq!(homes(&sticks), [in_console("A"), free("new")]);
}

#[test]
fn a_console_that_runs_does_not_lose_its_stick() {
    let (folder, sticks) = sticks();
    let lock = File::create(folder.path().join("consoles/A/lock")).unwrap();
    lock.try_lock().unwrap();
    assert!(matches!(sticks.take_out("A"), Err(Error::Console(_))));
    assert!(sticks.with_stick(&in_console("A"), |_| ()).is_err());
    assert_eq!(homes(&sticks), [in_console("A")]);
}

#[test]
fn a_copy_has_the_saved_games() {
    let (folder, sticks) = sticks();
    assert_eq!(sticks.duplicate(&in_console("A")).unwrap(), "A");
    assert_eq!(sticks.duplicate(&in_console("A")).unwrap(), "A 2");
    let changes = fs::read(folder.path().join("sticks/A 2.changes")).unwrap();
    assert_eq!(changes, b"saved game");
    sticks.delete("A").unwrap();
    assert_eq!(homes(&sticks), [in_console("A"), free("A 2")]);
    assert_eq!(
        fs::read_dir(folder.path().join("sticks")).unwrap().count(),
        2
    );
}

#[test]
fn saved_data_without_its_image_is_not_silent() {
    let (folder, sticks) = sticks();
    assert_eq!(sticks.without_image().unwrap().len(), 0);
    let free = folder.write("sticks/A.changes", b"saved game");
    let inside = folder.write("consoles/B/stick.changes", b"saved game");
    assert_eq!(sticks.without_image().unwrap(), [inside, free]);
}

#[test]
fn only_a_console_has_a_state_of_the_menu_bar() {
    let (folder, sticks) = sticks();
    folder.write("consoles/A/menu.state", b"");
    assert!(sticks.has_saved_state(&in_console("A")));
    assert!(!sticks.has_saved_state(&in_console("B")));
    assert!(!sticks.has_saved_state(&free("A")));
}

#[test]
fn a_new_name_moves_all_files_of_a_free_stick() {
    let (folder, sticks) = sticks();
    folder.write("sticks/old.img", b"image");
    folder.write("sticks/old.changes", b"saved game");
    folder.write("sticks/other.changes", b"");
    sticks.rename("old", "My games").unwrap();
    assert_eq!(homes(&sticks), [in_console("A"), free("My games")]);
    let changes = fs::read(folder.path().join("sticks/My games.changes")).unwrap();
    assert_eq!(changes, b"saved game");
    for name in ["", "../A", "other"] {
        let error = sticks.rename("My games", name);
        assert!(matches!(error, Err(Error::Console(_))), "{name}");
    }
    assert_eq!(homes(&sticks), [in_console("A"), free("My games")]);
}

/// The app can stop after the last step of the setup and before it removes these files.
#[test]
fn a_console_stays_complete_without_its_stick() {
    let (folder, sticks) = sticks();
    for console in ["A", "B"] {
        folder.write(&format!("consoles/{console}/setup-updater"), b"/EBOOT.PBP");
        folder.write(&format!("consoles/{console}/ark-path"), b"/ARK4");
    }
    sticks.take_out("A").unwrap();
    assert!(matches!(sticks.take_out("B"), Err(Error::NoStick)));
    let list = Consoles::new(&folder.path().join("consoles"))
        .list()
        .unwrap();
    let states: Vec<_> = list.iter().map(|console| console.state).collect();
    assert_eq!(states, [State::Idle, State::Incomplete]);
}
