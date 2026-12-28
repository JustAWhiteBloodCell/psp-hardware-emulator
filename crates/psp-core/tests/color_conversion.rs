//! See docs/hardware/display.md#color-conversion

use psp_core::{
    color_conversion::ColorConversion, device::Device, dma_copy, dma_copy::Interrupts,
    fault::Fault, memory::Memory,
};

const DEVICE: &str = "color conversion";
const BUFFERS: u32 = 0x00;
const SIZE: u32 = 0x20;
const DESTINATION: u32 = 0x24;
const FORMAT: u32 = 0x2C;
const MATRIX: u32 = 0x30;
const LEVELS: u32 = 0x3C;
const CONTROL: u32 = 0x40;

const START: u32 = 0xD;
const LINE: u64 = 1 << 21;

const RAM: u32 = 0x0800_0000;
const OUTPUT: u32 = 0x0810_0000;
/// Each buffer has more space than a test uses.
const BUFFER_SIZE: u32 = 0x1000;
/// In the output, no conversion gives this byte.
const UNTOUCHED: u8 = 0xA5;

/// Red is the brightness, green is Cb and blue is Cr, so a test can see each input.
const SHOW_INPUTS: [u32; 3] = [128, 128 << 10, 128 << 20];
const NO_BLACK_LEVEL: u32 = 0x100;

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}

struct Bench {
    device: ColorConversion,
    interrupts: Interrupts,
    memory: Memory,
}

impl Bench {
    /// The size is in macroblocks.
    fn new(width: u32, height: u32) -> Self {
        let (_, mut interrupts) = dma_copy::new();
        let mut bench = Self {
            device: ColorConversion::new(&mut interrupts),
            interrupts,
            memory: Memory::new([0; 0x1000]),
        };
        for index in 0..8 {
            // The driver sets this bit for an address of a user program.
            let address = 0x4000_0000 | (RAM + index * BUFFER_SIZE);
            bench.write(BUFFERS + index * 4, address).unwrap();
        }
        bench.write(SIZE, height << 16 | width << 8).unwrap();
        bench.write(DESTINATION, OUTPUT).unwrap();
        bench.write(FORMAT, 512 << 8).unwrap();
        for (index, row) in (0..).zip(SHOW_INPUTS) {
            bench.write(MATRIX + index * 4, row).unwrap();
        }
        bench.write(LEVELS, NO_BLACK_LEVEL).unwrap();
        bench
    }

    fn write(&mut self, offset: u32, value: u32) -> Result<(), Fault> {
        self.device.write(offset, value, &mut self.memory)
    }

    /// Does the work of the machine also.
    fn start(&mut self) {
        self.write(CONTROL, START).unwrap();
        let conversion = self.device.take_conversion().unwrap();
        let lines = conversion.convert(|_| Ok(&self.memory)).unwrap();
        conversion.write(&lines, &mut self.memory).unwrap();
        assert!(self.device.take_conversion().is_none());
    }

    fn buffer(&mut self, index: u32) -> &mut [u8] {
        let address = psp_core::address::PhysAddr(RAM + index * BUFFER_SIZE);
        self.memory
            .slice_mut(address, BUFFER_SIZE as usize)
            .unwrap()
    }

    /// All pixels have this color.
    fn fill(&mut self, brightness: u8, cb: u8, cr: u8) {
        for index in 0..4 {
            self.buffer(index).fill(brightness);
        }
        for index in 4..8 {
            for pair in self.buffer(index).as_chunks_mut::<2>().0 {
                pair.copy_from_slice(&[cb, cr]);
            }
        }
    }

    fn output(&self, x: u32, y: u32) -> [u8; 4] {
        let address = OUTPUT + (y * 512 + x) * 4;
        self.memory
            .read(psp_core::address::PhysAddr(address))
            .unwrap()
    }
}

/// The offset of a pixel in its buffer of the brightness, for a picture with this height.
fn brightness_offset(x: usize, y: usize, height: usize) -> usize {
    x / 32 * height * 128 + y / 2 * 16 + x % 16
}

