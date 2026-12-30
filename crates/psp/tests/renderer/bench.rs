//! Runs display lists with the renderer and reads the pixels from the memory.

use psp::renderer::{Geometry, GpuRenderer, Pipelines, screen_image::ScreenImage};
use psp_core::{
    address::PhysAddr,
    device::Device as EngineDevice,
    fault::Fault,
    graphics_engine::{
        GraphicsEngine,
        renderer::{Draw, Renderer},
        state::State,
    },
    memory::Memory,
    saved_state::StateFile,
    scanout::Framebuffer,
};
use sdl3::gpu::Device;
use std::{
    cell::{OnceCell, RefCell},
    ops::Range,
    rc::Rc,
};

const LIST_REGISTER: u32 = 0x108;
const RUN_REGISTER: u32 = 0x100;
/// No other data is after a list, so it can be long.
const LIST: u32 = 0x0810_0000;
const VERTICES: u32 = 0x0800_2000;
pub const TARGET: u32 = 0x0400_1000;

pub const SIDE: u32 = 16;
/// The color of each pixel before a test.
pub const OLD: u32 = 0x4030_2010;

const END: u32 = 0x0C00_0000;
pub const POINTS: u32 = 0x0400_0000;
pub const LINES: u32 = 0x0401_0000;
pub const LINE_STRIP: u32 = 0x0402_0000;
pub const TRIANGLES: u32 = 0x0403_0000;
pub const TRIANGLE_STRIP: u32 = 0x0404_0000;
pub const TRIANGLE_FAN: u32 = 0x0405_0000;
pub const RECTANGLES: u32 = 0x0406_0000;
pub const SMOOTH: u32 = 0x5000_0001;
/// The pixel format with 32 bits.
pub const FORMAT_8888: u32 = 0xD200_0003;

/// A corner and its depth.
pub type DeepCorner = (Corner, u16);

/// U, V and a corner.
pub type TexturedCorner = (u16, u16, Corner);

/// X, Y and the color. The highest byte of the color is alpha.
pub type Corner = (i16, i16, u32);

thread_local! {
    /// The driver makes these programs one time for each test. All other parts of a renderer are
    /// new in each bench. See docs/testing.md#calculations-on-the-gpu
    static PROGRAMS: OnceCell<(Geometry, Pipelines)> = const { OnceCell::new() };
}

/// The programs that all scenes of a test share.
pub fn shared_programs(device: &Device) -> (Geometry, Pipelines) {
    let new = || {
        let geometry = Geometry::new(device).unwrap();
        (geometry, Pipelines::new(device).unwrap())
    };
    PROGRAMS.with(|programs| programs.get_or_init(new).clone())
}

/// The tests read the counter, and the engine draws.
struct Shared<R>(Rc<RefCell<R>>);

impl<R: Renderer> Renderer for Shared<R> {
    fn draw(&mut self, draw: &Draw<'_>, state: &State, memory: &mut Memory) -> Result<(), Fault> {
        self.0.borrow_mut().draw(draw, state, memory)
    }

    fn write_back(&mut self, area: &Range<u64>, memory: &mut Memory) -> Result<(), Fault> {
        self.0.borrow_mut().write_back(area, memory)
    }

    fn show(&mut self, picture: &Framebuffer) -> Result<bool, Fault> {
        self.0.borrow_mut().show(picture)
    }
}

pub struct Bench<R = GpuRenderer> {
    pub renderer: Rc<RefCell<R>>,
    pub screen: Rc<ScreenImage>,
    engine: GraphicsEngine,
    pub memory: Memory,
    /// Writes all pixels to the memory after each list. This is slow, but no buffer can stay too
    /// long.
    pub writes_all: bool,
}

impl Bench {
    /// The color buffer has `SIDE` x `SIDE` pixels in RGBA8888.
    pub fn new(device: &Device) -> Self {
        let (geometry, pipelines) = shared_programs(device);
        Self::with_programs(device, geometry, pipelines)
    }

    pub fn with_programs(device: &Device, geometry: Geometry, pipelines: Pipelines) -> Self {
        let renderer = GpuRenderer::with_programs(device.clone(), geometry, pipelines).unwrap();
        let screen = Rc::new(ScreenImage::default());
        Self::with_renderer(renderer.with_screen(screen.clone()), screen)
    }
}

