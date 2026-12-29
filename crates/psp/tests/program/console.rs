//! The option `--console` with the complete program.

use super::{RED_PIXEL, temporary::Temporary, with_files};
use std::{
    fs,
    path::Path,
    process::{Child, Command, Output, Stdio},
    thread,
    time::Duration,
};

fn command(place: &Path, options: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_psp"));
    let drivers = [("SDL_VIDEODRIVER", "dummy"), ("SDL_AUDIODRIVER", "dummy")];
    command.envs(drivers).current_dir(place);
    command.args(["--console", "my-psp"]).args(options);
    command
}

/// Copies the files of a test to the places that the option uses.
fn make_place(name: &str, [rom, nand, keys]: [&str; 3]) -> Temporary {
    let place = Temporary::new(name);
    for (file, folder, new_name) in [
        (rom, "bootrom/build", "bootrom.bin"),
        (keys, "firmware", "keys.txt"),
        (nand, "my-psp", "nand.bin"),
    ] {
        let folder = place.path().join(folder);
        fs::create_dir_all(&folder).unwrap();
        fs::copy(file, folder.join(new_name)).unwrap();
    }
    fs::write(place.path().join("my-psp/stick.img"), vec![1; 32 * 512]).unwrap();
    place
}

/// Starts the program and waits for its first picture, or for its end after an error.
fn start(place: &Temporary, pictures: &str) -> Child {
    start_with(place, pictures, &[])
}

fn start_with(place: &Temporary, pictures: &str, more: &[&str]) -> Child {
    let options = [&["--pictures", pictures, "1"], more].concat();
    let mut child = command(place.path(), &options)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let picture = place.path().join(pictures).join("frame-00000001.ppm");
    // The time only limits a test that fails.
    for _ in 0..30_000 {
        if picture.exists() || child.try_wait().unwrap().is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    child
}

/// Sends SIGTERM after the first picture, as the end of a session of the computer does.
fn run_one_frame(place: &Temporary, pictures: &str) -> Output {
    end(start(place, pictures))
}

fn end(mut child: Child) -> Output {
    if child.try_wait().unwrap().is_some() {
        return child.wait_with_output().unwrap();
    }
    let id = child.id().to_string();
    let sent = Command::new("kill").args(["-s", "TERM", &id]).status();
    assert!(sent.unwrap().success());
    child.wait_with_output().unwrap()
}

/// This driver of SDL has no GPU, so each window that asks for one gives a warning. The run then
/// continues with the renderer of SDL.
#[test]
fn the_gpu_draws_the_window_without_an_option() {
    let place = with_files("window-type", &RED_PIXEL, |files| {
        make_place("window-type-place", files)
    });
    for (pictures, options, warnings) in [
        ("default", &[][..], 1),
        ("gpu", &["--gpu-window"], 1),
        ("sdl", &["--sdl-window"], 0),
    ] {
        let output = end(start_with(&place, pictures, options));
        let text = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{text}");
        let count = text.matches("the renderer of SDL draws the window").count();
        assert_eq!(count, warnings, "{options:?}: {text}");
    }
}

#[test]
fn a_console_keeps_all_its_data_in_its_folder() {
    let place = with_files("console", &RED_PIXEL, |files| make_place("place", files));
    let output = run_one_frame(&place, "pictures");
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{text}");
    for name in ["nand.changes", "syscon", "stick.changes"] {
        assert!(place.path().join("my-psp").join(name).exists(), "{name}");
    }
}

#[test]
fn a_second_start_with_the_same_console_fails_only_while_the_first_program_runs() {
    let place = with_files("console-lock", &RED_PIXEL, |files| {
        make_place("lock-place", files)
    });
    let mut first = start(&place, "first");
    let second = run_one_frame(&place, "second");
    first.kill().unwrap(); // SIGKILL
    first.wait().unwrap();
    let text = String::from_utf8(second.stderr).unwrap();
    assert!(!second.status.success());
    assert!(
        text.contains("my-psp is in use by a different program"),
        "{text}"
    );

    let after = run_one_frame(&place, "after");
    let text = String::from_utf8_lossy(&after.stderr);
    assert!(after.status.success(), "{text}");
}

/// The boot ROM of the project is absent, so only the file of the option can give the picture.
#[test]
fn a_console_starts_with_a_different_boot_rom() {
    let place = with_files("boot-rom", &RED_PIXEL, |files| {
        make_place("boot-rom-place", files)
    });
    let usual = place.path().join("bootrom/build/bootrom.bin");
    let mut bytes = fs::read(&usual).unwrap();
    fs::remove_file(&usual).unwrap();
    bytes.resize(4096, 0);
    fs::write(place.path().join("dump.bin"), bytes).unwrap();
    let output = end(start_with(&place, "pictures", &["--boot-rom", "dump.bin"]));
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{text}");
    let picture = fs::read(place.path().join("pictures/frame-00000001.ppm")).unwrap();
    assert!(picture.windows(3).any(|pixel| pixel == [255, 0, 0]));
}

#[test]
fn an_absent_console_is_an_error() {
    let place = Temporary::new("no-console");
    fs::create_dir(place.path()).unwrap();
    let output = command(place.path(), &[]).output().unwrap();
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success());
    assert!(text.contains("my-psp does not exist"), "{text}");
}
