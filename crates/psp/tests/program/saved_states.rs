use super::{boot_with, psp, send_buttons, with_files};
use std::{fs, path::Path, process::Output};

/// Sends A, B, C and so on as debug text.
const COUNT: [u32; 7] = [
    0x3C08_BE4C, // lui t0, 0xBE4C
    0x2409_0301, // addiu t1, zero, 0x301
    0xAD09_0030, // sw t1, 0x30(t0)
    0x2409_0040, // addiu t1, zero, 0x40
    0x2529_0001, // addiu t1, t1, 1
    0x1000_FFFE, // b to the instruction before
    0xAD09_0000, // sw t1, 0(t0)
];
/// Both CPUs halt, so that many steps need a short time.
const HALT: [u32; 3] = [0x7000_0000, 0x1000_FFFE, 0];

/// The steps of 1.5 and of 3 frames.
const IN_FRAME_2: &str = "5555550";
const FRAMES_3: &str = "11111100";

fn text(output: &Output) -> (String, String) {
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    (text(&output.stdout), text(&output.stderr))
}

/// Runs the program with these files, and gives the text of a success.
pub fn run(files: [&str; 3], steps: &str, options: &[&str]) -> String {
    let output = psp(&[&["--boot"], &files[..], &[steps], options].concat());
    let (text, error) = text(&output);
    assert!(output.status.success(), "{error}");
    text
}

/// The text of an error.
pub fn refuse(files: [&str; 3], steps: &str, options: &[&str]) -> String {
    let output = psp(&[&["--boot"], &files[..], &[steps], options].concat());
    assert!(!output.status.success(), "{options:?}");
    text(&output).1
}

/// Gives a path in the folder of the boot ROM, which the test removes at its end.
pub fn near(files: [&str; 3], name: &str) -> String {
    let path = Path::new(files[0]).with_file_name(name);
    path.to_str().unwrap().to_owned()
}

#[test]
fn a_run_continues_in_a_new_process() {
    with_files("state", &COUNT, |files| {
        let [first, second] = ["first", "second"].map(|name| near(files, name));
        let expected = run(files, "40", &[]);
        assert!(expected.starts_with("ABCDEFGHIJKL\n40 steps"), "{expected}");
        // A save does not end the run, and one run can have more saves.
        let saves = ["--save-state", &first, "11", "--save-state", &second, "20"];
        assert_eq!(run(files, "40", &saves), expected);
        for file in [&first, &second] {
            assert_eq!(run(files, "40", &["--load-state", file]), expected);
        }
        // The last step can have a save, and a run can replace its own state.
        let again = ["--load-state", &first, "--save-state", &first, "30"];
        run(files, "30", &again);
        assert_eq!(run(files, "40", &["--load-state", &first]), expected);
    });
}

/// The numbers of the frames count from the start of the machine.
#[test]
fn a_run_continues_in_the_middle_of_a_frame() {
    with_files("state-frame", &HALT, |files| {
        let [state, folder] = ["state", "pictures"].map(|name| near(files, name));
        let pictures = ["--pictures", &folder, "1"];
        let save = ["--save-state", &state, IN_FRAME_2];
        let text = run(files, FRAMES_3, &[pictures, save].concat());
        assert!(text.contains("frames: 3, pictures saved: 0"), "{text}");
        assert!(text.contains("the scanout was off: 3"), "{text}");
        let load = [&pictures[..], &["--load-state", &state]].concat();
        let text = run(files, FRAMES_3, &load);
        assert!(text.contains("frames: 3, pictures saved: 0"), "{text}");
        assert!(text.contains("the scanout was off: 2"), "{text}");
    });
}

/// See docs/design.md#threads-of-the-program
#[test]
fn one_thread_and_two_threads_give_the_same_state() {
    with_files("state-threads", &COUNT, |files| {
        let paths = ["one", "two"].map(|name| near(files, name));
        let [one, two] = paths.each_ref();
        let save = |path| ["--save-state", path, "9000000"];
        let text = run(
            files,
            "9000000",
            &[&save(one)[..], &["--one-thread"]].concat(),
        );
        assert_eq!(run(files, "9000000", &save(two)), text);
        let [one, two] = [one, two].map(|path| fs::read(path).unwrap());
        assert!(one == two, "the states are different");
    });
}

/// The buttons come from the options of the new run, and not from the state.
#[test]
fn a_loaded_run_presses_its_own_buttons() {
    with_files("state-press", &send_buttons(), |files| {
        let state = near(files, "state");
        let press = ["--press", "circle", "1", "1"];
        let save = ["--save-state", &state, "2"];
        let output = run(files, "2", &[&press[..], &save].concat());
        assert!(output.contains("2 steps"), "{output}");
        let load = ["--load-state", &state];
        let released = psp(&[&["--boot"], &files[..], &["60"], &load].concat());
        assert_eq!(released.stdout[..2], [0xFF, b'\n']);
        let options = [&press[..], &load].concat();
        let pressed = psp(&[&["--boot"], &files[..], &["60"], &options].concat());
        assert_eq!(pressed.stdout[..2], [0xDF, b'\n']);
    });
}

#[test]
fn a_state_must_be_correct_for_the_run() {
    with_files("state-errors", &COUNT, |files| {
        let [state, other] = ["state", "other"].map(|name| near(files, name));
        run(files, "20", &["--save-state", &state, "20"]);
        let load = ["--load-state", &state];
        let error = refuse(files, "19", &load);
        assert!(
            error.contains("STEPS is 19") && error.contains("20"),
            "{error}"
        );
        let save_before = ["--load-state", &state, "--save-state", &other, "20"];
        let error = refuse(files, "30", &save_before);
        assert!(error.contains(&other), "{error}");

        // The state already has the data of these files.
        for option in ["--nand-changes", "--syscon-state"] {
            run(files, "1", &[option, &other]);
            let error = refuse(files, "30", &["--load-state", &state, option, &other]);
            assert!(
                error.contains(option) && error.contains("new file"),
                "{error}"
            );
            fs::remove_file(&other).unwrap();
        }

        fs::write(files[0], [1; 8]).unwrap();
        let error = refuse(files, "30", &load);
        assert!(
            error.contains(&state) && error.contains("boot ROM"),
            "{error}"
        );
        fs::write(&state, "PSPSTATE").unwrap();
        let error = refuse(files, "30", &load);
        assert!(
            error.contains(&state) && error.contains("damaged"),
            "{error}"
        );
    });
}

/// These errors come before the first step.
#[test]
fn a_save_must_be_possible() {
    with_files("state-save", &COUNT, |files| {
        let [state, absent] = ["state", "absent/state"].map(|name| near(files, name));
        for (file, step, part) in [
            (&*state, "0", "0"),
            (&state, "31", "31"),
            (&state, "many", "STEP is many"),
            (&absent, "3", "the folder does not exist"),
            // This is an error in the command, and the file is important.
            (files[1], "3", "not a saved state"),
        ] {
            let error = refuse(files, "30", &["--save-state", file, step]);
            assert!(error.contains(part), "{error}");
        }
        assert_eq!(fs::read(files[1]).unwrap()[..8], [0xFF; 8]);
        assert!(!Path::new(&state).exists());
    });
}

#[test]
fn the_options_need_their_values() {
    for (name, option, part) in [
        ("state-1", "--save-state", "a file and a step"),
        ("state-2", "--load-state", "needs a file"),
    ] {
        let error = text(&boot_with(name, &HALT, "1", &[option])).1;
        assert!(error.contains(part), "{error}");
    }
}
