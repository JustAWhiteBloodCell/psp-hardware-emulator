//! "Load" makes a new machine, and all machines of a run use one GPU device. The lists and the
//! textures are invented.

#[path = "../../gpu/tests/images/software_gpu.rs"]
mod software_gpu;
#[path = "program/temporary.rs"]
mod temporary;

use psp::{
    boot,
    graphics::{Options, engine_with_renderer},
    menu_state::MenuState,
    slot::{Removals, Slot, Slots},
};
use psp_core::{
    access::Access, address::PhysAddr, machine::Machine, nand::IMAGE_SIZE, screen::WIDTH,
};
use std::fs;
use temporary::Temporary;

const LIST: u32 = 0x0810_0000;
const VERTICES: u32 = 0x0820_0000;
const TEXTURE: u32 = 0x0830_0000;
const WHITE: u32 = 0xFFFF_FFFF;
const RED: u32 = 0xFF00_00FF;
const GREEN: u32 = 0xFF00_FF00;

/// Shows the color buffer at the start of the graphics memory.
const SHOW: [u32; 5] = [0x0400_0000, 0, 480, 512, 1];

/// A rectangle with a texture of 4 x 4 texels.
const DRAW: [u32; 16] = [
    0x1008_0000, // the high bits of the addresses
    0x1280_011E, // through mode, coordinates of 16 bits, a color and positions of 16 bits
    0x0120_0000, // the vertices
    0x9C00_0000, // the color buffer
    0x9D04_0200, // its stride
    0xD200_0003, // its format, with 32 bits
    0x1600_0000 | 271 << 10 | 479,
    0xD500_0000 | 271 << 10 | 479,
    0x1E00_0001, // the texture is on
    0xA030_0000,
    0xA808_0004,
    0xB800_0202,
    0xC300_0003,
    0xC900_0003, // the texture replaces the color
    0x0406_0002, // draw
    0x0C00_0000, // end
];

fn store(machine: &mut Machine, start: u32, words: &[u32]) {
    for (at, &word) in (start..).step_by(4).zip(words) {
        machine.bus.write32(PhysAddr(at), word).unwrap();
    }
}

fn draw(machine: &mut Machine, left: u32, color: u32) {
    store(machine, TEXTURE, &[color; 16]);
    let last = [4 << 16 | 4, WHITE, 60 << 16 | (left + 50), 0];
    store(
        machine,
        VERTICES,
        &[&[0, WHITE, left, 0], &last[..]].concat(),
    );
    store(machine, LIST, &DRAW);
    store(machine, 0x1D40_0108, &[LIST]);
    store(machine, 0x1D40_0100, &[1]);
}

fn picture(machine: &Machine) -> Vec<u8> {
    machine.picture().unwrap().unwrap()
}

/// The color of a pixel in line 20, inside the rectangles.
fn pixel(machine: &Machine, x: usize) -> [u8; 3] {
    picture(machine).as_chunks().0[20 * WIDTH + x]
}

/// Writes the files of a machine, and gives their paths.
fn write_files(folder: &Temporary) -> [String; 3] {
    fs::create_dir(folder.path()).unwrap();
    let keys = b"kirk1 = 11111111111111111111111111111111";
    let files = [
        ("rom", vec![0; 16]),
        ("nand", vec![0xFF; IMAGE_SIZE]),
        ("keys", keys.to_vec()),
    ];
    files.map(|(name, bytes)| {
        let path = format!("{}/{name}", folder.text());
        fs::write(&path, bytes).unwrap();
        path
    })
}

struct Run {
    /// At its end, the test removes the files.
    _folder: Temporary,
    files: [String; 3],
    options: Options,
    slots: Slots,
    state: MenuState,
}

impl Run {
    fn new() -> Self {
        let folder = Temporary::new("shared-gpu");
        let files = write_files(&folder);
        let state = format!("{}/state", folder.text());
        Self {
            state: MenuState::new(&state, &files[0], &files[1], 9).unwrap(),
            _folder: folder,
            files,
            options: Options::default(),
            slots: Slots {
                stick: Slot::new(None, Removals::default()),
                disc: Slot::new(None, Removals::default()),
            },
        }
    }

    fn new_machine(&self) -> Machine {
        let files = self.files.each_ref().map(String::as_str);
        let engine = engine_with_renderer(&self.options).unwrap();
        boot::load(files, false, engine).unwrap()
    }

    fn load(&mut self, machine: &mut Machine) -> Result<(), String> {
        let new = self.new_machine();
        let replaced = self.state.replace(machine, &mut self.slots, || Ok(new));
        replaced.map(|_| ()).map_err(|error| error.to_string())
    }
}

#[test]
fn two_loads_give_the_same_pictures_with_one_device() {
    let name = "two_loads_give_the_same_pictures_with_one_device";
    software_gpu::run(name, |_| {
        let mut run = Run::new();
        let mut machine = run.new_machine();
        store(&mut machine, 0x1C80_0100, &SHOW);
        draw(&mut machine, 0, RED);
        let saved = picture(&machine);
        run.state.save(&mut machine, 1, &run.slots).unwrap();
        draw(&mut machine, 100, RED);
        let next = picture(&machine);
        assert_ne!(saved, next);

        for load in 1..=2 {
            // Nobody reads this draw before the load, so it still waits in the old renderer.
            draw(&mut machine, 200, GREEN);
            run.load(&mut machine).unwrap();
            assert_eq!(picture(&machine), saved, "load {load}");
            draw(&mut machine, 100, RED);
            assert_eq!(picture(&machine), next, "load {load}");
        }
        assert_eq!(run.options.gpu.made(), 1);
    });
}

/// The load fails after it made a renderer.
#[test]
fn the_old_machine_continues_with_the_same_device_after_a_load_that_fails() {
    let name = "the_old_machine_continues_with_the_same_device_after_a_load_that_fails";
    software_gpu::run(name, |_| {
        let mut run = Run::new();
        let mut machine = run.new_machine();
        store(&mut machine, 0x1C80_0100, &SHOW);
        run.state.save(&mut machine, 1, &run.slots).unwrap();
        draw(&mut machine, 100, RED);
        fs::write(&run.files[1], vec![0; IMAGE_SIZE]).unwrap();
        run.load(&mut machine).unwrap_err();

        let [red, green] = [[0xFF, 0, 0], [0, 0xFF, 0]];
        assert_eq!(pixel(&machine, 110), red, "the draw that waited");
        draw(&mut machine, 200, GREEN);
        assert_eq!([110, 210].map(|x| pixel(&machine, x)), [red, green]);
        assert_eq!(run.options.gpu.made(), 1);
    });
}