impl<R: Renderer + 'static> Bench<R> {
    pub fn with_renderer(renderer: R, screen: Rc<ScreenImage>) -> Self {
        let renderer = Rc::new(RefCell::new(renderer));
        let mut bench = Self {
            engine: GraphicsEngine::with_renderer(Box::new(Shared(renderer.clone()))),
            renderer,
            screen,
            memory: Memory::new([0; 0x1000]),
            writes_all: false,
        };
        bench.store(TARGET, &[OLD; (SIDE * SIDE) as usize]);
        let commands = [
            0x1008_0000,                     // the high bits of the addresses
            0x1280_011C, // through mode, a color of 32 bits and a position of 16 bits
            0x9C00_1000, // the color buffer
            0x9D00_0000 | SIDE, // its stride
            FORMAT_8888, // its format
            0x1600_0000 | 1023 << 10 | 1023, // the end of the region
            scissor_end(SIDE - 1, SIDE - 1),
        ];
        bench.run(&commands).unwrap();
        bench
    }

    pub fn store(&mut self, at: u32, words: &[u32]) {
        for (at, word) in (at..).step_by(4).zip(words) {
            let bytes = word.to_le_bytes();
            self.memory.write(PhysAddr(at), bytes).unwrap();
        }
    }

    /// Reads the memory after the list, so the renderer draws all pixels.
    pub fn run(&mut self, commands: &[u32]) -> Result<(), Fault> {
        self.run_without_a_reader(commands)?;
        self.memory.read::<1>(PhysAddr(TARGET)).map(|_| ())
    }

    pub fn run_without_a_reader(&mut self, commands: &[u32]) -> Result<(), Fault> {
        self.store(LIST, &[commands, &[END]].concat());
        self.engine.write(LIST_REGISTER, LIST, &mut self.memory)?;
        self.engine.write(RUN_REGISTER, 1, &mut self.memory)?;
        if self.writes_all {
            self.write_all();
        }
        Ok(())
    }

    /// Runs the commands and then draws all corners with the depth 0.
    pub fn draw(
        &mut self,
        commands: &[u32],
        primitive: u32,
        corners: &[Corner],
    ) -> Result<(), Fault> {
        let corners: Vec<DeepCorner> = corners.iter().map(|&corner| (corner, 0)).collect();
        self.draw_deep(commands, primitive, &corners)
    }

    pub fn draw_deep(
        &mut self,
        commands: &[u32],
        primitive: u32,
        corners: &[DeepCorner],
    ) -> Result<(), Fault> {
        let words: Vec<u32> = corners
            .iter()
            .flat_map(|&((x, y, color), depth)| {
                let position = u32::from(x as u16) | u32::from(y as u16) << 16;
                [color, position, depth.into()]
            })
            .collect();
        self.store(VERTICES, &words);
        let draw = [0x0100_2000, primitive | corners.len() as u32];
        self.run(&[commands, &draw].concat())
    }

    pub fn store_textured(&mut self, corners: &[TexturedCorner]) {
        let pair = |low: u16, high: u16| u32::from(low) | u32::from(high) << 16;
        let words: Vec<u32> = corners
            .iter()
            .flat_map(|&(u, v, (x, y, color))| [pair(u, v), color, pair(x as u16, y as u16), 0])
            .collect();
        self.store(VERTICES, &words);
    }

    /// Same as `draw`, with texture coordinates in pixels.
    pub fn draw_textured(
        &mut self,
        commands: &[u32],
        primitive: u32,
        corners: &[TexturedCorner],
    ) -> Result<(), Fault> {
        self.store_textured(corners);
        let vertices = [0x0100_2000, primitive | corners.len() as u32];
        self.run(&[&[0x1280_011E], commands, &vertices].concat())
    }

    /// Resets the graphics engine.
    pub fn reset(&mut self) {
        self.engine.write(0, 1, &mut self.memory).unwrap();
    }

    /// Writes all pixels to the memory, also those that nothing reads.
    pub fn write_all(&mut self) {
        self.try_to_write_all().unwrap();
    }

    pub fn try_to_write_all(&mut self) -> Result<(), Fault> {
        self.engine.write_back(&mut self.memory)
    }

    /// The bytes of a saved state with the engine and the memory.
    pub fn save(&mut self) -> Vec<u8> {
        self.write_all();
        let mut file = StateFile::save();
        EngineDevice::state(&mut self.engine, &mut file).unwrap();
        self.memory.state(&mut file).unwrap();
        file.into_bytes().unwrap()
    }

    pub fn state(&self) -> &State {
        self.engine.state()
    }

    pub fn pixel(&self, x: u32, y: u32) -> u32 {
        let at = PhysAddr(TARGET + (y * SIDE + x) * 4);
        u32::from_le_bytes(self.memory.read(at).unwrap())
    }

    /// Compares all pixels with the function.
    pub fn assert_pixels(&self, name: &str, expected: impl Fn(u32, u32) -> u32) {
        for y in 0..SIDE {
            for x in 0..SIDE {
                let (pixel, expected) = (self.pixel(x, y), expected(x, y));
                assert_eq!(pixel, expected, "{name}: ({x}, {y}) is {pixel:#x}");
            }
        }
    }
}

/// The last pixel of the scissor area.
pub fn scissor_end(x: u32, y: u32) -> u32 {
    0xD500_0000 | y << 10 | x
}

/// The GE does not change alpha without the stencil test.
pub fn drawn(color: u32) -> u32 {
    color & 0xFF_FFFF | OLD & 0xFF00_0000
}
