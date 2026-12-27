mod common;

use common::Folder;
use launcher_core::consoles::{Console, Consoles, Error, State};
use std::{fs, fs::File, ops::ControlFlow, path::Path};

const GO_ON: fn(u64, u64) -> ControlFlow<()> = |_, _| ControlFlow::Continue(());

fn root_with(names: &[&str]) -> (Folder, Consoles) {
    let folder = Folder::new();
    for name in names {
        folder.write(&format!("{name}/nand.bin"), b"image");
    }
    let consoles = Consoles::new(folder.path());
    (folder, consoles)
}

fn names(consoles: &Consoles) -> Vec<String> {
    let list = consoles.list().unwrap();
    list.iter().map(|console| console.name.clone()).collect()
}

/// The emulator holds this lock while it runs.
fn run_emulator(folder: &Path) -> File {
    let file = File::create(folder.join("lock")).unwrap();
    file.try_lock().unwrap();
    file
}

#[test]
fn the_list_has_the_consoles_in_the_sequence_of_their_names() {
    let (folder, consoles) = root_with(&["b", "A", "c"]);
    folder.write("a file", b"");
    folder.write(".b.new/nand.bin", b"incomplete copy");
    assert_eq!(names(&consoles), ["A", "b", "c"]);
}

#[test]
fn an_absent_folder_has_no_consoles() {
    let folder = Folder::new();
    let consoles = Consoles::new(&folder.path().join("absent"));
    assert_eq!(consoles.list().unwrap(), []);
}

#[test]
fn the_list_tells_the_state_of_each_console() {
    let (folder, consoles) = root_with(&["idle", "running"]);
    folder.write("setup stopped/stick.img", b"");
    let _emulator = run_emulator(&folder.path().join("running"));
    let states: Vec<_> = consoles.list().unwrap().iter().map(|c| c.state).collect();
    assert_eq!(states, [State::Idle, State::Running, State::Incomplete]);
    assert!(!folder.path().join("idle/lock").exists());
}

#[test]
fn a_new_name_moves_the_folder() {
    let (folder, consoles) = root_with(&["old"]);
    consoles.rename("old", "My PSP").unwrap();
    assert_eq!(names(&consoles), ["My PSP"]);
    assert_eq!(
        fs::read(folder.path().join("My PSP/nand.bin")).unwrap(),
        b"image"
    );
}

#[test]
fn a_name_that_is_not_safe_is_an_error() {
    let (_folder, consoles) = root_with(&["old"]);
    let long = "a".repeat(65);
    for name in [
        "", " ", ".", "..", ".hidden", "a/b", "a\\b", "a\nb", "end ", "end.", &long,
    ] {
        assert!(
            matches!(consoles.rename("old", name), Err(Error::Name)),
            "{name:?}"
        );
        assert!(
            matches!(consoles.delete(name), Err(Error::Name)),
            "{name:?}"
        );
    }
    assert_eq!(names(&consoles), ["old"]);
}

#[test]
fn no_change_replaces_a_different_console() {
    let (folder, consoles) = root_with(&["a", "b"]);
    fs::create_dir(folder.path().join("empty")).unwrap();
    for name in ["b", "empty"] {
        assert!(matches!(consoles.rename("a", name), Err(Error::Exists)));
        assert!(matches!(
            consoles.duplicate("a", name, GO_ON),
            Err(Error::Exists)
        ));
    }
}

#[test]
fn a_console_that_runs_does_not_change() {
    let (folder, consoles) = root_with(&["a"]);
    let _emulator = run_emulator(&folder.path().join("a"));
    assert!(matches!(consoles.rename("a", "b"), Err(Error::Running)));
    assert!(matches!(
        consoles.duplicate("a", "b", GO_ON),
        Err(Error::Running)
    ));
    assert!(matches!(consoles.delete("a"), Err(Error::Running)));
    assert_eq!(names(&consoles), ["a"]);
}

#[test]
fn a_duplicate_has_all_files_but_not_the_lock() {
    let (folder, consoles) = root_with(&["a"]);
    folder.write("a/nand.changes", b"settings");
    folder.write("a/lock", b"");
    consoles.duplicate("a", "b", GO_ON).unwrap();
    let copy = folder.path().join("b");
    assert_eq!(fs::read(copy.join("nand.bin")).unwrap(), b"image");
    assert_eq!(fs::read(copy.join("nand.changes")).unwrap(), b"settings");
    assert_eq!(fs::read_dir(copy).unwrap().count(), 2);
}

