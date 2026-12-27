mod claimed_window;
mod kept;
mod software_gpu;

use gpu::{Error, Image, KeptDownload, Kind, LARGEST_SIDE, new_buffer, read_buffer};
use sdl3::{
    gpu::{BufferUsageFlags, ColorTargetInfo, DepthStencilTargetInfo, LoadOp, StoreOp},
    pixels::Color,
};

const COLOR: Color = Color::RGBA(255, 128, 0, 64);
const COLOR_BYTES: [u8; 4] = [255, 128, 0, 64];

fn clear(image: &Image) -> ColorTargetInfo<'_> {
    ColorTargetInfo::default()
        .with_texture(image.texture())
        .with_load_op(LoadOp::CLEAR)
        .with_store_op(StoreOp::STORE)
        .with_clear_color(COLOR)
}

#[test]
fn a_download_gives_the_color_of_a_clear() {
    software_gpu::run("a_download_gives_the_color_of_a_clear", |device| {
        for (width, height) in [(1, 1), (3, 5), (480, 272), (LARGEST_SIDE, 1)] {
            let image = Image::new(device, Kind::Color, width, height).unwrap();
            let command = device.acquire_command_buffer().unwrap();
            let pass = device.begin_render_pass(&command, &[clear(&image)], None);
            device.end_render_pass(pass.unwrap());
            command.submit().unwrap();
            let expected = COLOR_BYTES.repeat((width * height) as usize);
            assert!(
                image.download().unwrap() == expected,
                "{width} x {height} pixels"
            );
        }
    });
}

/// Each byte is different, so an incorrect line length or sequence is visible.
#[test]
fn a_download_keeps_the_sequence_of_the_pixels() {
    software_gpu::run("a_download_keeps_the_sequence_of_the_pixels", |device| {
        let bytes: Vec<u8> = (0..3 * 5 * 4).collect();
        let image = Image::new(device, Kind::Color, 3, 5).unwrap();
        image.upload(&bytes).unwrap();
        assert_eq!(image.download().unwrap(), bytes);
        assert_eq!(image.download().unwrap(), bytes, "the second download");
    });
}

#[test]
fn an_upload_needs_the_size_of_the_image() {
    software_gpu::run("an_upload_needs_the_size_of_the_image", |device| {
        let image = Image::new(device, Kind::Color, 2, 2).unwrap();
        for length in [0, 15, 17] {
            let result = image.upload(&vec![0; length]);
            assert_eq!(result, Err(Error::Length(length)));
        }
    });
}

#[test]
fn an_incorrect_size_is_an_error() {
    software_gpu::run("an_incorrect_size_is_an_error", |device| {
        for (width, height) in [
            (0, 1),
            (1, 0),
            (LARGEST_SIDE + 1, 1),
            (1, LARGEST_SIDE + 1),
            (u32::MAX, u32::MAX),
        ] {
            let error = Image::new(device, Kind::Color, width, height).err();
            assert_eq!(error, Some(Error::Size { width, height }));
        }
    });
}

/// The tests of the renderer examine the contents, because only a shader can read them.
#[test]
fn a_buffer_can_be_larger_than_its_data() {
    software_gpu::run("a_buffer_can_be_larger_than_its_data", |device| {
        let buffer = |bytes, size| new_buffer(device, BufferUsageFlags::VERTEX, bytes, size);
        assert_eq!(buffer(&[1; 12], 12).unwrap().len(), 12);
        assert_eq!(buffer(&[1; 12], 16).unwrap().len(), 16);
        assert_eq!(buffer(&[], 16).unwrap().len(), 16);
        assert_eq!(buffer(&[], 0).err(), Some(Error::Length(0)));
        assert_eq!(buffer(&[1; 12], 11).err(), Some(Error::Length(12)));
    });
}

/// Each of the 65536 values keeps its bits.
#[test]
fn a_depth_image_keeps_all_values() {
    software_gpu::run("a_depth_image_keeps_all_values", |device| {
        let bytes: Vec<u8> = (0..=u16::MAX).flat_map(u16::to_ne_bytes).collect();
        let image = Image::new(device, Kind::Depth, 256, 256).unwrap();
        image.upload(&bytes).unwrap();
        assert!(image.download().unwrap() == bytes);
    });
}

#[test]
fn a_clear_changes_a_depth_image() {
    software_gpu::run("a_clear_changes_a_depth_image", |device| {
        let image = Image::new(device, Kind::Depth, 3, 5).unwrap();
        let target = DepthStencilTargetInfo::new()
            .with_texture(image.texture())
            .with_clear_depth(1.0)
            .with_load_op(LoadOp::CLEAR)
            .with_store_op(StoreOp::STORE);
        let command = device.acquire_command_buffer().unwrap();
        let pass = device
            .begin_render_pass(&command, &[], Some(&target))
            .unwrap();
        device.end_render_pass(pass);
        command.submit().unwrap();
        assert_eq!(image.download().unwrap(), [0xFF; 3 * 5 * 2]);
    });
}

#[test]
fn a_buffer_gives_the_bytes_of_each_range() {
    software_gpu::run("a_buffer_gives_the_bytes_of_each_range", |device| {
        let bytes: Vec<u8> = (0..64).collect();
        let usage = BufferUsageFlags::COMPUTE_STORAGE_READ;
        let buffer = new_buffer(device, usage, &bytes, 64).unwrap();
        let read =
            |ranges: &[_]| read_buffer(device, &mut KeptDownload::default(), &buffer, ranges);
        assert_eq!(read(&[(0, 64)]).unwrap(), bytes);
        let parts = [&bytes[40..64], &bytes[4..12]].concat();
        assert_eq!(read(&[(40, 24), (4, 8)]).unwrap(), parts);
    });
}

#[test]
fn a_range_must_be_in_the_buffer() {
    software_gpu::run("a_range_must_be_in_the_buffer", |device| {
        let usage = BufferUsageFlags::COMPUTE_STORAGE_READ;
        let buffer = new_buffer(device, usage, &[], 64).unwrap();
        for ranges in [
            &[][..],
            &[(0, 0)],
            &[(0, 65)],
            &[(64, 1)],
            &[(0, 8), (60, 8)],
            &[(u32::MAX, 8)],
        ] {
            let result = read_buffer(device, &mut KeptDownload::default(), &buffer, ranges);
            assert!(matches!(result, Err(Error::Length(_))), "{ranges:?}");
        }
    });
}
