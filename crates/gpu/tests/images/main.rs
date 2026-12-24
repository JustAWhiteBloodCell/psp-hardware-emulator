mod software_gpu;

use gpu::{Error, Image, Kind, LARGEST_SIDE, render_pass, vertex_buffer};
use sdl3::{
    gpu::{
        ColorTargetInfo, DepthStencilTargetInfo, Device, LoadOp, SampleCount, StoreOp, Texture,
        TextureCreateInfo, TextureFormat, TextureType, TextureUsage,
    },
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

/// There are no shaders yet, so this test cannot examine the effect on a pixel.
#[test]
fn a_render_pass_accepts_a_stencil_reference() {
    software_gpu::run("a_render_pass_accepts_a_stencil_reference", |device| {
        let image = Image::new(device, Kind::Color, 4, 4).unwrap();
        let stencil = stencil_buffer(device, 4, 4);
        let depth_stencil = DepthStencilTargetInfo::new()
            .with_texture(&stencil)
            .with_stencil_load_op(LoadOp::CLEAR);
        let command = device.acquire_command_buffer().unwrap();
        let draw = |pass: &gpu::Pass<'_>| {
            pass.set_stencil_reference(0);
            pass.set_stencil_reference(255);
            7
        };
        let result = render_pass(device, &command, &[clear(&image)], &depth_stencil, draw);
        assert_eq!(result, Ok(7));
        command.submit().unwrap();
        assert_eq!(image.download().unwrap(), COLOR_BYTES.repeat(16));
    });
}

fn stencil_buffer(device: &Device, width: u32, height: u32) -> Texture<'static> {
    let info = TextureCreateInfo::new()
        .with_type(TextureType::_2D)
        .with_format(TextureFormat::D32FloatS8Uint)
        .with_usage(TextureUsage::DEPTH_STENCIL_TARGET)
        .with_width(width)
        .with_height(height)
        .with_layer_count_or_depth(1)
        .with_num_levels(1)
        .with_sample_count(SampleCount::NoMultiSampling);
    device.create_texture(info).unwrap()
}

/// The tests of the renderer examine the contents, because only a shader can read them.
#[test]
fn a_vertex_buffer_has_the_size_of_its_data() {
    software_gpu::run("a_vertex_buffer_has_the_size_of_its_data", |device| {
        assert_eq!(vertex_buffer(device, &[1; 12]).unwrap().len(), 12);
        let empty = vertex_buffer(device, &[]).err();
        assert_eq!(empty, Some(Error::Length(0)));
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
