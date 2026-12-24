mod copy;
mod geometry;
mod light;
mod pixel;
mod texture;

use super::*;
use psp_core::{graphics_engine::state::*, screen::PixelFormat};

/// The highest 24 bits of an `f32`.
const ONE: u32 = 0x3F_8000;
const TWO: u32 = 0x40_0000;
const HALF: u32 = 0x3F_0000;

/// Y is in bits 10 to 19.
fn pair(x: u32, y: u32) -> u32 {
    y << 10 | x
}

/// The state after commands with these numbers and arguments.
fn state(commands: &[(u32, u32)]) -> GraphicsEngine {
    let mut list: Vec<u32> = commands
        .iter()
        .map(|&(number, argument)| number << 24 | argument)
        .collect();
    list.push(END);
    let mut bench = Bench::new();
    bench.run(&list).unwrap();
    bench.engine
}