#[test]
fn a_copy_that_the_person_stops_leaves_nothing() {
    let (folder, consoles) = root_with(&["a"]);
    let result = consoles.duplicate("a", "b", |_, _| ControlFlow::Break(()));
    assert!(matches!(result, Err(Error::Stopped)));
    // The folder "a" is the only entry.
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
}

#[test]
fn a_backup_can_come_back_as_a_console() {
    let (folder, consoles) = root_with(&["a"]);
    folder.write("a/stick.changes", b"saved game");
    let backups = Folder::new();
    let backup = consoles.back_up("a", &backups.path().join("a 2026-12-26"), GO_ON);
    backup.unwrap();
    consoles.delete("a").unwrap();
    consoles
        .restore(&backups.path().join("a 2026-12-26"), "a", GO_ON)
        .unwrap();
    assert_eq!(
        fs::read(folder.path().join("a/stick.changes")).unwrap(),
        b"saved game"
    );
}

#[test]
fn a_folder_without_an_image_is_not_a_backup() {
    let (_folder, consoles) = root_with(&[]);
    let other = Folder::new();
    other.write("photo", b"");
    assert!(matches!(
        consoles.restore(other.path(), "a", GO_ON),
        Err(Error::NoConsole)
    ));
}

#[test]
fn a_backup_in_its_own_console_is_an_error() {
    let (folder, consoles) = root_with(&["a"]);
    let inside = folder.path().join("a/backup");
    assert!(matches!(
        consoles.back_up("a", &inside, GO_ON),
        Err(Error::Inside)
    ));
}

#[test]
fn a_deletion_removes_one_console() {
    let (_folder, consoles) = root_with(&["a", "b"]);
    consoles.delete("a").unwrap();
    assert_eq!(names(&consoles), ["b"]);
    assert!(matches!(consoles.delete("a"), Err(Error::NoConsole)));
}

/// The person selected a console, and not the files of a different program.
#[test]
fn a_deletion_refuses_a_folder_with_unknown_contents() {
    let (folder, consoles) = root_with(&["a"]);
    folder.write("a/photos/1.jpg", b"");
    let Err(Error::Unknown(name)) = consoles.delete("a") else {
        panic!("the folder must stay");
    };
    assert_eq!(name, "photos");
    assert!(folder.path().join("a/nand.bin").exists());
}

#[cfg(unix)]
#[test]
fn a_link_is_not_a_console() {
    let (folder, consoles) = root_with(&["a"]);
    std::os::unix::fs::symlink(folder.path().join("a"), folder.path().join("link")).unwrap();
    assert_eq!(names(&consoles), ["a"]);
    assert!(matches!(consoles.delete("link"), Err(Error::NoConsole)));
}

#[test]
fn the_app_can_tell_what_a_deletion_loses() {
    let (folder, consoles) = root_with(&["a"]);
    let loss = consoles.loss("a").unwrap();
    assert!(!loss.settings && !loss.saved_games && !loss.saved_state);
    folder.write("a/nand.changes", b"1");
    folder.write("a/stick.changes", b"2");
    let loss = consoles.loss("a").unwrap();
    assert!(loss.settings && loss.saved_games && !loss.saved_state);
}

#[test]
fn a_deletion_that_stopped_does_not_prevent_the_next_one() {
    let (folder, consoles) = root_with(&["PSP"]);
    folder.write(".PSP.old/nand.bin", b"");
    consoles.delete("PSP").unwrap();
    assert!(!folder.path().join(".PSP.old").exists());
}

#[test]
fn the_rest_of_a_deletion_with_a_different_file_stays() {
    let (folder, consoles) = root_with(&["PSP"]);
    let own = folder.write(".PSP.old/letter.txt", b"");
    assert!(matches!(consoles.delete("PSP"), Err(Error::Unknown(_))));
    assert!(own.exists());
    assert_eq!(names(&consoles), ["PSP"]);
}

#[test]
fn a_backup_deletes_no_folder_of_the_person() {
    let (_folder, consoles) = root_with(&["PSP"]);
    let place = Folder::new();
    let own = place.write(".backup.new/letter.txt", b"");
    let backup = place.path().join("backup");
    consoles.back_up("PSP", &backup, GO_ON).unwrap();
    assert!(own.exists());
    assert!(backup.join("nand.bin").exists());
}

