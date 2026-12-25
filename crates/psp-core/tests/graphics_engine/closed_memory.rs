//! The pixels stay in the renderer until a different part needs them.
//! See docs/design.md#closed-graphics-memory

use super::{
    recorder::{Call, Recorder},
    *,
};
use psp_core::{bus::Bus, saved_state::StateFile};

const DRAW: u32 = 0x0400_0001;
/// A color buffer of 480 x 272 pixels in the graphics memory, and vertices in the main RAM.
const SETTINGS: [u32; 9] = [
    BASE,
    0x0100_2000,
    // Through mode, with a position of 16 bits.
    0x1280_0100,
    0x9C00_1000,
    0x9D04_0200,
    0x9E10_0000,
    0x9F04_0200,
    0xD200_0003,
    0xD500_0000 | 271 << 10 | 479,
];
const TARGET: PhysAddr = PhysAddr(0x0400_1000);
const REGISTERS: u32 = 0x1D40_0000;

fn bench() -> (Bench, Recorder) {
    let recorder = Recorder::default();
    let engine = GraphicsEngine::with_renderer(Box::new(recorder.clone()));
    (Bench::with_engine(engine), recorder)
}

/// The number of write-backs after the last call.
fn write_backs(recorder: &Recorder) -> usize {
    let calls = recorder.take();
    calls
        .iter()
        .filter(|&call| *call == Call::WriteBack)
        .count()
}

/// Runs the commands, with a stall after each one from the first draw. Nobody reads the memory.
fn run_with_stalls(bench: &mut Bench, settings: &[u32], commands: &[u32]) {
    let list = [&SETTINGS, settings, commands, &[END]].concat();
    bench.store(START, &list);
    bench.write(LIST, START).unwrap();
    let first = START + (SETTINGS.len() + settings.len()) as u32 * 4;
    bench.write(STALL, first).unwrap();
    bench.write(RUN, 1).unwrap();
    for number in 1..=commands.len() as u32 + 1 {
        bench.write(STALL, first + number * 4).unwrap();
    }
}

#[test]
fn a_stall_without_a_reader_writes_no_pixels() {
    let (mut bench, recorder) = bench();
    run_with_stalls(&mut bench, &[], &[DRAW; 5]);
    run_with_stalls(&mut bench, &[], &[DRAW; 5]);
    assert_eq!(write_backs(&recorder), 0);
    assert_eq!(bench.memory.read(TARGET), Ok(Recorder::PIXEL));
    assert_eq!(bench.memory.read(TARGET), Ok(Recorder::PIXEL));
    assert_eq!((write_backs(&recorder), bench.memory.openings()), (1, 1));
}

/// The CPU writes a byte between two draws. The pixels come first, and the second draw sees the byte.
#[test]
fn the_next_draw_sees_a_write_of_the_cpu() {
    let (mut bench, recorder) = bench();
    run_with_stalls(&mut bench, &[], &[DRAW]);
    bench.memory.write(TARGET, [9]).unwrap();
    assert_eq!(write_backs(&recorder), 1);
    assert_eq!(bench.memory.read(TARGET), Ok([9, 2, 3, 4]));
    let copy = [
        0xB200_1000,
        0xB304_0010,
        0xB400_0000,
        0xB508_0010,
        0xEB00_0000,
        0xEC00_0000,
        0xEE00_0000,
        0xEA00_0001,
    ];
    run_with_stalls(&mut bench, &[], &copy);
    assert_eq!(bench.memory.read(PhysAddr(0x0800_0000)), Ok([9, 2, 3, 4]));
}

/// The draw of an earlier list changed these addresses. Before, the memory always had its pixels.
#[test]
fn the_engine_reads_new_pixels_as_vertices_indices_and_commands() {
    let in_buffer = [0x1004_0000, 0x0100_1000];
    let cases = [
        ("vertices", [&in_buffer[..], &[DRAW]].concat(), 1),
        (
            "indices",
            vec![0x1280_0900, 0x1004_0000, 0x0200_1000, DRAW],
            1,
        ),
        ("a jump", vec![0x1004_0000, 0x0800_1004], 1),
        (
            "vertices before the buffer",
            vec![0x1004_0000, 0x0100_0FF0, DRAW],
            0,
        ),
        ("vertices in the main RAM", vec![DRAW], 0),
    ];
    for (name, commands, expected) in cases {
        let (mut bench, recorder) = bench();
        // The jump continues after the pixel, and the list ends there.
        bench.store(TARGET.0 + 4, &[END]);
        run_with_stalls(&mut bench, &[], &[DRAW]);
        assert_eq!(write_backs(&recorder), 0, "{name}");
        let list = [&SETTINGS, &commands[..], &[END]].concat();
        bench.store(START, &list);
        bench.write(LIST, START).unwrap();
        bench.write(STALL, 0).unwrap();
        bench.write(RUN, 1).unwrap();
        assert_eq!(write_backs(&recorder), expected, "{name}");
    }
}

#[test]
fn a_fault_in_a_list_keeps_the_earlier_pixels() {
    let (mut bench, _) = bench();
    run_with_stalls(&mut bench, &[], &[DRAW]);
    assert!(bench.run(&[0x100F_0000, 0x0100_2000, DRAW]).is_err());
    assert_eq!(bench.memory.read(TARGET), Ok(Recorder::PIXEL));
}

/// The state of a closed memory is that of an open one.
#[test]
fn a_saved_state_has_the_pixels() {
    let save = |reads_first: bool, writes_back: bool| {
        let (mut bench, _) = bench();
        run_with_stalls(&mut bench, &[], &[DRAW]);
        let mut bus = Bus::new(bench.memory);
        bus.attach(PhysAddr(REGISTERS), 0x1000, Box::new(bench.engine));
        if reads_first {
            assert_eq!(bus.memory.read(TARGET), Ok(Recorder::PIXEL));
        }
        if writes_back {
            bus.write_back().unwrap();
        }
        let mut file = StateFile::save();
        bus.state(&mut file).unwrap();
        file.into_bytes().unwrap()
    };
    let open = save(true, true);
    assert_eq!(save(false, true), open);
    assert_eq!(save(false, false), open);
    assert_eq!(save(true, false), open);
}
