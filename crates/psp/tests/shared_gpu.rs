//! "Load" makes a new machine, and all machines of a run use one GPU device. The lists and the
//! textures are invented.

#[path = "../../gpu/tests/images/software_gpu.rs"]
mod software_gpu;
#[path = "program/temporary.rs"]
mod temporary;

use gpu::{Image, Kind};
use psp::{
    boot,
    contents::Contents,
    graphics::{Options, engine_with_renderer},
    menu::Menu,
    menu_bar,
    menu_state::MenuState,
    slot::{Removals, Slot, Slots},
    window::Window,
};
use psp_core::{
    access::Access,
    address::PhysAddr,
    machine::Machine,
    nand::IMAGE_SIZE,
    screen::{HEIGHT, WIDTH},
};
use sdl3::gpu::Device;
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

/// Gives the contents the picture as the window does, and tells if this used no memory.
fn update(contents: &mut Contents, machine: &Machine) -> bool {
    let is_direct = machine.show_picture().unwrap();
    let menu = Menu::default();
    if is_direct {
        contents.update_from_screen(&menu).unwrap();
    } else {
        let rgb = machine.picture().unwrap();
        contents.update(rgb.as_deref(), &menu).unwrap();
    }
    is_direct
}

/// The pixels below the bar, in a window with scale 1.
fn shown(device: &Device, contents: &Contents) -> Vec<u8> {
    let (width, height) = (WIDTH as u32, (HEIGHT + menu_bar::HEIGHT) as u32);
    let image = Image::new(device, Kind::Color, width, height).unwrap();
    let command = device.acquire_command_buffer().unwrap();
    contents.draw(&command, image.texture()).unwrap();
    command.submit().unwrap();
    let rgba = image.download().unwrap();
    let pixels = rgba.as_chunks::<4>().0[menu_bar::HEIGHT * WIDTH..].iter();
    pixels.flat_map(|&[r, g, b, _]| [r, g, b]).collect()
}

#[test]
fn the_window_has_the_pixels_of_the_machine() {
    software_gpu::run("the_window_has_the_pixels_of_the_machine", |_| {
        let run = Run::new();
        let mut machine = run.new_machine();
        let device = run.options.gpu.device().unwrap();
        let screen = run.options.gpu.screen.clone();
        let mut contents = Contents::new(&device).unwrap().with_screen(screen);
        store(&mut machine, 0x1C80_0100, &SHOW);

        draw(&mut machine, 0, RED);
        assert!(update(&mut contents, &machine), "a draw");
        let direct = shown(&device, &contents);
        assert!(direct == picture(&machine), "a draw");
        assert!(direct.as_chunks().0.contains(&[0xFF, 0, 0]));

        // The CPU writes a pixel, so only the memory has the picture.
        draw(&mut machine, 100, RED);
        store(&mut machine, 0x0400_0000, &[GREEN]);
        assert!(!update(&mut contents, &machine), "a write of the CPU");
        let pixels = shown(&device, &contents);
        assert!(pixels == picture(&machine), "a write of the CPU");
        assert_eq!(pixels[..3], [0, 0xFF, 0]);

        draw(&mut machine, 200, GREEN);
        store(&mut machine, 0x1C80_0110, &[0]);
        assert!(!update(&mut contents, &machine), "the scanout is off");
        assert!(shown(&device, &contents) == vec![0; WIDTH * HEIGHT * 3]);
    });
}

/// The direct pictures of the window after a draw, after a write of the CPU, and after "Load" and
/// a draw. "Load" does not change the window.
fn count_direct_pictures(run: &mut Run, mut window: Window) -> [u64; 3] {
    let mut machine = run.new_machine();
    store(&mut machine, 0x1C80_0100, &SHOW);
    run.state.save(&mut machine, 1, &run.slots).unwrap();
    let mut show = |machine: &Machine| {
        assert!(window.show_machine(machine).unwrap().is_continue());
        window.direct_pictures()
    };
    draw(&mut machine, 0, RED);
    let first = show(&machine);
    store(&mut machine, 0x0400_0000, &[GREEN]);
    let second = show(&machine);
    run.load(&mut machine).unwrap();
    draw(&mut machine, 100, RED);
    [first, second, show(&machine)]
}

#[test]
fn only_the_window_of_the_gpu_shows_pictures_without_the_memory() {
    let name = "only_the_window_of_the_gpu_shows_pictures_without_the_memory";
    software_gpu::run(name, |_| {
        let mut run = Run::new();
        // SDL permits only one open window of this type at a time.
        let on_gpu = Window::open_on(&run.options.gpu).unwrap();
        assert!(on_gpu.uses_gpu());
        assert_eq!(count_direct_pictures(&mut run, on_gpu), [1, 1, 2]);
        let of_sdl = Window::open().unwrap();
        assert_eq!(count_direct_pictures(&mut run, of_sdl), [0; 3]);
    });
}
