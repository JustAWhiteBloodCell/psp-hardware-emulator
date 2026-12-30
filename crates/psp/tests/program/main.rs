mod console;
mod disc;
mod memory_stick;
mod menu_state;
mod power;
mod reset;
mod saved_states;
mod signals;
#[path = "../../../gpu/tests/images/software_gpu.rs"]
mod software_gpu;
mod sound;
mod temporary;

use psp::syscon_state::SysconState;
use psp_core::syscon::KeptState;
use std::{
    fs,
    io::{BufRead, BufReader},
    panic::{self, AssertUnwindSafe},
    path::Path,
    process::{Command, Output, Stdio},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use temporary::Temporary;

fn psp(args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_psp"));
    // SDL has a driver with no real window.
    command.env("SDL_VIDEODRIVER", "dummy").args(args);
    command.output().unwrap()
}

fn picture(option: &str) -> Vec<u8> {
    let file = Temporary::new(option);
    let output = psp(&[option, file.text()]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    fs::read(file.path()).unwrap()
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
    boot_with(name, code, steps, &[])
}

fn boot_with(name: &str, code: &[u32], steps: &str, options: &[&str]) -> Output {
    with_files(name, code, |files| {
        psp(&[&["--boot", files[0], files[1], files[2], steps], options].concat())
    })
}

/// Makes the boot ROM, the NAND and the keys for one test.
fn with_files<T>(name: &str, code: &[u32], test: impl FnOnce([&str; 3]) -> T) -> T {
    let folder = Temporary::new(&format!("boot-{name}"));
    fs::create_dir(folder.path()).unwrap();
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
        let path = folder.path().join(name);
        fs::write(&path, contents).unwrap();
        path.to_str().unwrap().to_owned()
    });
    test([&paths[0], &paths[1], &paths[2]])
}

/// Regression: a test that failed left a NAND of 33 MB in `/tmp`.
#[test]
fn a_test_that_fails_removes_its_files() {
    let mut folder = None;
    let result = panic::catch_unwind(AssertUnwindSafe(|| {
        with_files("fails", &[0], |[rom, ..]| {
            folder = Path::new(rom).parent().map(Path::to_owned);
            panic::resume_unwind(Box::new("a failure"));
        })
    }));
    assert!(result.is_err());
    assert!(!folder.unwrap().exists());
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

#[test]
fn boot_accepts_fast_stalls() {
    let output = boot_with("stalls", &[0x1000_FFFF, 0], "10", &["--fast-stalls"]);
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "{text}");
}

/// Regression: the error did not name the argument.
#[test]
fn boot_names_a_number_of_steps_that_is_not_correct() {
    let output = boot("steps", &[0x1000_FFFF, 0], "many");
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success());
    assert!(text.contains("STEPS") && text.contains("many"), "{text}");
}

/// Makes the first pixel red and switches the scanout on.
const RED_PIXEL: [u32; 14] = [
    0x3C08_A400, // lui t0, 0xA400
    0x2409_00FF, // addiu t1, zero, 0xFF
    0xAD09_0000, // sw t1, 0(t0)
    0x3C08_BC80, // lui t0, 0xBC80
    0x3C09_0400, // lui t1, 0x0400
    0xAD09_0100, // sw t1, 0x100(t0), the address
    0x2409_01E0, // addiu t1, zero, 480
    0xAD09_0108, // sw t1, 0x108(t0), the width
    0x2409_0200, // addiu t1, zero, 512
    0xAD09_010C, // sw t1, 0x10C(t0), the stride
    0x2409_0001, // addiu t1, zero, 1
    0xAD09_0110, // sw t1, 0x110(t0), on
    0x1000_FFFF, // wait
    0,
];

fn boot_picture(name: &str, code: &[u32]) -> (Output, Option<Vec<u8>>) {
    let file = Temporary::new(name);
    let output = boot_with(name, code, "20", &["--picture", file.text()]);
    (output, fs::read(file.path()).ok())
}