#[test]
fn the_list_tells_the_firmware() {
    let (folder, consoles) = root_with(&["new", "old"]);
    folder.write("new/firmware-version", b"2.50");
    let list = consoles.list().unwrap();
    let firmware: Vec<_> = list.iter().map(Console::firmware_text).collect();
    assert_eq!(firmware, [Some("2.50".to_owned()), None]);
}

#[test]
fn a_copy_also_tells_the_custom_firmware() {
    let (folder, consoles) = root_with(&["PSP"]);
    folder.write("PSP/firmware-version", b"6.61");
    folder.write("PSP/custom-firmware", b"ARK-4");
    consoles.duplicate("PSP", "copy", GO_ON).unwrap();
    consoles.delete("PSP").unwrap();
    let copy = &consoles.list().unwrap()[0];
    assert_eq!(copy.firmware_text().unwrap(), "6.61 with ARK-4");
}

#[test]
fn a_new_console_gets_a_name_that_is_free() {
    let (_folder, consoles) = root_with(&["PSP", "PSP 2"]);
    assert_eq!(consoles.free_name("PSP"), "PSP 3");
    assert_eq!(consoles.free_name("other"), "other");
}

#[test]
fn a_setup_that_stopped_can_continue_with_the_same_updater() {
    let (folder, consoles) = root_with(&["ready"]);
    let updater = folder.write("EBOOT.PBP", b"");
    consoles.begin_setup("PSP", &updater, None).unwrap();
    assert_eq!(consoles.updater("PSP"), Some(updater.clone()));
    consoles.begin_setup("PSP", &updater, None).unwrap();
    fs::remove_file(&updater).unwrap();
    assert_eq!(consoles.updater("PSP"), None);
    consoles.delete("PSP").unwrap();
    let result = consoles.begin_setup("ready", &updater, None);
    assert!(matches!(result, Err(Error::Exists)));
}

#[test]
fn a_setup_that_stopped_knows_the_folder_of_ark() {
    let (folder, consoles) = root_with(&[]);
    let updater = folder.write("EBOOT.PBP", b"");
    let ark = folder.path().join("ARK4");
    fs::create_dir(&ark).unwrap();
    consoles.begin_setup("PSP", &updater, Some(&ark)).unwrap();
    assert_eq!(consoles.ark("PSP"), Some(ark.clone()));
    fs::remove_dir(&ark).unwrap();
    assert_eq!(consoles.ark("PSP"), None);
    fs::create_dir(&ark).unwrap();
    // A different updater does not use the folder.
    consoles.begin_setup("PSP", &updater, None).unwrap();
    assert_eq!(consoles.ark("PSP"), None);
    consoles.begin_setup("PSP", &updater, Some(&ark)).unwrap();
    consoles.delete("PSP").unwrap();
}

#[test]
fn a_setup_is_complete_only_with_its_stick() {
    let (folder, consoles) = root_with(&[]);
    let updater = folder.write("EBOOT.PBP", b"");
    let state = || consoles.list().unwrap()[0].state;
    consoles.begin_setup("PSP", &updater, None).unwrap();
    let image = folder.write("PSP/nand.bin", b"image");
    assert_eq!(state(), State::Incomplete);
    consoles.begin_setup("PSP", &updater, None).unwrap();
    assert_eq!(fs::read(image).unwrap(), b"image");
    let stick = folder.write("PSP/stick.img", b"");
    assert_eq!(state(), State::Idle);
    let again = consoles.begin_setup("PSP", &updater, None);
    assert!(matches!(again, Err(Error::Exists)));
    consoles.complete_setup("PSP").unwrap();
    fs::remove_file(stick).unwrap();
    assert_eq!(state(), State::Idle);
}

/// That version kept the file, also after the person took the stick out.
#[test]
fn a_console_of_the_first_app_is_complete_without_its_stick() {
    let (folder, consoles) = root_with(&["complete"]);
    let updater = folder.write("EBOOT.PBP", b"");
    let path = updater.to_str().unwrap().as_bytes();
    folder.write("complete/updater-path", path);
    folder.write("stopped/updater-path", path);
    let states: Vec<_> = consoles.list().unwrap().iter().map(|c| c.state).collect();
    assert_eq!(states, [State::Idle, State::Incomplete]);
    assert_eq!(consoles.updater("stopped"), Some(updater));
    consoles.delete("complete").unwrap();
}
