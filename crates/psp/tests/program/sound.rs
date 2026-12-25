use super::{store, with_files};
use crate::temporary::Temporary;
use std::{
    fs,
    io::{BufRead, BufReader, Read},
    process::{Command, Stdio},
};

/// The state is from the second frame, after the host took the sound of the first one.
const STEPS: [&str; 2] = ["3703750", "3703800"];

/// Fills the queue of output 0, starts it, and waits.
fn play() -> Vec<u32> {
    let mut code = vec![0x3C08_BE00]; // lui t0, 0xBE00
    code.extend(store(0x80, 0x38));
    for sample in 1..=24 {
        code.extend(store(sample, 0x60));
    }
    code.extend(store(1, 0x04));
    code.extend([0x1000_FFFF, 0]);
    code
}

/// The saved state and the errors about the sound. The window stays open, so the test stops it.
fn run(name: &str, driver: &str, options: &[&str]) -> (Vec<u8>, Vec<String>) {
    let state = Temporary::new(name);
    let errors = with_files(name, &play(), |[rom, nand, keys]| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_psp"))
            .env("SDL_VIDEODRIVER", "dummy")
            .env("SDL_AUDIO_DRIVER", driver)
            .args(["--boot", rom, nand, keys, STEPS[1]])
            .args(["--save-state", state.text(), STEPS[0]])
            .args(options)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        output.read_line(&mut line).unwrap();
        child.kill().unwrap();
        child.wait().unwrap();
        let mut errors = String::new();
        let mut stream = child.stderr.take().unwrap();
        stream.read_to_string(&mut errors).unwrap();
        assert!(line.starts_with(STEPS[1]), "{line}{errors}");
        errors
    });
    let errors = errors.lines().filter(|line| line.contains("sound"));
    let errors = errors.map(str::to_owned).collect();
    (fs::read(state.path()).unwrap(), errors)
}

#[test]
fn the_sound_does_not_change_the_run() {
    let (alone, errors) = run("sound-alone", "dummy", &[]);
    assert_eq!(errors, [""; 0]);
    let (heard, errors) = run("sound-window", "dummy", &["--window"]);
    assert_eq!(errors, [""; 0]);
    assert!(heard == alone, "the states are different");
}

#[test]
fn a_run_without_a_sound_device_continues_with_one_warning() {
    let (alone, _) = run("sound-none-alone", "absent", &[]);
    let (silent, errors) = run("sound-none", "absent", &["--window"]);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("cannot play the sound"), "{errors:?}");
    assert!(silent == alone, "the states are different");
}