#[test]
fn boot_writes_the_picture_of_the_scanout() {
    let (output, picture) = boot_picture("picture", &RED_PIXEL);
    assert!(output.status.success());
    let picture = picture.unwrap();
    let pixels = picture.strip_prefix(b"P6\n480 272\n255\n").unwrap();
    assert_eq!(pixels.len(), 480 * 272 * 3);
    assert_eq!(pixels[..6], [0xFF, 0, 0, 0, 0, 0]);
}

/// The last picture is important after a stop.
#[test]
fn boot_writes_the_picture_also_after_a_stop() {
    let mut code = RED_PIXEL;
    code[12] = 0x4FFF_FFFF;
    let (output, picture) = boot_picture("picture-stop", &code);
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success());
    assert!(text.contains("0x4fffffff"), "{text}");
    assert!(picture.is_some());
}

#[test]
fn boot_tells_that_the_scanout_is_off() {
    let (output, picture) = boot_picture("no-picture", &[0x1000_FFFF, 0]);
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success(), "there is no file");
    assert!(text.contains("the scanout is off"), "{text}");
    assert!(output.stdout.starts_with(b"20 steps"));
    assert_eq!(picture, None);
}

/// The run is shorter than one frame, and its end is the end of the frame.
#[test]
fn boot_writes_a_series_of_pictures() {
    let folder = Temporary::new("pictures");
    let options = ["--pictures", folder.text(), "1"];
    let first = boot_with("series", &RED_PIXEL, "20", &options);
    let second = boot_with("series-again", &RED_PIXEL, "20", &options);
    let picture = fs::read(folder.path().join("frame-00000001.ppm"));
    let text = String::from_utf8(first.stdout).unwrap();
    assert!(first.status.success(), "{text}");
    assert!(text.contains("frames: 1, pictures saved: 1"), "{text}");
    let picture = picture.unwrap();
    let pixels = picture.strip_prefix(b"P6\n480 272\n255\n").unwrap();
    assert_eq!(pixels[..6], [0xFF, 0, 0, 0, 0, 0]);
    let error = String::from_utf8(second.stderr).unwrap();
    assert!(!second.status.success(), "the file exists");
    assert!(error.contains("frame-00000001.ppm"), "{error}");
}

#[test]
fn boot_names_an_interval_that_is_not_correct() {
    let options = ["--pictures", "no-folder", "0"];
    let output = boot_with("interval", &[0x1000_FFFF, 0], "1", &options);
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success());
    assert!(text.contains("FRAMES is 0"), "{text}");
}

/// `sw` of a value with 16 bits to a register. `t0` has the start of the block.
fn store(value: u32, offset: u32) -> [u32; 2] {
    [0x3409_0000 | value, 0xAD09_0000 | offset]
}

/// Reads the buttons from syscon and sends their low byte as debug text.
fn send_buttons() -> Vec<u32> {
    send_answer([0x0702, 0xF6FF], 1)
}

/// Reads the buttons and the stick, and sends the horizontal position.
fn send_stick() -> Vec<u32> {
    send_answer([0x0802, 0xF5FF], 3)
}

/// Sends the low byte of one part of the answer. Each part has 16 bits.
fn send_answer(request: [u32; 2], part: usize) -> Vec<u32> {
    let gpio = 0x3C08_BE24; // lui t0, 0xBE24
    let syscon = 0x3C08_BE58;
    let uart = 0x3C08_BE4C;
    let request = [store(request[0], 8), store(request[1], 8), store(6, 4)].concat();
    let pin = [&[gpio][..], &store(8, 0)].concat();
    let start = [&[gpio][..], &store(8, 8)].concat();
    let answer = [
        uart,
        0x3409_0301, // ori t1, zero, 0x301
        0xAD09_0030, // sw t1, 0x30(t0)
        0xAD0A_0000, // sw t2, 0(t0)
        0x1000_FFFF, // wait
        0,
    ];
    let read = [&[syscon][..], &vec![0x8D0A_0008; part + 1]].concat(); // lw t2, 8(t0)
    [&pin[..], &[syscon], &request, &start, &read, &answer].concat()
}

