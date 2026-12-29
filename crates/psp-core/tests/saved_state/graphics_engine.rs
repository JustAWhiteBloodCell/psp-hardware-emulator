//! The lists in these tests are invented.

use crate::device::{check, load, save, without_last_section};
use psp_core::{
    access::Access,
    address::PhysAddr,
    bus::Bus,
    device::Device,
    fault::Fault,
    graphics_engine::{
        GraphicsEngine, Stalls,
        renderer::{Draw, Renderer, Vertex},
        state::State,
    },
    memory::Memory,
    saved_state::{StateError, StateFile},
};
use std::{cell::RefCell, ops::Range, rc::Rc};

const RUN: u32 = 0x100;
const LIST: u32 = 0x108;
const STALL: u32 = 0x10C;
const START: u32 = 0x1000;
const SIZE: u32 = 0x1000;

/// Commands that change the state and not the memory.
const SETTINGS: [u32; 9] = [
    0x1000_0000, // the high bits of an address
    0x0100_2000, // vertices
    0x0200_3000, // indices
    0x1300_0001, // offset
    0x5500_1234, // a color of the material
    0x3A00_0000, // world matrix, value 0
    0x3B3F_8000,
    0x3B40_0000,
    0xB000_4000, // palette address
];
/// A call with a second call in it. The engine waits in the second one.
/// The offsets before the two calls are 0x200 and 0x100.
const CALL: u32 = 0x0A00_0F00;
const SECOND_CALL: u32 = 0x0A00_1100;
const RETURN: u32 = 0x0B00_0000;
const OFFSET: u32 = 0x1300_0000;
const SIGNAL: u32 = 0x0E00_0001;
const LOAD_PALETTE: u32 = 0xC400_0001;
const SINGLE_VERTEX: u32 = 0xF700_0000;
const END: u32 = 0x0C00_0000;

struct Bench {
    engine: GraphicsEngine,
    memory: Memory,
}

impl Bench {
    /// The list stopped at the stall address, in the second call.
    fn stalled() -> Self {
        let mut bench = Self {
            engine: GraphicsEngine::default(),
            memory: Memory::local_ram(),
        };
        let first = [
            &SETTINGS[..],
            &[OFFSET | 2, LOAD_PALETTE, SINGLE_VERTEX, CALL],
        ]
        .concat();
        bench.store(START, &first);
        bench.store(START + 4 * first.len() as u32, &[0x5600_0007, SIGNAL, END]);
        bench.store(0x1100, &[OFFSET | 1, SECOND_CALL, RETURN]);
        bench.store(0x1200, &[OFFSET | 3, 0x5800_0002, RETURN]);
        bench.store(0x4000, &[0x0403_0201, 0x0807_0605]);
        for (offset, value) in [
            (0x200, 1),
            (0x308, 0xF),
            (0x400, 4),
            (LIST, START),
            (STALL, 0x1204),
            (RUN, 1),
        ] {
            bench.write(offset, value);
        }
        bench
    }

    fn store(&mut self, at: u32, commands: &[u32]) {
        for (at, command) in (at..).step_by(4).zip(commands) {
            let bytes = command.to_le_bytes();
            self.memory.write(PhysAddr(at), bytes).unwrap();
        }
    }

    fn write(&mut self, offset: u32, value: u32) {
        write(&mut self.engine, offset, value, &mut self.memory);
    }
}

fn write(engine: &mut GraphicsEngine, offset: u32, value: u32, memory: &mut Memory) {
    engine.write(offset, value, memory).unwrap();
}

#[test]
fn a_stalled_list_continues() {
    let mut bench = Bench::stalled();
    assert_eq!(bench.engine.read(LIST), Ok(0x1204), "the stall");
    assert_eq!(bench.engine.read(RUN), Ok(1 | 1 << 9), "two calls");
    let bytes = save(&mut bench.engine);
    let mut loaded = load(GraphicsEngine::default(), &bytes).unwrap();
    for engine in [&mut bench.engine, &mut loaded] {
        write(engine, STALL, 0, &mut bench.memory);
        assert_ne!(engine.interrupts(), 0);
    }
    assert_eq!(
        loaded.state().palette_data(),
        bench.engine.state().palette_data()
    );
    assert_ne!(loaded.state().palette_data()[..8], [0; 8]);
    assert_eq!(save(&mut loaded), save(&mut bench.engine));
    check(SIZE, GraphicsEngine::default, bench.engine);
}

