use super::{
    saved_states::{near, refuse},
    with_files,
};
use std::fs;

#[test]
fn a_state_for_the_menu_needs_a_window() {
    with_files("menu-state-window", &[], |files| {
        let error = refuse(files, "5", &["--menu-state", &near(files, "state")]);
        assert!(error.contains("--menu-state needs --window"), "{error}");
    });
}

#[test]
fn the_choice_of_the_renderer_needs_a_window() {
    with_files("sdl-renderer-window", &[], |files| {
        let error = refuse(files, "5", &["--sdl-renderer"]);
        assert!(error.contains("--sdl-renderer needs --window"), "{error}");
    });
}

#[test]
fn a_state_for_the_menu_never_replaces_a_different_file() {
    with_files("menu-state-file", &[], |files| {
        let file = near(files, "text");
        fs::write(&file, "my text").unwrap();
        let error = refuse(files, "5", &["--window", "--menu-state", &file]);
        assert!(error.contains("not a saved state"), "{error}");
        assert_eq!(fs::read(&file).unwrap(), b"my text");
    });
}
