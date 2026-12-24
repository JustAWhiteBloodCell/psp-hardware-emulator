use psp_core::{
    address::PhysAddr,
    device::Device,
    fault::Fault,
    memory::Memory,
    scanout::{Framebuffer, Scanout},
    screen::{HEIGHT, PixelFormat, WIDTH},
};

const DEVICE: &str = "scanout";
const ADDRESS: u32 = 0x00;
const FORMAT: u32 = 0x04;
const WIDTH_REGISTER: u32 = 0x08;
const STRIDE: u32 = 0x0C;
const CONFIG: u32 = 0x10;
const GRAPHICS_MEMORY: PhysAddr = PhysAddr(0x0400_0000);

fn memory() -> Memory {
    Memory::new([0; 0x1000])
}

fn scanout(format: u32, stride: u32) -> Scanout {
    let mut scanout = Scanout::default();
    for (offset, value) in [
        (ADDRESS, GRAPHICS_MEMORY.0),
        (FORMAT, format),
        (WIDTH_REGISTER, WIDTH as u32),
        (STRIDE, stride),
        (CONFIG, 1),
    ] {
        scanout.write(offset, value, &mut memory()).unwrap();
        assert_eq!(scanout.read(offset), Ok(value), "{offset:#x}");
    }
    scanout
}

#[test]
fn the_registers_describe_the_framebuffer() {
    use PixelFormat::*;
    for (value, format) in [Rgba8888, Rgb565, Rgba5551, Rgba4444]
        .into_iter()
        .enumerate()
    {
        let framebuffer = Framebuffer {
            address: GRAPHICS_MEMORY,
            stride: 512,
            format,
        };
        assert_eq!(scanout(value as u32, 512).framebuffer(), Some(framebuffer));
    }
}

#[test]
fn there_is_no_framebuffer_when_the_scanout_is_off() {
    let mut scanout = scanout(0, 512);
    scanout.write(CONFIG, 2, &mut memory()).unwrap();
    assert_eq!(scanout.framebuffer(), None);
}

#[test]
fn the_picture_comes_from_memory() {
    let mut memory = memory();
    let last = PhysAddr(GRAPHICS_MEMORY.0 + ((HEIGHT - 1) * 512 + WIDTH - 1) as u32 * 4);
    memory.write(GRAPHICS_MEMORY, [1, 2, 3, 0]).unwrap();
    memory.write(last, [4, 5, 6, 0]).unwrap();
    let rgb = scanout(0, 512).framebuffer().unwrap().rgb(&memory).unwrap();
    assert_eq!(rgb.len(), WIDTH * HEIGHT * 3);
    assert_eq!(rgb[..3], [1, 2, 3]);
    assert_eq!(rgb[rgb.len() - 3..], [4, 5, 6]);
}

#[test]
fn a_stride_of_zero_shows_the_first_line_everywhere() {
    let mut memory = memory();
    memory.write(GRAPHICS_MEMORY, [9, 9, 9, 0]).unwrap();
    let rgb = scanout(0, 0).framebuffer().unwrap().rgb(&memory).unwrap();
    assert_eq!(rgb[(HEIGHT - 1) * WIDTH * 3], 9);
}

#[test]
fn a_framebuffer_outside_memory_is_a_fault() {
    let mut scanout = scanout(0, 512);
    let at = PhysAddr(0x0500_0000);
    scanout.write(ADDRESS, at.0, &mut memory()).unwrap();
    let picture = scanout.framebuffer().unwrap().rgb(&memory());
    assert_eq!(picture, Err(Fault::Unmapped(at)));
}

#[test]
fn unknown_registers_and_values_are_faults() {
    let mut scanout = Scanout::default();
    let offset = 0x14;
    let unknown = Fault::Register {
        device: DEVICE,
        offset,
    };
    assert_eq!(scanout.read(offset), Err(unknown));
    for (offset, value, what) in [
        (FORMAT, 4, "the pixel format"),
        (WIDTH_REGISTER, 720, "the width"),
        (CONFIG, 4, "the configuration"),
    ] {
        let fault = Fault::Unsupported {
            device: DEVICE,
            what,
            value,
        };
        assert_eq!(scanout.write(offset, value, &mut memory()), Err(fault));
    }
}