#[test]
fn the_registers_of_a_stalled_list_are_in_the_state() {
    check(SIZE, GraphicsEngine::default, Bench::stalled().engine);
}

/// A test of a box sets this flag for the next conditional jump.
#[test]
fn the_flag_for_a_jump_is_in_the_state() {
    let mut engine = GraphicsEngine::default();
    let memory = &mut Memory::local_ram();
    for (offset, value) in [(LIST, START), (STALL, START), (RUN, 3)] {
        write(&mut engine, offset, value, memory);
    }
    assert_eq!(engine.read(RUN), Ok(3));
    check(SIZE, GraphicsEngine::default, engine);
}

/// The registers show the value 5 in the projection matrix, but a draw does not use it.
fn after_too_many_matrix_values() -> GraphicsEngine {
    let mut bench = Bench {
        engine: GraphicsEngine::default(),
        memory: Memory::local_ram(),
    };
    bench.store(START, &[0x3C00_000B, 0x3D00_0004, 0x3D00_0005, END]);
    bench.write(LIST, START);
    bench.write(RUN, 1);
    bench.engine
}

const VIEW_INDEX: u32 = 0x800 + 0x3C * 4;
const PROJECTION: u32 = 0xDE0;

#[test]
fn both_values_of_a_matrix_are_in_the_state() {
    let mut engine = after_too_many_matrix_values();
    let mut loaded = load(GraphicsEngine::default(), &save(&mut engine)).unwrap();
    assert_eq!(loaded.read(PROJECTION), Ok(5));
    assert_eq!(loaded.read(VIEW_INDEX), Ok(0x3C00_000D));
    assert_eq!(loaded.state().projection_matrix(), [0.0; 16]);
    let memory = &mut Memory::local_ram();
    memory
        .write(PhysAddr(START), 0x3D00_0006u32.to_le_bytes())
        .unwrap();
    memory
        .write(PhysAddr(START + 4), END.to_le_bytes())
        .unwrap();
    write(&mut loaded, LIST, START, memory);
    write(&mut loaded, RUN, 1, memory);
    assert_eq!(loaded.read(PROJECTION + 4), Ok(6));
    assert_eq!(loaded.state().projection_matrix(), [0.0; 16]);
    check(SIZE, GraphicsEngine::default, engine);
}

/// An old state has only the values that a draw uses.
#[test]
fn an_old_state_shows_the_values_of_a_draw() {
    let bytes = save(&mut after_too_many_matrix_values());
    let old = without_last_section(&bytes);
    let mut loaded = load(GraphicsEngine::default(), &old).unwrap();
    assert_eq!(loaded.read(PROJECTION - 4), Ok(4));
    assert_eq!(loaded.read(PROJECTION), Ok(0));
}

/// Writes one pixel, which a GPU keeps until the engine asks for it.
struct Gpu;

const PIXEL: PhysAddr = PhysAddr(0x0400_0000);

impl Renderer for Gpu {
    fn draw(&mut self, _: &Draw<'_>, _: &State, _: &mut Memory) -> Result<(), Fault> {
        Ok(())
    }

    fn write_back(&mut self, _: &Range<u64>, memory: &mut Memory) -> Result<(), Fault> {
        memory.write(PIXEL, [1, 2, 3, 4])
    }
}

fn bus() -> Bus {
    let mut bus = Bus::new(Memory::new([0; 0x1000]));
    let engine = GraphicsEngine::with_renderer(Box::new(Gpu)).with_stalls(Stalls::Fast);
    bus.attach(PhysAddr(0x1D40_0000), SIZE, Box::new(engine));
    bus
}

