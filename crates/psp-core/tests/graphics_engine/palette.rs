use super::{
    recorder::{Call, Recorder},
    *,
};

const PALETTE: u32 = 0x0810_0000;
const ADDRESS: u32 = 0xB010_0000;
const ADDRESS_HIGH: u32 = 0xB108_0000;
const LOAD: u32 = 0xC400_0000;
const PALETTE_SIZE: usize = 1024;

/// A bench with the bytes 1, 2, 3 and 4 in each word of the memory of the palette.
fn bench() -> Bench {
    let mut bench = Bench::new();
    bench.store(PALETTE, &[0x0403_0201; 1024]);
    bench
}

/// The number of bytes at the start that a load changed.
fn loaded(bench: &Bench) -> usize {
    let palette = bench.engine.state().palette_data();
    let count = palette.iter().take_while(|&&byte| byte != 0).count();
    assert!(palette[count..].iter().all(|&byte| byte == 0));
    count
}

#[test]
fn a_load_copies_blocks_of_32_bytes() {
    for (blocks, expected) in [(0, 0), (1, 32), (32, PALETTE_SIZE), (63, PALETTE_SIZE)] {
        let mut bench = bench();
        let list = [ADDRESS, ADDRESS_HIGH, LOAD | blocks, END];
        bench.run(&list).unwrap();
        assert_eq!(loaded(&bench), expected, "{blocks} blocks");
    }
}

#[test]
fn a_load_keeps_the_bytes_of_the_memory() {
    let mut bench = bench();
    bench.run(&[ADDRESS, ADDRESS_HIGH, LOAD | 1, END]).unwrap();
    assert_eq!(bench.engine.state().palette_data()[..5], [1, 2, 3, 4, 1]);
}

/// The memory can change after the load, and the palette does not.
#[test]
fn only_a_load_changes_the_palette() {
    let mut bench = bench();
    bench.run(&[ADDRESS, ADDRESS_HIGH, LOAD | 1, END]).unwrap();
    bench.store(PALETTE, &[0; 8]);
    bench.run(&[ADDRESS, ADDRESS_HIGH, END]).unwrap();
    assert_eq!(loaded(&bench), 32);
}

#[test]
fn a_load_sees_the_pixels_of_an_earlier_draw() {
    let recorder = Recorder::default();
    let engine = GraphicsEngine::with_renderer(Box::new(recorder.clone()));
    let mut bench = Bench::with_engine(engine);
    let draw = [BASE, 0x0100_2000, 0x1280_0100, 0x9C00_0000, 0x0400_0001];
    let load = [0xB000_0000, 0xB104_0000, LOAD | 1, END];
    bench.run(&[&draw[..], &load].concat()).unwrap();
    assert_eq!(bench.engine.state().palette_data()[..4], Recorder::PIXEL);
    let calls = recorder.take();
    assert!(
        matches!(calls[..], [Call::Draw { .. }, Call::WriteBack]),
        "{calls:?}"
    );
}

#[test]
fn a_palette_outside_the_memory_is_a_fault() {
    let fault = Bench::new().run(&[ADDRESS, 0xB10F_0000, LOAD | 1, END]);
    assert_eq!(fault, Err(Fault::Unmapped(PhysAddr(0x0F10_0000))));
}
