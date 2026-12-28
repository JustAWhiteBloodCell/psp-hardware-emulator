//! A graphics engine with a watch. The lists and the renderer are invented.

use psp::draw_watch::{DrawWatch, WatchingRenderer};
use psp_core::{
    address::PhysAddr,
    device::Device as _,
    fault::Fault,
    graphics_engine::{
        GraphicsEngine,
        renderer::{Draw, Renderer},
        state::State,
    },
    memory::Memory,
    scanout::Framebuffer,
    screen::PixelFormat,
};
use std::{cell::Cell, ops::Range, rc::Rc};

const LIST: u32 = 0x0810_0000;
const VERTICES: u32 = 0x0820_0000;
const COLORS: u32 = 0x0400_0000;
pub const STRIDE: u32 = 512;
pub const RED: u32 = 0xFF00_00FF;
pub const GREEN: u32 = 0xFF00_FF00;
pub const BLUE: u32 = 0xFFFF_0000;

/// Two corners and a color.
pub type Rectangle = ([u16; 2], [u16; 2], u32);

pub const LEFT: Rectangle = ([0, 0], [10, 10], RED);
pub const MIDDLE: Rectangle = ([5, 5], [20, 10], GREEN);
pub const RIGHT: Rectangle = ([18, 0], [30, 10], BLUE);

/// Fills rectangles in 32 bits. As the GPU, it keeps the pixels until the next write.
#[derive(Default)]
struct Painter {
    pixels: Vec<(u32, u32)>,
    writes: Rc<Cell<u32>>,
}

impl Renderer for Painter {
    fn draw(&mut self, draw: &Draw<'_>, state: &State, _: &mut Memory) -> Result<(), Fault> {
        let start = state.color_buffer().address.0;
        let [first, last] = draw.vertices else {
            panic!("a rectangle has two vertices");
        };
        let [left, top, _] = first.position.map(|number| number as u32);
        let [right, bottom, _] = last.position.map(|number| number as u32);
        let color = u32::from_le_bytes(last.color);
        for (x, y) in (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y))) {
            self.pixels.push((start + (y * STRIDE + x) * 4, color));
        }
        Ok(())
    }

    fn write_back(&mut self, _: &Range<u64>, memory: &mut Memory) -> Result<(), Fault> {
        self.writes.set(self.writes.get() + 1);
        for (at, color) in self.pixels.drain(..) {
            memory.write(PhysAddr(at), color.to_le_bytes())?;
        }
        Ok(())
    }

    fn show(&mut self, _: &Framebuffer) -> Result<bool, Fault> {
        Ok(true)
    }
}

pub struct Bench {
    engine: GraphicsEngine,
    memory: Memory,
    pub watch: Rc<dyn DrawWatch>,
    /// The address of the color buffer.
    pub colors: u32,
    /// How many times the renderer wrote its pixels.
    pub writes: Rc<Cell<u32>>,
}

impl Bench {
    pub fn new(watch: impl DrawWatch + 'static) -> Self {
        let watch: Rc<dyn DrawWatch> = Rc::new(watch);
        let painter = Painter::default();
        let writes = painter.writes.clone();
        let renderer = WatchingRenderer::new(Box::new(painter), watch.clone());
        Self {
            engine: GraphicsEngine::with_renderer(Box::new(renderer)),
            memory: Memory::new([0; 0x1000]),
            watch,
            colors: COLORS,
            writes,
        }
    }

    fn store(&mut self, start: u32, words: &[u32]) {
        for (at, word) in (start..).step_by(4).zip(words) {
            self.memory.write(PhysAddr(at), word.to_le_bytes()).unwrap();
        }
    }

    /// Draws all rectangles with one list.
    pub fn draw(&mut self, frame: u64, rectangles: &[Rectangle]) {
        self.watch.start_frame(frame);
        let corner = |[x, y]: [u16; 2], color| [color, u32::from(y) << 16 | u32::from(x), 0];
        let corners = rectangles
            .iter()
            .flat_map(|&(first, last, color)| [corner(first, color), corner(last, color)]);
        let vertices: Vec<u32> = corners.flatten().collect();
        self.store(VERTICES, &vertices);
        let mut list = vec![
            0x1008_0000,
            0x1280_011C, // through mode, a color of 32 bits and positions of 16 bits
            0x9C00_0000 | self.colors & 0xFF_FFFF,
            0x9D04_0000 | STRIDE,
            0xD200_0003,
            0xD500_0000 | 271 << 10 | 479,
            0x0120_0000,
        ];
        list.extend(rectangles.iter().map(|_| 0x0406_0002));
        list.push(0x0C00_0000);
        self.store(LIST, &list);
        self.engine.write(0x108, LIST, &mut self.memory).unwrap();
        self.engine.write(0x100, 1, &mut self.memory).unwrap();
    }

    /// Tells if the renderer behind the watch shows the color buffer.
    pub fn shows_picture(&self) -> bool {
        let picture = Framebuffer {
            address: PhysAddr(self.colors),
            stride: STRIDE as usize,
            format: PixelFormat::Rgba8888,
        };
        self.memory.show(&picture).unwrap()
    }

    /// The lines of the text after the run.
    pub fn report(&self) -> Vec<String> {
        self.watch.to_string().lines().map(String::from).collect()
    }
}