#[test]
fn boot_presses_a_button() {
    let options = ["--press", "circle", "1", "1", "--press", "up", "2", "3"];
    for (name, options, buttons) in [("free", &[][..], 0xFF), ("press", &options, 0xDF)] {
        let output = boot_with(name, &send_buttons(), "60", options);
        let text = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{text}");
        assert_eq!(output.stdout[..2], [buttons, b'\n'], "{name}");
    }
}

#[test]
fn boot_moves_the_stick() {
    let options = ["--move-stick", "18", "0", "1", "1"];
    for (name, options, position) in [("center", &[][..], 0x80), ("move", &options, 18)] {
        let output = boot_with(name, &send_stick(), "60", options);
        let text = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{text}");
        assert_eq!(output.stdout[..2], [position, b'\n'], "{name}");
    }
}

#[test]
fn boot_names_a_button_that_it_does_not_know() {
    let options = ["--press", "circel", "1", "1"];
    let output = boot_with("button", &[0x1000_FFFF, 0], "1", &options);
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success());
    assert!(text.contains("circel"), "{text}");
}

/// The bar has 12 lines of the picture, and the window shows each pixel two times as large.
#[test]
fn the_bar_is_above_the_picture_and_does_not_change_it() {
    let picture_only = picture("--capture");
    let window = picture("--capture-window");
    let picture_only = picture_only.strip_prefix(b"P6\n960 544\n255\n").unwrap();
    let window = window.strip_prefix(b"P6\n960 568\n255\n").unwrap();
    let (bar, below) = window.split_at(24 * 960 * 3);
    assert!(below == picture_only, "the picture is different");
    let background = &bar[..3];
    assert!(bar.chunks(3).any(|pixel| pixel != background), "no text");
}

#[test]
fn boot_names_an_option_that_it_does_not_know() {
    let output = boot_with("option", &[0x1000_FFFF, 0], "1", &["--film"]);
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success());
    assert!(text.contains("--film"), "{text}");
}

/// The window stays open after the last step, so that the user can see the picture.
#[test]
fn the_window_does_not_change_the_result() {
    let alone = boot("alone", &RED_PIXEL, "20");
    let line = with_files("window", &RED_PIXEL, |[rom, nand, keys]| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_psp"))
            .env("SDL_VIDEODRIVER", "dummy")
            .args(["--boot", rom, nand, keys, "20", "--window"])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        output.read_line(&mut line).unwrap();
        let is_open = child.try_wait().unwrap().is_none();
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(is_open, "the window is closed: {line}");
        line
    });
    assert_eq!(line.as_bytes(), alone.stdout);
}

/// Starts KIRK command 18 with the start of the memory as its input.
const EXAMINE_CERTIFICATE: [u32; 9] = [
    0x3C08_BDE0, // lui t0, 0xBDE0
    0x3C09_0800, // lui t1, 0x0800
    0xAD09_002C, // sw t1, 0x2C(t0)
    0x2409_0012, // li t1, 18
    0xAD09_0010, // sw t1, 0x10(t0)
    0x2409_0001, // li t1, 1
    0xAD09_000C, // sw t1, 0x0C(t0)
    0x1000_FFFF, // b .
    0,
];

#[test]
fn boot_accepts_each_certificate_only_with_the_option() {
    for (name, options, warning) in [
        ("refuse", &[][..], "has no key for a certificate"),
        ("accept", &["--accept-certificates"], "did not examine it"),
    ] {
        let output = boot_with(name, &EXAMINE_CERTIFICATE, "20", options);
        let text = String::from_utf8(output.stderr).unwrap();
        assert!(output.status.success(), "{text}");
        assert!(text.contains(warning), "{text}");
    }
}

/// The Media Engine writes to video register 0x112.
const DECODE_PICTURE: [u32; 11] = [
    0x4008_B000, // mfc0 t0, the number of the CPU
    0x1500_0006, // bnez t0, the code of the Media Engine
    0,
    0x3C08_BC10, // lui t0, 0xBC10
    0x2409_0001, // li t1, 1
    0xAD09_0050, // sw t1, 0x50(t0), the clock of the Media Engine
    0x1000_FFFF, // b .
    0,
    0xB0E2_0112, // mtvme v0, 0x112
    0x1000_FFFF, // b .
    0,
];

