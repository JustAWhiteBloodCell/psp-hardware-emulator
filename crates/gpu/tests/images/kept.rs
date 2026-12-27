//! See docs/design.md#kept-buffers

use crate::software_gpu;
use gpu::{Error, Image, KeptBuffer, KeptDownload, KeptUpload, Kind, MOST_KEPT, read_buffer};
use sdl3::{
    gpu::{
        Buffer, BufferUsageFlags, CommandBuffer, Device, TextureRegion, TextureTransferInfo,
        TransferBuffer,
    },
    sys::gpu::{SDL_CopyGPUBufferToBuffer, SDL_GPUBufferLocation},
};

const USAGE: BufferUsageFlags = BufferUsageFlags::COMPUTE_STORAGE_READ;
const SIDE: u32 = 8;
const SIZE: u32 = SIDE * SIDE * 4;

fn copy_to_image(device: &Device, source: &TransferBuffer, image: &Image) -> CommandBuffer {
    let command = device.acquire_command_buffer().unwrap();
    let pass = device.begin_copy_pass(&command).unwrap();
    let source = TextureTransferInfo::new()
        .with_transfer_buffer(source)
        .with_pixels_per_row(SIDE)
        .with_rows_per_layer(SIDE);
    let destination = TextureRegion::new()
        .with_texture(image.texture())
        .with_width(SIDE)
        .with_height(SIDE)
        .with_depth(1);
    pass.upload_to_gpu_texture(source, destination, false);
    device.end_copy_pass(pass);
    command
}

fn copy_to_buffer(device: &Device, source: &Buffer, destination: &Buffer) -> CommandBuffer {
    let command = device.acquire_command_buffer().unwrap();
    let pass = device.begin_copy_pass(&command).unwrap();
    let [source, destination] = [source, destination].map(|buffer| SDL_GPUBufferLocation {
        buffer: buffer.raw(),
        offset: 0,
    });
    // SAFETY: The pass is active, and the two buffers of the same device have `SIZE` bytes or more.
    // SDL reads the two structures only during the call.
    unsafe {
        SDL_CopyGPUBufferToBuffer(
            pass.raw(),
            &raw const source,
            &raw const destination,
            SIZE,
            false,
        );
    };
    device.end_copy_pass(pass);
    command
}

/// The GPU gets the commands only after the second upload, so the result does not depend on its speed.
#[test]
fn a_new_upload_keeps_the_data_of_a_command_before() {
    software_gpu::run(
        "kept::a_new_upload_keeps_the_data_of_a_command_before",
        |device| {
            let mut kept = KeptUpload::default();
            let images = [(); 3].map(|()| Image::new(device, Kind::Color, SIDE, SIDE).unwrap());
            let commands = [1, 2, 3].map(|value: u8| {
                let source = kept.fill(device, &[value; SIZE as usize]).unwrap();
                copy_to_image(device, source, &images[usize::from(value) - 1])
            });
            for command in commands {
                command.submit().unwrap();
            }
            for (value, image) in (1..).zip(&images) {
                assert_eq!(image.download().unwrap(), [value; SIZE as usize]);
            }
            assert_eq!(kept.made(), 1);
        },
    );
}

#[test]
fn a_command_before_keeps_the_data_of_its_buffer() {
    software_gpu::run(
        "kept::a_command_before_keeps_the_data_of_its_buffer",
        |device| {
            let mut kept = KeptBuffer::new(USAGE);
            let mut results = [(); 3].map(|()| KeptBuffer::new(USAGE));
            let results = results
                .each_mut()
                .map(|result| result.fill(device, &[], SIZE).unwrap());
            let commands = [1, 2, 3].map(|value: u8| {
                let source = kept.fill(device, &[value; SIZE as usize], SIZE).unwrap();
                copy_to_buffer(device, &source, &results[usize::from(value) - 1])
            });
            for command in commands {
                command.submit().unwrap();
            }
            for (value, result) in (1..).zip(&results) {
                let mut download = KeptDownload::default();
                let bytes = read_buffer(device, &mut download, result, &[(0, SIZE)]).unwrap();
                assert_eq!(bytes, [value; SIZE as usize]);
            }
            assert_eq!(
                kept.made(),
                2,
                "one for the shaders and one for the uploads"
            );
        },
    );
}

#[test]
fn only_a_larger_size_needs_a_new_buffer() {
    software_gpu::run("kept::only_a_larger_size_needs_a_new_buffer", |device| {
        let (mut buffer, mut download) = (KeptBuffer::new(USAGE), KeptDownload::default());
        for (size, made) in [(16, 1), (4096, 1), (8, 1), (4097, 2), (8192, 2), (16, 2)] {
            let bytes: Vec<u8> = (0..size).map(|at| (at % 251) as u8).collect();
            let result = buffer.fill(device, &bytes, size).unwrap();
            assert_eq!(buffer.made(), 2 * made, "{size} bytes");
            let read = read_buffer(device, &mut download, &result, &[(0, size)]).unwrap();
            assert!(read == bytes, "{size} bytes");
            assert_eq!(download.made(), made, "{size} bytes");
        }
    });
}

#[test]
fn a_very_large_buffer_does_not_stay() {
    software_gpu::run("kept::a_very_large_buffer_does_not_stay", |device| {
        let mut buffer = KeptBuffer::new(USAGE);
        let mut length = |size| buffer.fill(device, &[], size).unwrap().len();
        assert_eq!(length(MOST_KEPT), MOST_KEPT);
        assert_eq!(length(MOST_KEPT + 4), MOST_KEPT + 4);
        assert_eq!(length(16), 4096);
        assert_eq!(buffer.made(), 3);
    });
}

#[test]
fn a_kept_buffer_needs_a_correct_size() {
    software_gpu::run("kept::a_kept_buffer_needs_a_correct_size", |device| {
        let mut buffer = KeptBuffer::new(USAGE);
        assert_eq!(buffer.fill(device, &[], 0).err(), Some(Error::Length(0)));
        assert_eq!(
            buffer.fill(device, &[1; 12], 11).err(),
            Some(Error::Length(12))
        );
        let error = KeptUpload::default().fill(device, &[]).err();
        assert_eq!(error, Some(Error::Length(0)));
    });
}
