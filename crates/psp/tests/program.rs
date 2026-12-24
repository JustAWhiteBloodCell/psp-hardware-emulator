use std::{
    env, fs,
    path::PathBuf,
    process::{Command, Output},
};

fn psp(args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_psp"));
    // SDL has a driver with no real window.
    command.env("SDL_VIDEODRIVER", "dummy").args(args);
    command.output().unwrap()
}

fn picture(option: &str) -> Vec<u8> {
    let name = format!("psp{option}-{}.ppm", std::process::id());
    let path: PathBuf = env::temp_dir().join(name);
    let output = psp(&[option, path.to_str().unwrap()]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let file = fs::read(&path).unwrap();
    fs::remove_file(path).unwrap();
    file
}

#[test]
fn the_window_shows_each_pixel_two_times_as_large() {
    let small = picture("--image");
    let large = picture("--capture");
    let small = small.strip_prefix(b"P6\n480 272\n255\n").unwrap();
    let large = large.strip_prefix(b"P6\n960 544\n255\n").unwrap();
    for (y, line) in large.chunks(960 * 3).enumerate() {
        for (x, pixel) in line.chunks(3).enumerate() {
            let at = (y / 2 * 480 + x / 2) * 3;
            assert_eq!(pixel, &small[at..at + 3], "x {x}, y {y}");
        }
    }
}

#[test]
fn an_error_is_readable() {
    let output = psp(&["--unknown"]);
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success());
    assert!(text.contains("\n  --image FILE"), "{text}");
}

/// Run a boot ROM of these instructions, with an empty NAND and an invented key.
fn boot(name: &str, code: &[u32], steps: &str) -> Output {
    let folder = env::temp_dir().join(format!("psp-boot-{name}-{}", std::process::id()));
    fs::create_dir(&folder).unwrap();
    let rom: Vec<u8> = code.iter().flat_map(|word| word.to_le_bytes()).collect();
    let files = [
        ("rom.bin", rom),
        ("nand.bin", vec![0xFF; 34_603_008]),
        (
            "keys.txt",
            b"kirk1 = 11111111111111111111111111111111\n".to_vec(),
        ),
    ];
    let paths = files.map(|(name, contents)| {
        let path = folder.join(name);
        fs::write(&path, contents).unwrap();
        path.to_str().unwrap().to_owned()
    });
    let output = psp(&["--boot", &paths[0], &paths[1], &paths[2], steps]);
    fs::remove_dir_all(folder).unwrap();
    output
}

#[test]
fn boot_shows_where_the_cpu_is_after_the_last_step() {
    let output = boot("idle", &[0x1000_FFFF, 0], "10");
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(output.status.success());
    assert!(
        text.contains("10 steps") && text.contains("0xbfc00000"),
        "{text}"
    );
}

#[test]
fn boot_shows_why_the_cpu_stopped() {
    let output = boot("stop", &[0, 0x4FFF_FFFF], "10");
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success());
    assert!(
        text.contains("0x4fffffff") && text.contains("0xbfc00004"),
        "{text}"
    );
}

#[test]
fn boot_names_a_file_that_it_cannot_read() {
    let output = psp(&["--boot", "no-rom", "no-nand", "no-keys", "1"]);
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(text.contains("no-rom"), "{text}");
}

#[test]
fn boot_shows_the_debug_text_also_after_a_stop() {
    let send_z = [
        0x3C08_BE4C, // lui t0, 0xBE4C
        0x2409_0301, // addiu t1, zero, 0x301
        0xAD09_0030, // sw t1, 0x30(t0)
        0x2409_005A, // addiu t1, zero, 'Z'
        0xAD09_0000, // sw t1, 0(t0)
        0xFFFF_FFFF,
    ];
    let output = boot("text", &send_z, "10");
    assert!(!output.status.success());
    assert_eq!(output.stdout, b"Z\n");
}

/// Regression: the error did not name the argument.
#[test]
fn boot_names_a_number_of_steps_that_is_not_correct() {
    let output = boot("steps", &[0x1000_FFFF, 0], "many");
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success());
    assert!(text.contains("STEPS") && text.contains("many"), "{text}");
}
