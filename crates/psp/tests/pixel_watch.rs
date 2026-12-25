//! Finds the draw that changes a pixel. The lists and the renderer are invented.

use psp::pixel_watch::{PixelWatch, WatchingRenderer};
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
};
use std::{cell::Cell, rc::Rc};

const LIST: u32 = 0x0810_0000;
const VERTICES: u32 = 0x0820_0000;
const COLORS: u32 = 0x0400_0000;
const STRIDE: u32 = 512;
const RED: u32 = 0xFF00_00FF;
const GREEN: u32 = 0xFF00_FF00;
const BLUE: u32 = 0xFFFF_0000;

/// Two corners and a color.
type Rectangle = ([u16; 2], [u16; 2], u32);

const LEFT: Rectangle = ([0, 0], [10, 10], RED);
const MIDDLE: Rectangle = ([5, 5], [20, 10], GREEN);
const RIGHT: Rectangle = ([18, 0], [30, 10], BLUE);

/// Fills rectangles in 32 bits. As the GPU, it keeps the pixels until the next write.
#[derive(Default)]
struct Painter {
    pixels: Vec<(u32, u32)>,
    writes: Rc<Cell<u32>>,
}

impl Renderer for Painter {
    fn draw(&mut self, draw: &Draw<'_>, _: &State, _: &mut Memory) -> Result<(), Fault> {
        let [first, last] = draw.vertices else {
            panic!("a rectangle has two vertices");
        };
        let [left, top, _] = first.position.map(|number| number as u32);
        let [right, bottom, _] = last.position.map(|number| number as u32);
        let color = u32::from_le_bytes(last.color);
        for (x, y) in (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y))) {
            self.pixels.push((COLORS + (y * STRIDE + x) * 4, color));
        }
        Ok(())
    }

    fn write_back(&mut self, memory: &mut Memory) -> Result<(), Fault> {
        self.writes.set(self.writes.get() + 1);
        for (at, color) in self.pixels.drain(..) {
            memory.write(PhysAddr(at), color.to_le_bytes())?;
        }
        Ok(())
    }
}

struct Bench {
    engine: GraphicsEngine,
    memory: Memory,
    watch: Rc<PixelWatch>,
    writes: Rc<Cell<u32>>,
}

impl Bench {
    fn new(x: &str, y: &str, frame: &str) -> Self {
        let watch = Rc::new(PixelWatch::new(x, y, frame).unwrap());
        let painter = Painter::default();
        let writes = painter.writes.clone();
        let renderer = WatchingRenderer::new(painter, watch.clone());
        Self {
            engine: GraphicsEngine::with_renderer(Box::new(renderer)),
            memory: Memory::new([0; 0x1000]),
            watch,
            writes,
        }
    }

    fn store(&mut self, start: u32, words: &[u32]) {
        for (at, word) in (start..).step_by(4).zip(words) {
            self.memory.write(PhysAddr(at), word.to_le_bytes()).unwrap();
        }
    }

    /// Draws all rectangles with one list.
    fn draw(&mut self, frame: u64, rectangles: &[Rectangle]) {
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
            0x9C00_0000,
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

    /// The lines of the text after the run.
    fn report(&self) -> Vec<String> {
        self.watch.to_string().lines().map(String::from).collect()
    }
}

#[test]
fn it_names_the_draw_that_changes_the_pixel() {
    let mut bench = Bench::new("15", "7", "3");
    bench.draw(3, &[LEFT, MIDDLE, RIGHT]);
    let report = bench.report();
    assert_eq!(report.len(), 2, "{report:?}");
    let expected = "draw 2: 0x00000000 -> 0xFF00FF00, Rectangles with 2 vertices";
    assert!(report[0].starts_with(expected), "{report:?}");
    assert!(report[0].contains("color buffer 0x04000000"), "{report:?}");
    assert_eq!(
        report[1],
        "pixel (15, 7) in frame 3: 1 of 3 draws changed it"
    );
}

#[test]
fn it_names_all_draws_that_change_the_pixel() {
    let mut bench = Bench::new("19", "7", "1");
    bench.draw(1, &[LEFT, MIDDLE, RIGHT]);
    let report = bench.report();
    assert!(report[0].starts_with("draw 2: 0x00000000 -> 0xFF00FF00"));
    assert!(report[1].starts_with("draw 3: 0xFF00FF00 -> 0xFFFF0000"));
}

#[test]
fn only_the_frame_of_the_user_has_more_writes() {
    let mut bench = Bench::new("15", "7", "2");
    let mut writes = |frame| {
        let before = bench.writes.get();
        bench.draw(frame, &[LEFT, MIDDLE, RIGHT]);
        bench.writes.get() - before
    };
    assert_eq!(writes(1), 1, "the end of the list");
    assert!(writes(2) >= 4);
    assert_eq!(writes(3), 1);
    // The pixel had its color before.
    let expected = "pixel (15, 7) in frame 2: 0 of 3 draws changed it";
    assert_eq!(bench.report(), [expected]);
}

#[test]
fn a_pixel_that_no_draw_changes_gives_a_text() {
    let mut bench = Bench::new("40", "40", "1");
    bench.draw(1, &[LEFT]);
    let expected = "pixel (40, 40) in frame 1: 0 of 1 draws changed it";
    assert_eq!(bench.report(), [expected]);
}

#[test]
fn a_frame_without_draws_gives_a_text() {
    let mut bench = Bench::new("1", "1", "2");
    bench.draw(1, &[LEFT]);
    bench.watch.start_frame(2);
    let expected = "pixel (1, 1) in frame 2: there was no draw";
    assert_eq!(bench.report(), [expected]);
}

#[test]
fn a_frame_that_did_not_run_gives_a_text() {
    let mut bench = Bench::new("1", "1", "9");
    bench.draw(1, &[LEFT]);
    let expected = "pixel (1, 1) in frame 9: this frame did not run";
    assert_eq!(bench.report(), [expected]);
}

/// The user can load a state on the menu bar.
#[test]
fn a_second_run_of_the_frame_replaces_the_first_one() {
    let mut bench = Bench::new("1", "1", "1");
    bench.draw(1, &[LEFT, LEFT]);
    bench.draw(2, &[LEFT]);
    bench.draw(1, &[RIGHT]);
    let expected = "pixel (1, 1) in frame 1: 0 of 1 draws changed it";
    assert_eq!(bench.report(), [expected]);
}

/// A pixel after the stride is a pixel of the next line in the memory.
#[test]
fn a_pixel_outside_the_buffer_does_not_change() {
    let mut bench = Bench::new("512", "0", "1");
    bench.draw(1, &[([0, 0], [10, 10], RED)]);
    let expected = "pixel (512, 0) in frame 1: 0 of 1 draws changed it";
    assert_eq!(bench.report(), [expected]);
}

#[test]
fn an_error_names_the_value_that_is_not_correct() {
    let cases = [
        (["a", "1", "1"], "X is a"),
        (["1024", "1", "1"], "X is 1024"),
        (["1", "-1", "1"], "Y is -1"),
        (["1", "1024", "1"], "Y is 1024"),
        (["1", "1", "0"], "FRAME is 0"),
    ];
    for ([x, y, frame], expected) in cases {
        let error = PixelWatch::new(x, y, frame).err().unwrap();
        assert!(error.contains(expected), "{error}");
    }
}
