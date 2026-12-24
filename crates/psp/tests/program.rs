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