/// A list draws a point and then waits, so the GPU has pixels that the memory does not have.
#[test]
fn a_save_needs_the_pixels_of_the_gpu() {
    let list = [
        0x1008_0000,
        0x0100_2000,
        0x1280_0100,
        0x9D04_0200,
        0xD500_0000 | 271 << 10 | 479,
        0x0400_0001,
    ];
    let mut bus = bus();
    for (at, command) in (0x0800_1000..).step_by(4).zip(list) {
        bus.write32(PhysAddr(at), command).unwrap();
    }
    for (offset, value) in [(LIST, 0x0800_1000), (STALL, 0x0800_1018), (RUN, 1)] {
        bus.write32(PhysAddr(0x1D40_0000 + offset), value).unwrap();
    }
    assert_eq!(bus.read32(PIXEL), Ok(0), "the pixel is still in the GPU");
    let error = bus.state(&mut StateFile::save()).unwrap_err();
    assert!(matches!(error, StateError::Invalid { .. }), "{error}");
    bus.write_back().unwrap();
    assert_eq!(bus.read32(PIXEL), Ok(0x0403_0201));
    assert_eq!(bus.state(&mut StateFile::save()), Ok(()));
}

/// Runs the list up to its last command and saves the state. Then the engine and the loaded one run
/// the last command, and the renderer of the loaded one gets the same draw.
fn finish_after_a_load(list: &[u32], is_correct: bool) {
    let mut memory = Memory::new([0; 0x1000]);
    for (at, command) in (0x0800_1000..).step_by(4).zip(list) {
        memory.write(PhysAddr(at), command.to_le_bytes()).unwrap();
    }
    memory.write(PhysAddr(0x0800_2000), [1; 16]).unwrap();
    let new = |draws: &Draws| GraphicsEngine::with_renderer(Box::new(Record(draws.clone())));
    let (draws, loaded_draws) = (Draws::default(), Draws::default());
    let mut engine = new(&draws);
    let end = 0x0800_1000 + list.len() as u32 * 4;
    for (offset, value) in [(LIST, 0x0800_1000), (STALL, end - 4), (RUN, 1)] {
        write(&mut engine, offset, value, &mut memory);
    }
    // A save of the machine also opens the graphics memory first.
    memory.read::<1>(PIXEL).unwrap();
    let bytes = save(&mut engine);
    let mut loaded = load(new(&loaded_draws), &bytes).unwrap();
    assert_eq!(save(&mut loaded), bytes);
    draws.take();
    for engine in [&mut engine, &mut loaded] {
        let result = engine.write(STALL, end, &mut memory);
        memory.read::<1>(PIXEL).unwrap();
        assert_eq!(result.is_ok(), is_correct, "{result:?}");
    }
    assert_eq!(save(&mut loaded), save(&mut engine));
    assert_eq!(loaded_draws.take(), draws.take());
}

type Draws = Rc<RefCell<Vec<(Vec<Vertex>, bool)>>>;

/// Keeps the vertices of each draw, and if it has smooth shading.
struct Record(Draws);

impl Renderer for Record {
    fn draw(&mut self, draw: &Draw<'_>, state: &State, _: &mut Memory) -> Result<(), Fault> {
        let draw = (draw.vertices.to_vec(), state.has_smooth_shading());
        self.0.borrow_mut().push(draw);
        Ok(())
    }

    fn write_back(&mut self, _: &Range<u64>, _: &mut Memory) -> Result<(), Fault> {
        Ok(())
    }
}

/// The list waits before the second triangle of a strip. After a change of the state, the GE does not
/// know how to draw it.
#[test]
fn an_incomplete_shape_is_in_the_state() {
    for (command, is_correct) in [(0x5000_0000, true), (0x5000_0001, false)] {
        let start = [0x1008_0000, 0x0100_2000, 0x1280_0100, 0x0404_0003];
        finish_after_a_load(&[&start[..], &[command, 0x0407_0001]].concat(), is_correct);
    }
}

/// The first vertex has a color, a fog and a switch, and the second vertex completes the line.
#[test]
fn an_incomplete_shape_of_single_vertices_is_in_the_state() {
    let first = [0xF033_1234, 0xF612_3456, 0xF800_0078, 0xF704_0199];
    let second = [0xF033_2345, 0xF800_0009, 0xF700_0711];
    finish_after_a_load(&[&first[..], &second].concat(), true);
}