#[test]
fn boot_continues_with_a_video_unit_that_is_never_ready() {
    let mut unknown = DECODE_PICTURE;
    for word in unknown.iter_mut().filter(|word| **word == 0xB0E2_0112) {
        *word = 0xB0E2_0600; // mtvme v0, 0x600
    }
    for (name, program, options, succeeds, text) in [
        (
            "no-video",
            unknown,
            &[][..],
            false,
            "unknown video unit register",
        ),
        (
            "busy-video",
            DECODE_PICTURE,
            &["--video-never-ready"],
            true,
            "warning: video unit: is never ready, so it ignored register 0x112",
        ),
    ] {
        let output = boot_with(name, &program, "30", options);
        let errors = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.success(), succeeds, "{errors}");
        assert!(errors.contains(text), "{errors}");
    }
}

/// The video unit has a decoder, so it looks for the data of the picture.
#[test]
fn the_machine_has_a_video_decoder() {
    let mut start_slice = DECODE_PICTURE;
    start_slice[8] = 0x2402_0002; // li v0, 2
    start_slice[9] = 0xB0E2_0350; // mtvme v0, 0x350
    let output = boot_with("video-decoder", &start_slice, "30", &[]);
    let errors = String::from_utf8(output.stderr).unwrap();
    assert!(
        errors.contains("a slice with the number of bytes"),
        "{errors}"
    );
}

/// Writes the empty page buffer to page 0, but the first word is 0x59.
const WRITE_NAND: [u32; 9] = [
    0x3C08_BD10, // lui t0, 0xBD10
    0x3C09_BFF0, // lui t1, 0xBFF0
    0x240A_0059, // li t2, 0x59
    0xAD2A_0000, // sw t2, 0(t1), the page buffer
    0x240A_0081, // li t2, 0x81
    0xAD0A_1004, // sw t2, 0x1004(t0), no write protection
    0x240A_0303, // li t2, 0x303
    0xAD0A_1024, // sw t2, 0x1024(t0), the write
    0x4FFF_FFFF, // stop
];

/// Sends the first byte of page 0 as debug text.
const READ_NAND: [u32; 15] = [
    0x3C08_BD10, // lui t0, 0xBD10
    0x3C09_BFF0, // lui t1, 0xBFF0
    0x240A_0301, // li t2, 0x301
    0xAD0A_1024, // sw t2, 0x1024(t0), the read
    0x8D0B_1024, // lw t3, 0x1024(t0)
    0x316B_0001, // andi t3, t3, 1, the transfer is active
    0x1560_FFFD, // bnez t3, the lw instruction
    0,
    0x8D2B_0000, // lw t3, 0(t1)
    0x3C08_BE4C, // lui t0, 0xBE4C
    0xAD0A_0030, // sw t2, 0x30(t0), the UART
    0x316B_00FF, // andi t3, t3, 0xFF
    0xAD0B_0000, // sw t3, 0(t0)
    0x1000_FFFF, // wait
    0,
];

/// The first run writes to the NAND and stops with an error.
#[test]
fn boot_keeps_the_nand_changes_for_the_next_run() {
    let file = Temporary::new("nand-changes");
    let options = ["--nand-changes", file.text()];
    let first = boot_with("nand-1", &WRITE_NAND, "20", &options);
    let second = boot_with("nand-2", &READ_NAND, "10000", &options);
    let alone = boot_with("nand-3", &READ_NAND, "10000", &[]);
    let text = String::from_utf8_lossy(&first.stderr);
    assert!(text.contains("0x4fffffff"), "{text}");
    let text = String::from_utf8_lossy(&second.stderr);
    assert!(second.status.success(), "{text}");
    assert_eq!(second.stdout[..2], *b"Y\n");
    assert_eq!(alone.stdout[..2], [0xFF, b'\n']);
}

