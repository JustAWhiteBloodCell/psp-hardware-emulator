use super::{
    recorder::{Call, Recorder},
    *,
};

const SOURCE: u32 = 0x0810_0000;
const TARGET: u32 = 0x0400_0000;
const PIXELS_16: u32 = 0xEA00_0000;
const PIXELS_32: u32 = 0xEA00_0001;

/// Y is in bits 10 to 19.
fn pair(x: u32, y: u32) -> u32 {
    y << 10 | x
}

/// A copy of 2 x 2 pixels from (1, 1) to (2, 0). The strides are 8 and 16.
fn list(source: u32, target: u32, start: u32) -> Vec<u32> {
    let high = |address: u32| (address >> 24) << 16;
    vec![
        0xB200_0000 | source & 0xFF_FFFF,
        0xB300_0008 | high(source),
        0xB400_0000 | target & 0xFF_FFFF,
        0xB500_0010 | high(target),
        0xEB00_0000 | pair(1, 1),
        0xEC00_0000 | pair(2, 0),
        0xEE00_0000 | pair(1, 1),
        start,
        END,
    ]
}

fn words(bench: &Bench, at: u32, count: u32) -> Vec<u32> {
    let addresses = (0..count).map(|index| PhysAddr(at + index * 4));
    let words = addresses.map(|at| u32::from_le_bytes(bench.memory.read(at).unwrap()));
    words.collect()
}

#[test]
fn a_copy_moves_pixels_of_32_bits() {
    let mut bench = Bench::new();
    let pixels: Vec<u32> = (0..24).collect();
    bench.store(SOURCE, &pixels);
    bench.run(&list(SOURCE, TARGET, PIXELS_32)).unwrap();
    assert_eq!(words(&bench, TARGET, 5), [0, 0, 9, 10, 0]);
    assert_eq!(words(&bench, TARGET + 64, 5), [0, 0, 17, 18, 0]);
}

#[test]
fn a_copy_moves_pixels_of_16_bits() {
    let mut bench = Bench::new();
    let pixels: Vec<u32> = (0..12)
        .map(|index| ((index * 2 + 1) << 16) | (index * 2))
        .collect();
    bench.store(SOURCE, &pixels);
    bench.run(&list(SOURCE, TARGET, PIXELS_16)).unwrap();
    assert_eq!(words(&bench, TARGET, 3), [0, 10 << 16 | 9, 0]);
    assert_eq!(words(&bench, TARGET + 32, 3), [0, 18 << 16 | 17, 0]);
}

#[test]
fn a_copy_sees_the_pixels_of_an_earlier_draw() {
    let recorder = Recorder::default();
    let engine = GraphicsEngine::with_renderer(Box::new(recorder.clone()));
    let mut bench = Bench::with_engine(engine);
    // One point. The renderer writes its pixel to the start of the color buffer.
    let mut commands = vec![BASE, 0x0100_2000, 0x1280_0100, 0x9C00_0000, 0x0400_0001];
    let mut copy = list(TARGET, SOURCE, PIXELS_32);
    copy[4] = 0xEB00_0000;
    copy[5] = 0xEC00_0000;
    commands.extend(copy);
    bench.run(&commands).unwrap();
    assert_eq!(bench.memory.read(PhysAddr(SOURCE)), Ok(Recorder::PIXEL));
    let calls = recorder.take();
    assert!(
        matches!(calls[..], [Call::Draw { .. }, Call::WriteBack]),
        "{calls:?}"
    );
}

/// The lines go from top to bottom, so a copy to a lower address is correct.
#[test]
fn a_copy_can_move_an_area_up() {
    let mut bench = Bench::new();
    let pixels: Vec<u32> = (0..32).collect();
    bench.store(SOURCE, &pixels);
    let mut commands = list(SOURCE, SOURCE, PIXELS_32);
    commands[3] = 0xB508_0008;
    commands[4] = 0xEB00_0000 | pair(0, 1);
    commands[5] = 0xEC00_0000;
    bench.run(&commands).unwrap();
    assert_eq!(words(&bench, SOURCE, 3), [8, 9, 2]);
    assert_eq!(words(&bench, SOURCE + 32, 3), [16, 17, 10]);
}

#[test]
fn a_line_that_changes_its_own_source_is_a_fault() {
    let mut commands = list(SOURCE, SOURCE, PIXELS_32);
    commands[4] = 0xEB00_0000;
    commands[5] = 0xEC00_0000 | pair(1, 0);
    let fault = Bench::new().run(&commands).unwrap_err();
    assert!(fault.to_string().contains("overlap"), "{fault}");
}

#[test]
fn a_stride_of_more_than_1024_is_a_fault() {
    for (index, command) in [(1, 0xB308_0408), (3, 0xB504_0408)] {
        let mut commands = list(SOURCE, TARGET, PIXELS_32);
        commands[index] = command;
        let fault = Bench::new().run(&commands).unwrap_err();
        assert!(fault.to_string().contains("stride"), "{fault}");
    }
}

#[test]
fn a_copy_outside_the_memory_is_a_fault() {
    // The last range of the graphics memory ends there.
    let end = 0x0480_0000 - 16;
    let fault = Bench::new().run(&list(SOURCE, end, PIXELS_32)).unwrap_err();
    assert_eq!(fault, Fault::Unmapped(PhysAddr(end + 64 + 8)));
}