#[test]
fn the_registers_keep_their_values() {
    let mut bench = Bench::new(1, 1);
    let values = [
        (BUFFERS, 0x4812_3450),
        (BUFFERS + 0x1C, 0x0812_3450),
        (SIZE, 17 << 16 | 30 << 8),
        (DESTINATION, 0x4400_0000),
        (0x28, 0x0400_1000),
        (FORMAT, 512 << 8 | 1 << 1),
        (MATRIX, 0x3FFF_FFFF),
        (MATRIX + 4, 0x1234_5678),
        (MATRIX + 8, 1),
        (LEVELS, 0x1FF),
    ];
    for (offset, value) in values {
        assert_eq!(bench.write(offset, value), Ok(()), "{offset:#x}");
        assert_eq!(bench.device.read(offset), Ok(value), "{offset:#x}");
    }
}

#[test]
fn a_bit_after_the_matrix_values_is_a_fault() {
    let mut bench = Bench::new(1, 1);
    for (offset, value) in [(MATRIX, 1 << 30), (MATRIX + 8, 1 << 31), (LEVELS, 1 << 9)] {
        let fault = unsupported("the matrix value", value);
        assert_eq!(bench.write(offset, value), Err(fault));
    }
}

/// The two halves of 32 pixels and the even and odd lines are in different buffers.
#[test]
fn four_buffers_give_the_brightness() {
    let mut bench = Bench::new(3, 2);
    bench.fill(0, 128, 128);
    let pixels = [
        (0, 0, 0),
        (17, 0, 1),
        (2, 1, 2),
        (31, 31, 3),
        (32, 2, 0),
        (47, 31, 2),
    ];
    for (number, (x, y, buffer)) in (1..).zip(pixels) {
        bench.buffer(buffer)[brightness_offset(x, y, 2)] = number;
    }
    bench.start();
    for (number, (x, y, _)) in (1..).zip(pixels) {
        assert_eq!(bench.output(x as u32, y as u32), [number, 0, 0, 0]);
    }
    assert_eq!(bench.output(1, 0), [0; 4]);
}

/// Four pixels have one color.
#[test]
fn four_buffers_give_the_color() {
    let mut bench = Bench::new(3, 2);
    bench.fill(0, 128, 128);
    // The position, the buffer, and the offset of the pair in it.
    let blocks = [
        (0, 0, 4, 0),
        (18, 0, 5, 2),
        (0, 2, 6, 0),
        (30, 30, 7, 7 * 16 + 14),
        (32, 4, 4, 128 + 16),
    ];
    for (number, (_, _, buffer, offset)) in (1..).zip(blocks) {
        bench.buffer(buffer)[offset..offset + 2].copy_from_slice(&[128 + number, 160 + number]);
    }
    bench.start();
    for (number, (x, y, _, _)) in (1..).zip(blocks) {
        for (right, down) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let pixel = bench.output(x + right, y + down);
            assert_eq!(pixel, [0, number, 32 + number, 0], "{x} {y}");
        }
        assert_eq!(bench.output(x + 2, y), [0; 4]);
    }
}

/// The driver writes these values for video.
#[test]
fn the_matrix_of_the_driver_gives_the_usual_colors() {
    let colors = [
        ([16, 128, 128], [0, 0, 0]),
        ([235, 128, 128], [255, 255, 255]),
        // Less than black and more than white.
        ([0, 128, 128], [0, 0, 0]),
        ([255, 128, 128], [255, 255, 255]),
        ([81, 90, 240], [254, 0, 0]),
        ([41, 240, 110], [0, 0, 255]),
    ];
    for ([brightness, cb, cr], [red, green, blue]) in colors {
        let mut bench = Bench::new(1, 1);
        for (offset, value) in [
            (MATRIX, 0x0CC0_0095),
            (MATRIX + 4, 0x398F_3895),
            (MATRIX + 8, 0x0004_0895),
            (LEVELS, 0x110),
        ] {
            bench.write(offset, value).unwrap();
        }
        bench.fill(brightness, cb, cr);
        bench.start();
        assert_eq!(bench.output(15, 15), [red, green, blue, 0]);
    }
}

