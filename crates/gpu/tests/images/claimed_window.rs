//! The offscreen driver of SDL gives a window with no display.

use crate::{clear, software_gpu};
use gpu::{ClaimedWindow, Error, Image, Kind};
use sdl3::{gpu::BlitInfo, video::Window};

fn window() -> Window {
    let video = sdl3::init().unwrap().video().unwrap();
    video.window("test", 64, 48).build().unwrap()
}

#[test]
fn a_window_is_free_again_after_its_release() {
    let name = "claimed_window::a_window_is_free_again_after_its_release";
    software_gpu::run(name, |device| {
        let window = window();
        for _ in 0..3 {
            let claimed = ClaimedWindow::new(device, window.clone()).unwrap();
            let second = ClaimedWindow::new(device, window.clone()).err().unwrap();
            assert!(matches!(second, Error::Sdl(_)), "{second}");
            assert!(claimed.show(|_, _| Ok(())).unwrap());
        }
    });
}

/// The other owners of the device and of the window go away first.
#[test]
fn the_release_comes_before_the_end_of_the_device_and_the_window() {
    let name = "claimed_window::the_release_comes_before_the_end_of_the_device_and_the_window";
    software_gpu::run(name, |_| {
        let video = sdl3::init().unwrap().video().unwrap();
        let format = sdl3::gpu::ShaderFormat::SPIRV;
        let device = sdl3::gpu::Device::new(&video, format, false).unwrap();
        let claimed = ClaimedWindow::new(&device, window()).unwrap();
        drop(device);
        assert!(claimed.show(|_, _| Ok(())).unwrap());
        drop(claimed);
        assert!(window().id() > 0);
    });
}

#[test]
fn a_window_shows_an_image_of_the_gpu() {
    software_gpu::run(
        "claimed_window::a_window_shows_an_image_of_the_gpu",
        |device| {
            let claimed = ClaimedWindow::new(device, window()).unwrap();
            let image = Image::new(device, Kind::Color, 4, 4).unwrap();
            for _ in 0..5 {
                let is_shown = claimed.show(|command, texture| {
                    assert_eq!((texture.width(), texture.height()), (64, 48));
                    let pass = device.begin_render_pass(command, &[clear(&image)], None)?;
                    device.end_render_pass(pass);
                    command.blit_texture(
                        BlitInfo::default()
                            .with_source_texture(image.texture())
                            .with_source_region(0, 0, 0, 4, 4)
                            .with_destination_texture(texture)
                            .with_destination_region(0, 0, 0, 64, 48),
                    );
                    Ok(())
                });
                is_shown.unwrap();
            }
        },
    );
}

/// The window must not wait for the end of a command that failed.
#[test]
fn an_error_of_the_drawing_does_not_stop_the_window() {
    let name = "claimed_window::an_error_of_the_drawing_does_not_stop_the_window";
    software_gpu::run(name, |device| {
        let claimed = ClaimedWindow::new(device, window()).unwrap();
        for _ in 0..5 {
            let error = claimed.show(|_, _| Err(Error::Length(1)));
            assert!(matches!(error, Err(Error::Length(1)) | Ok(false)));
        }
    });
}
