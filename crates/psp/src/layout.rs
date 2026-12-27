//! The place of the menu bar and the picture in the window. See docs/menu-bar.md#code

use crate::menu_bar;
use psp_core::screen::{self, WIDTH};
use sdl3::{rect::Rect, render::FRect};

/// The lines of the bar and of the picture.
pub const HEIGHT: usize = menu_bar::HEIGHT + screen::HEIGHT;

/// A rectangle in the pixels of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// The largest rectangle with the shape of the contents, in the middle of the window.
pub struct Layout(FRect);

impl Layout {
    /// The window and the mouse use the same unit.
    pub fn new((width, height): (u32, u32)) -> Self {
        let window = rectangle(width, height);
        let contents = contents();
        let shape = contents.w / contents.h;
        let (width, height) = if window.w / window.h > shape {
            ((window.h * shape).floor(), window.h)
        } else {
            (window.w, (window.w / shape).floor())
        };
        Self(FRect {
            x: (window.w - width) / 2.0,
            y: (window.h - height) / 2.0,
            w: width,
            h: height,
        })
    }

    /// Gives the column and the line in the contents for a place in the window. The black areas
    /// around the contents have numbers outside of it.
    pub fn find(&self, x: f32, y: f32) -> (f32, f32) {
        let contents = contents();
        let Self(place) = self;
        (
            (x - place.x) * contents.w / place.w,
            (y - place.y) * contents.h / place.h,
        )
    }

    /// The bar, and the picture directly below it.
    pub fn places(&self) -> (Place, Place) {
        let Self(place) = self;
        let bar = Rect::new(0, 0, 1, menu_bar::HEIGHT as u32);
        let bar = FRect::from(bar).h * place.h / contents().h;
        let [left, right] = [place.x, place.x + place.w].map(|x| x as u32);
        let [top, middle, bottom] = [0.0, bar, place.h].map(|line| (place.y + line) as u32);
        let between = |top, bottom| Place {
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
        };
        (between(top, middle), between(middle, bottom))
    }
}

fn contents() -> FRect {
    rectangle(WIDTH as u32, HEIGHT as u32)
}

fn rectangle(width: u32, height: u32) -> FRect {
    Rect::new(0, 0, width, height).into()
}
