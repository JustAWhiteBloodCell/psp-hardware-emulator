use crate::software_gpu;
use gpu::{Error as GpuError, KeptDownload, KeptUpload};
use psp::renderer::{
    Error,
    target::{Part, Target},
};
use psp_core::{
    address::PhysAddr, fault::Fault, graphics_engine::state::ColorBuffer, memory::Memory,
    screen::PixelFormat,
};
use sdl3::{
    gpu::{ColorTargetInfo, Device, LoadOp, StoreOp},
    pixels::Color,
};

const START: PhysAddr = PhysAddr(0x0400_1000);
const STRIDE: u32 = 8;
const LINES: u32 = 4;
const FULL: Part = Part {
    lines: LINES,
    last_line: STRIDE,
};
const FORMATS: [PixelFormat; 4] = [
    PixelFormat::Rgb565,
    PixelFormat::Rgba5551,
    PixelFormat::Rgba4444,
    PixelFormat::Rgba8888,
];

fn buffer(format: PixelFormat) -> ColorBuffer {
    ColorBuffer {
        address: START,
        stride: STRIDE,
        format,
    }
}

fn size(format: PixelFormat) -> usize {
    (STRIDE * LINES) as usize * format.size()
}

/// Each byte is different from its neighbors. The bytes after the buffer have data too.
fn memory() -> Memory {
    let mut memory = Memory::new([0; 0x1000]);
    let bytes = memory.slice_mut(START, 0x1000).unwrap();
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = (index * 37 + 11) as u8;
    }
    memory
}

fn contents(memory: &Memory) -> Vec<u8> {
    memory.slice(START, 0x1000).unwrap().to_vec()
}

#[test]
fn a_target_has_the_pixels_of_the_memory() {
    software_gpu::run("target::a_target_has_the_pixels_of_the_memory", |device| {
        let memory = memory();
        for format in FORMATS {
            let target = Target::read(
                device,
                &mut KeptUpload::default(),
                buffer(format),
                FULL,
                &memory,
            )
            .unwrap();
            let pixels = memory.slice(START, size(format)).unwrap();
            let expected: Vec<u8> = pixels
                .chunks(format.size())
                .flat_map(|pixel| format.rgba(pixel))
                .collect();
            assert_eq!(target.image().download().unwrap(), expected, "{format:?}");
        }
    });
}

#[test]
fn pixels_without_a_change_keep_their_bits() {
    software_gpu::run(
        "target::pixels_without_a_change_keep_their_bits",
        |device| {
            for format in FORMATS {
                let mut memory = memory();
                let before = contents(&memory);
                let target = Target::read(
                    device,
                    &mut KeptUpload::default(),
                    buffer(format),
                    FULL,
                    &memory,
                )
                .unwrap();
                let pixels = memory.slice_mut(START, size(format)).unwrap();
                pixels.fill(0);
                target
                    .write(&mut KeptDownload::default(), &mut memory)
                    .unwrap();
                assert_eq!(contents(&memory), before, "{format:?}");
            }
        },
    );
}

#[test]
fn the_memory_gets_the_pixels_that_the_gpu_changed() {
    software_gpu::run(
        "target::the_memory_gets_the_pixels_that_the_gpu_changed",
        |device| {
            let pixels: [&[u8]; 4] = [
                &0x041F_u16.to_le_bytes(),
                &0x821F_u16.to_le_bytes(),
                &0xF08F_u16.to_le_bytes(),
                &[255, 128, 0, 255],
            ];
            for (format, pixel) in FORMATS.into_iter().zip(pixels) {
                let mut memory = memory();
                let mut expected = contents(&memory);
                let changed = pixel.repeat((STRIDE * LINES) as usize);
                expected[..changed.len()].copy_from_slice(&changed);
                let target = Target::read(
                    device,
                    &mut KeptUpload::default(),
                    buffer(format),
                    FULL,
                    &memory,
                )
                .unwrap();
                clear(device, &target);
                target
                    .write(&mut KeptDownload::default(), &mut memory)
                    .unwrap();
                assert_eq!(contents(&memory), expected, "{format:?}");
            }
        },
    );
}

fn clear(device: &Device, target: &Target) {
    let color = ColorTargetInfo::default()
        .with_texture(target.image().texture())
        .with_load_op(LoadOp::CLEAR)
        .with_store_op(StoreOp::STORE)
        .with_clear_color(Color::RGBA(255, 128, 0, 255));
    let command = device.acquire_command_buffer().unwrap();
    let pass = device.begin_render_pass(&command, &[color], None).unwrap();
    device.end_render_pass(pass);
    command.submit().unwrap();
}

#[test]
fn a_buffer_that_we_cannot_read_is_an_error() {
    software_gpu::run(
        "target::a_buffer_that_we_cannot_read_is_an_error",
        |device| {
            let memory = memory();
            let read = |buffer| {
                Target::read(device, &mut KeptUpload::default(), buffer, FULL, &memory).err()
            };
            let format = PixelFormat::Rgba8888;
            let no_stride = ColorBuffer {
                stride: 0,
                ..buffer(format)
            };
            let size = GpuError::Size {
                width: 0,
                height: LINES,
            };
            assert_eq!(read(no_stride), Some(Error::Gpu(size)));

            // The last line starts at the end of the graphics memory.
            let address = PhysAddr(0x0420_0000 - STRIDE * (LINES - 1) * 4);
            let outside = ColorBuffer {
                address,
                ..buffer(format)
            };
            let fault = Error::Memory(Fault::Unmapped(address));
            assert_eq!(read(outside), Some(fault));
        },
    );
}
