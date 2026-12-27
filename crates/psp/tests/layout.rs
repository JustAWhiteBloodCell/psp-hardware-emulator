use psp::{
    controls::Controls,
    layout::{HEIGHT, Layout, Place},
    menu::Item,
};
use psp_core::screen::WIDTH;
use sdl3::{
    event::Event, mouse::MouseButton, pixels::PixelFormat, surface::Surface,
    sys::render::SDL_LOGICAL_PRESENTATION_LETTERBOX,
};
use std::error::Error;

fn click(x: f32, y: f32) -> Event {
    Event::MouseButtonDown {
        timestamp: 0,
        window_id: 0,
        which: 0,
        mouse_btn: MouseButton::Left,
        clicks: 1,
        x,
        y,
    }
}

/// "End" has the columns 376 to 399 and the lines 0 to 11 of the contents.
fn starts_end(size: (u32, u32), x: f32, y: f32) -> bool {
    let (x, y) = Layout::new(size).find(x, y);
    Controls::default().handle(&click(x, y)) == Some(Item::End)
}

#[test]
fn a_window_with_the_shape_of_the_contents_has_no_black_areas() {
    let layout = Layout::new((960, 568));
    assert_eq!(layout.find(0.0, 0.0), (0.0, 0.0));
    assert_eq!(layout.find(960.0, 568.0), (480.0, 284.0));
}

#[test]
fn a_wide_window_has_black_areas_at_the_sides() {
    let layout = Layout::new((1200, 568));
    assert_eq!(layout.find(120.0, 0.0), (0.0, 0.0));
    assert_eq!(layout.find(119.0, 0.0), (-0.5, 0.0));
    assert_eq!(layout.find(1080.0, 568.0), (480.0, 284.0));
}

#[test]
fn a_high_window_has_black_areas_at_the_top_and_at_the_bottom() {
    let layout = Layout::new((960, 668));
    assert_eq!(layout.find(0.0, 50.0), (0.0, 0.0));
    assert_eq!(layout.find(0.0, 49.0), (0.0, -0.5));
    assert_eq!(layout.find(960.0, 618.0), (480.0, 284.0));
}

#[test]
fn a_click_starts_an_item_only_between_the_edges_of_the_bar() {
    for (size, left, top) in [
        ((960, 568), 0.0, 0.0),
        ((1200, 568), 120.0, 0.0),
        ((960, 668), 0.0, 50.0),
    ] {
        for (x, y) in [(752.0, 0.0), (799.5, 0.0), (752.0, 23.5), (799.5, 23.5)] {
            assert!(starts_end(size, left + x, top + y), "{size:?} {x} {y}");
        }
        for (x, y) in [(751.5, 5.0), (800.0, 5.0), (760.0, 24.0), (760.0, -0.5)] {
            assert!(!starts_end(size, left + x, top + y), "{size:?} {x} {y}");
        }
    }
}

fn place(x: u32, y: u32, width: u32, height: u32) -> Place {
    Place {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn the_picture_is_directly_below_the_bar() {
    for (size, bar, picture) in [
        ((480, 284), place(0, 0, 480, 12), place(0, 12, 480, 272)),
        ((960, 568), place(0, 0, 960, 24), place(0, 24, 960, 544)),
        (
            (1200, 568),
            place(120, 0, 960, 24),
            place(120, 24, 960, 544),
        ),
        ((960, 668), place(0, 50, 960, 24), place(0, 74, 960, 544)),
    ] {
        assert_eq!(Layout::new(size).places(), (bar, picture), "{size:?}");
    }
}

/// The GPU refuses a rectangle that is not in the window.
#[test]
fn each_window_contains_the_bar_and_the_picture() {
    for (width, height) in (1..700)
        .step_by(23)
        .flat_map(|x| [(x, 5), (x, 401), (3, x)])
    {
        let (bar, picture) = Layout::new((width, height)).places();
        assert_eq!(bar.y + bar.height, picture.y);
        assert!(picture.x + picture.width <= width, "{width} x {height}");
        assert!(picture.y + picture.height <= height, "{width} x {height}");
    }
}

/// The SDL renderer draws the contents, so the mouse must agree with it.
#[test]
fn the_places_are_the_same_as_in_the_sdl_renderer() -> Result<(), Box<dyn Error>> {
    for (width, height) in [
        (960, 568),
        (1200, 568),
        (960, 668),
        (333, 777),
        (1921, 1003),
        (101, 97),
    ] {
        let surface = Surface::new(width, height, PixelFormat::RGB24)?;
        let mut canvas = surface.into_canvas()?;
        let mode = SDL_LOGICAL_PRESENTATION_LETTERBOX;
        canvas.set_logical_size(WIDTH as u32, HEIGHT as u32, mode)?;
        for (x, y) in [(0.0, 0.0), (50.0, 7.0), (100.0, 90.0)] {
            let mut event = click(x, y);
            assert!(event.convert_coords(&canvas));
            let ours = Layout::new((width, height)).find(x, y);
            let Event::MouseButtonDown { x, y, .. } = event else {
                return Err("SDL changed the type of the event".into());
            };
            assert_eq!(ours, (x, y), "{width} x {height}");
        }
    }
    Ok(())
}