/// The part of the half second in the file. See docs/formats/syscon-state.md
fn kept_cycles(file: &Path) -> u32 {
    let bytes = fs::read(file).unwrap();
    u32::from_le_bytes(bytes[16..20].try_into().unwrap())
}

/// The second run stops with an error.
#[test]
fn boot_continues_the_clock_of_the_last_run() {
    let file = Temporary::new("syscon");
    let options = ["--syscon-state", file.text()];
    let first = boot_with("syscon-1", &[0x1000_FFFF, 0], "20", &options);
    assert!(first.status.success(), "{first:?}");
    assert_eq!(kept_cycles(file.path()), 20);
    let second = boot_with("syscon-2", &[0, 0, 0, 0x4FFF_FFFF], "20", &options);
    assert!(!second.status.success());
    assert_eq!(kept_cycles(file.path()), 23);
}

/// Runs 20 steps after a run that ended with the clock 0 at this time. Gives the half
/// seconds at the end and the text of the errors.
fn run_after(name: &str, end: SystemTime, options: &[&str]) -> (u32, String) {
    let file = Temporary::new(name);
    let path = file.text();
    let state = KeptState::default();
    SysconState::open(path).unwrap().save(&state, end).unwrap();
    let options = [&["--syscon-state", path], options].concat();
    let output = boot_with(name, &[0x1000_FFFF, 0], "20", &options);
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "{error}");
    let bytes = fs::read(file.path()).unwrap();
    (u32::from_le_bytes(bytes[12..16].try_into().unwrap()), error)
}

#[test]
fn boot_adds_the_closed_time_only_with_its_option() {
    let option = ["--add-closed-time"];
    let (clock, _) = run_after("closed-1", UNIX_EPOCH, &[]);
    assert_eq!(clock, 0);
    let (clock, error) = run_after("closed-2", UNIX_EPOCH, &option);
    assert_ne!(clock, 0);
    assert!(!error.contains("went back"), "{error}");
    let year_2500 = UNIX_EPOCH + Duration::from_hours(4_645_896);
    let (clock, error) = run_after("closed-3", year_2500, &option);
    assert_eq!(clock, 0);
    assert!(
        error.contains("warning: the time of the host went back"),
        "{error}"
    );
}

#[test]
fn the_closed_time_needs_the_syscon_state() {
    let output = boot_with("closed-4", &[0x1000_FFFF, 0], "1", &["--add-closed-time"]);
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success());
    assert!(
        text.contains("--add-closed-time needs --syscon-state"),
        "{text}"
    );
}

/// The boot ROM sends pin 26, which shows that there is a disc, as one byte.
const SEND_DISC_PIN: [u32; 13] = [
    0x3C08_BE24, // lui t0, 0xBE24
    0x3C09_0400, // lui t1, 0x0400
    0xAD09_0040, // sw t1, 0x40(t0), the pin is an input
    0x8D0A_0004, // lw t2, 4(t0)
    0,
    0x000A_5682, // srl t2, t2, 26
    0x3C08_BE4C, // lui t0, 0xBE4C
    0x3409_0301, // ori t1, zero, 0x301
    0xAD09_0030, // sw t1, 0x30(t0)
    0x254A_0041, // addiu t2, t2, 'A'
    0xAD0A_0000, // sw t2, 0(t0)
    0x1000_FFFF, // wait
    0,
];

#[test]
fn boot_inserts_a_disc() {
    let disc = Temporary::new("disc");
    fs::write(disc.path(), vec![0; 2048]).unwrap();
    let options = ["--disc", disc.text()];
    let with_disc = boot_with("disc", &SEND_DISC_PIN, "20", &options);
    let without_disc = boot("no-disc", &SEND_DISC_PIN, "20");
    let error = String::from_utf8(with_disc.stderr).unwrap();
    assert!(with_disc.status.success(), "{error}");
    assert!(with_disc.stdout.starts_with(b"B\n"));
    assert!(without_disc.stdout.starts_with(b"A\n"));
}

