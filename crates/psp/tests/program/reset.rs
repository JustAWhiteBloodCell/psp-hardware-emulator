//! A reset by syscon with the renderer in its own thread. See docs/design.md#threads-of-the-program

use super::{software_gpu, store, temporary::Temporary, with_files};
use std::{fs, process::Command};

/// The second start of the main CPU is after the first picture and before the second one.
const STEPS: &str = "8000000";
const STARTS: u32 = 0xA800_0000;
const LIST: u32 = 0xA800_1000;
const VERTICES: u32 = 0xA800_2000;

/// Two corners of a rectangle on the complete screen. The program writes the first word, a color.
const CORNERS: [[u32; 3]; 2] = [[0, 0, 0], [0, 272 << 16 | 480, 0]];
const COMMANDS: [u32; 11] = [
    0x1008_0000,                   // the high bits of the addresses
    0x1280_011C,                   // through mode, a color of 32 bits and a position of 16 bits
    0x9C00_0000,                   // the color buffer
    0x9D04_0200,                   // its stride
    0xD200_0003,                   // its format
    0x1600_0000 | 271 << 10 | 479, // the end of the region
    0xD400_0000,                   // the start of the scissor
    0xD500_0000 | 271 << 10 | 479,
    0x0100_2000, // the vertices
    0x0406_0002, // one rectangle
    0x0C00_0000, // the end
];
/// The picture has 32 bits for each pixel.
const SCANOUT: [(u32, u32); 5] = [
    (0xBC80_0100, 0x0400_0000),
    (0xBC80_0104, 0),
    (0xBC80_0108, 480),
    (0xBC80_010C, 512),
    (0xBC80_0110, 1),
];

/// Writes a word. It uses `t0` and `t1`.
fn write((at, value): (u32, u32)) -> [u32; 5] {
    [
        0x3C08_0000 | at >> 16,       // lui t0
        0x3508_0000 | at & 0xFFFF,    // ori t0, t0
        0x3C09_0000 | value >> 16,    // lui t1
        0x3529_0000 | value & 0xFFFF, // ori t1, t1
        0xAD09_0000,                  // sw t1, 0(t0)
    ]
}

/// Draws the number of the start as a color, and sends a reset after the first start.
fn program() -> Vec<u32> {
    let count = [
        0x3C08_0000 | STARTS >> 16, // lui t0
        0x8D10_0000,                // lw s0, 0(t0)
        0,
        0x2610_0001, // addiu s0, s0, 1
        0xAD10_0000, // sw s0, 0(t0)
    ];
    let words = CORNERS.concat();
    let vertices = (VERTICES..).step_by(4).zip(words);
    let list = (LIST..).step_by(4).zip(COMMANDS);
    let data = vertices.chain(list).flat_map(write);
    let color = [
        0x3C08_0000 | VERTICES >> 16, // lui t0
        0x0010_4980,                  // sll t1, s0, 6
        0xAD09_2000,                  // sw t1, 0x2000(t0)
        0xAD09_200C,                  // sw t1, 0x200C(t0)
    ];
    let draw = [(0xBD40_0108, 0x0800_1000), (0xBD40_0100, 1)];
    let show = draw.into_iter().chain(SCANOUT).flat_map(write);
    let wait = [
        0x240A_0001, // addiu t2, zero, 1
        0x160A_FFFF, // bne s0, t2, this instruction
        0,
        0x3C0B_0019, // lui t3, 0x19
        0x256B_FFFF, // addiu t3, t3, -1
        0x1560_FFFE, // bne t3, zero, the instruction before
        0,
    ];
    let gpio = 0x3C08_BE24; // lui t0, 0xBE24
    let syscon = 0x3C08_BE58;
    let request = [store(0x3203, 8), store(0x01C9, 8), store(6, 4)].concat();
    let reset = [
        &[gpio][..],
        &store(8, 0),
        &[syscon],
        &request,
        &[gpio],
        &store(8, 8),
        &[0x1000_FFFF, 0],
    ];
    let parts = count.into_iter().chain(data).chain(color).chain(show);
    parts.chain(wait).chain(reset.concat()).collect()
}

/// Gives the saved state and the two pictures.
fn run(name: &str, options: &[&str]) -> [Vec<u8>; 3] {
    with_files(name, &program(), |[rom, nand, keys]| {
        let folder = Temporary::new(&format!("{name}-pictures"));
        let state = Temporary::new(&format!("{name}-state"));
        let output = Command::new(env!("CARGO_BIN_EXE_psp"))
            .args(["--boot", rom, nand, keys, STEPS])
            .args(["--pictures", folder.text(), "1"])
            .args(["--save-state", state.text(), STEPS])
            .args(options)
            .output()
            .unwrap();
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{errors}");
        assert!(errors.contains("in the reset 0x1"), "{errors}");
        let picture = |number| folder.path().join(format!("frame-0000000{number}.ppm"));
        [state.path().to_owned(), picture(1), picture(2)].map(|path| fs::read(path).unwrap())
    })
}

#[test]
fn the_renderer_continues_after_a_reset_by_syscon() {
    software_gpu::run(
        "reset::the_renderer_continues_after_a_reset_by_syscon",
        |_| {
            let two = run("reset-two", &[]);
            for (picture, red) in two[1..].iter().zip([0x40, 0x80]) {
                let pixels = picture.strip_prefix(b"P6\n480 272\n255\n").unwrap();
                let different = pixels.chunks(3).position(|pixel| pixel != [red, 0, 0]);
                assert_eq!(different.map(|at| (at, &pixels[at * 3..][..3])), None);
            }
            let one = run("reset-one", &["--one-thread"]);
            assert!(two == one, "the state or a picture is different");
        },
    );
}