#[test]
fn the_output_has_four_formats() {
    for (format, expected) in [
        (0, vec![0xFF, 0x84, 0x40, 0]),
        (1, 0x443F_u16.to_le_bytes().to_vec()),
        (2, 0x221F_u16.to_le_bytes().to_vec()),
        (3, 0x048F_u16.to_le_bytes().to_vec()),
    ] {
        let mut bench = Bench::new(1, 1);
        bench.write(MATRIX + 4, 128 << 10 | 128).unwrap();
        bench.write(MATRIX + 8, 128 << 20).unwrap();
        bench.write(FORMAT, 512 << 8 | format << 1).unwrap();
        bench.fill(0xFF, 5, 0xC0);
        bench.start();
        let address = psp_core::address::PhysAddr(OUTPUT);
        let pixel = bench.memory.slice(address, expected.len()).unwrap();
        assert_eq!(pixel, expected, "{format}");
    }
}

#[test]
fn the_bytes_after_a_line_do_not_change() {
    let mut bench = Bench::new(1, 1);
    let address = psp_core::address::PhysAddr(OUTPUT);
    let size = 512 * 4 * 17;
    bench
        .memory
        .slice_mut(address, size)
        .unwrap()
        .fill(UNTOUCHED);
    bench.fill(0, 128, 128);
    bench.start();
    assert_eq!(bench.output(15, 15), [0; 4]);
    assert_eq!(bench.output(16, 0), [UNTOUCHED; 4]);
    assert_eq!(bench.output(0, 16), [UNTOUCHED; 4]);
}

/// See docs/hardware/graphics-memory.md#second-range
#[test]
fn the_output_can_be_in_a_different_range() {
    let mut bench = Bench::new(1, 1);
    bench.fill(200, 128, 128);
    // Lines of 16 pixels with 4 bytes, with no space between them.
    bench.write(FORMAT, 16 << 8).unwrap();
    bench.start();
    let start = psp_core::address::PhysAddr(OUTPUT);
    let expected = bench.memory.slice(start, 1024).unwrap().to_vec();
    assert_ne!(expected, [0; 1024]);
    bench.write(DESTINATION, 0x0420_0000).unwrap();
    bench.start();
    // The translation is off. The lines from 0 are at 0x600, and those from 0x200 are at 0x400.
    let written = psp_core::address::PhysAddr(0x0400_0400);
    assert_eq!(bench.memory.slice(written, 1024), Ok(&expected[..]));
}

/// See docs/hardware/dma.md#interrupts
#[test]
fn the_end_sends_the_interrupt_of_channel_1() {
    let mut bench = Bench::new(1, 1);
    assert_eq!(bench.device.interrupts(), 0);
    bench.start();
    assert_eq!(bench.device.read(CONTROL), Ok(START & !1));
    assert_eq!(bench.device.interrupts(), LINE);
    assert_eq!(bench.interrupts.read(0x04), Ok(1 << 1));

    let mut memory = Memory::new([0; 0x1000]);
    bench.interrupts.write(0x08, 1 << 1, &mut memory).unwrap();
    assert_eq!(bench.device.interrupts(), 0);
}

#[test]
fn a_program_can_stop_the_channel() {
    let mut bench = Bench::new(1, 1);
    assert_eq!(bench.write(CONTROL, 0), Ok(()));
    assert_eq!(bench.device.read(CONTROL), Ok(0));
    assert_eq!(bench.device.interrupts(), 0);
}

#[test]
fn a_setting_that_we_do_not_know_is_a_fault() {
    let one = 1 << 16 | 1 << 8;
    for (offset, value, what) in [
        // Six buffers.
        (SIZE, one | 1, "the size and the mode"),
        (SIZE, one | 1 << 1, "the size and the mode"),
        (SIZE, one | 1 << 2, "the size and the mode"),
        (SIZE, 1 << 8, "the size and the mode"),
        (SIZE, 1 << 16, "the size and the mode"),
        // The second output.
        (FORMAT, 512 << 8 | 1, "the format"),
        (FORMAT, 512 << 8 | 1 << 3, "the format"),
        (FORMAT, 15 << 8, "the format"),
        (LEVELS, 0x10, "the levels"),
    ] {
        let mut bench = Bench::new(1, 1);
        bench.write(offset, value).unwrap();
        let fault = Err(unsupported(what, value));
        assert_eq!(bench.write(CONTROL, START), fault, "{offset:#x}");
    }
    let fault = Err(unsupported("the control value", 1));
    assert_eq!(Bench::new(1, 1).write(CONTROL, 1), fault);
}