#[test]
fn boot_names_a_disc_that_it_cannot_use() {
    let idle = [0x1000_FFFF, 0];
    let output = boot_with("bad-disc", &idle, "1", &["--disc", "/no/such/disc"]);
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success());
    assert!(text.contains("/no/such/disc: "), "{text}");
    let output = boot_with("disc-name", &idle, "1", &["--disc"]);
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(text.contains("--disc needs a file"), "{text}");
}

/// Starts the check of the disc and sends the status of the drive as debug text.
const CHECK_DISC: [u32; 25] = [
    0x3C0A_BE24, // lui t2, 0xBE24
    0x3C09_0200, // lui t1, 0x0200
    0xAD49_0000, // sw t1, 0(t2), the pin for the power of the disc
    0xAD49_0008, // sw t1, 8(t2)
    0x3C08_BD70, // lui t0, 0xBD70
    0x3409_0001, // ori t1, zero, 1
    0xA109_0001, // sb t1, 1(t0), the controller gets the data
    0x3409_00A0, // ori t1, zero, 0xA0
    0xA109_0007, // sb t1, 7(t0), a packet comes
    0x3409_01F1, // ori t1, zero, 0x01F1
    0xA509_0000, // sh t1, 0(t0)
    0x3409_0010, // ori t1, zero, 0x0010
    0xA509_0000, // sh t1, 0(t0)
    0xA500_0000, // sh zero, 0(t0)
    0x3409_0800, // ori t1, zero, 0x0800
    0xA509_0000, // sh t1, 0(t0)
    0xA500_0000, // sh zero, 0(t0)
    0xA500_0000, // sh zero, 0(t0)
    0x910A_0007, // lbu t2, 7(t0)
    0x3C08_BE4C, // lui t0, 0xBE4C
    0x3409_0301, // ori t1, zero, 0x301
    0xAD09_0030, // sw t1, 0x30(t0)
    0xAD0A_0000, // sw t2, 0(t0)
    0x1000_FFFF, // wait
    0,
];

/// See docs/hardware/umd.md#refusal
#[test]
fn boot_can_refuse_a_disc() {
    let disc = Temporary::new("refused");
    fs::write(disc.path(), vec![0; 2048]).unwrap();
    let insert = ["--disc", disc.text()];
    let accepted = boot_with("genuine-disc", &CHECK_DISC, "40", &insert);
    let refused = [&insert[..], &["--refuse-disc"]].concat();
    let refused = boot_with("refused-disc", &CHECK_DISC, "40", &refused);
    let error = String::from_utf8(refused.stderr).unwrap();
    assert!(refused.status.success(), "{error}");
    assert_eq!(accepted.stdout[..2], [0x48, b'\n']);
    assert_eq!(refused.stdout[..2], [0x41, b'\n']);
}

#[test]
fn boot_takes_region_codes_only_as_numbers() {
    let disc = Temporary::new("region");
    fs::write(disc.path(), vec![0; 2048]).unwrap();
    let run = |name, codes: &[&str]| {
        let mut options = vec!["--disc", disc.text()];
        for code in codes {
            options.extend(["--disc-region", code]);
        }
        let output = boot_with(name, &[0x1000_FFFF, 0], "1", &options);
        let text = String::from_utf8(output.stderr).unwrap();
        (output.status.success(), text)
    };
    let correct = run("regions", &["0x1F", "0x1000002F"]);
    let incorrect = ["Europe", "31", "0x1", "0x100000000"].map(|code| (code, run(code, &[code])));
    assert!(correct.0, "{}", correct.1);
    for (code, (success, text)) in incorrect {
        assert!(!success);
        assert!(
            text.contains(&format!("the region code is {code}")),
            "{text}"
        );
    }
}

#[test]
fn boot_needs_a_disc_for_a_region() {
    let options = ["--disc-region", "0x1F"];
    let output = boot_with("region-only", &[0x1000_FFFF, 0], "1", &options);
    let text = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success());
    assert!(text.contains("--disc-region needs --disc"), "{text}");
}
