//! Draws the menu bar above the picture. See docs/menu-bar.md

use crate::menu::{Look, Menu, Text};
use psp_core::screen::{self, WIDTH};
use sdl3::{
    Error,
    pixels::Color,
    rect::Rect,
    render::{Canvas, FRect, RenderTarget},
};

/// The height in lines of the picture.
pub const HEIGHT: usize = 12;
/// The debug font of SDL has 8 x 8 pixels for each character.
const CHARACTER: usize = 8;
const TOP: i32 = 2;

const BACKGROUND: Color = Color::RGB(40, 40, 40);
const GRAY: Color = Color::RGB(140, 140, 140);
const LIGHT: Color = Color::RGB(235, 235, 235);

/// The canvas has the coordinates of the contents, so the bar is at its top.
pub fn draw<T: RenderTarget>(canvas: &mut Canvas<T>, menu: &Menu) -> Result<(), Error> {
    canvas.set_draw_color(BACKGROUND);
    canvas.fill_rect(rectangle(0, 0, WIDTH, HEIGHT))?;
    if let Some(message) = menu.message() {
        canvas.set_draw_color(LIGHT);
        canvas.draw_debug_text(message, (CHARACTER as i32, TOP))?;
        return Ok(());
    }
    draw_items(canvas, &menu.texts())?;
    draw_items(canvas, menu.note().as_slice())
}

fn draw_items<T: RenderTarget>(canvas: &mut Canvas<T>, texts: &[Text]) -> Result<(), Error> {
    for text in texts {
        let left = text.column * CHARACTER;
        let color = match text.look {
            Look::Usual => LIGHT,
            Look::Unavailable => GRAY,
            Look::Selected => {
                let width = text.label.len() * CHARACTER;
                canvas.set_draw_color(LIGHT);
                canvas.fill_rect(rectangle(left, 0, width, HEIGHT))?;
                BACKGROUND
            }
        };
        canvas.set_draw_color(color);
        canvas.draw_debug_text(text.label, (left as i32, TOP))?;
    }
    Ok(())
}

/// The column of a position on the bar.
pub fn column(x: f32, y: f32) -> Option<usize> {
    // A cast of a negative number gives 0, so examine the sign first.
    let is_on_bar = x >= 0.0 && y >= 0.0 && (y as usize) < HEIGHT;
    is_on_bar.then_some(x as usize / CHARACTER)
}

/// The place of the picture, below the bar.
pub fn picture_place() -> FRect {
    rectangle(0, HEIGHT, WIDTH, screen::HEIGHT)
}

fn rectangle(x: usize, y: usize, width: usize, height: usize) -> FRect {
    Rect::new(x as i32, y as i32, width as u32, height as u32).into()
}
