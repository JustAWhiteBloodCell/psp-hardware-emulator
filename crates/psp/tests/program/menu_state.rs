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
    with_files("window-choice", &[], |files| {
        for option in ["--gpu-window", "--sdl-window"] {
            let error = refuse(files, "5", &[option]);
            assert!(
                error.contains(&format!("{option} needs --window")),
                "{error}"
            );
        }
    });
}

#[test]
fn a_window_has_only_one_renderer() {
    with_files("two-renderers", &[], |files| {
        let error = refuse(files, "5", &["--window", "--gpu-window", "--sdl-window"]);
        let message = "use only one of --gpu-window and --sdl-window";
        assert!(error.contains(message), "{error}");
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
