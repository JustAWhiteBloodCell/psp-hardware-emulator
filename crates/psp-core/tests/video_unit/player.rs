//! Drives the unit through a complete picture, as the program of the Media Engine does.

use crate::{
    decoder::Invented,
    slice::{KEY_SLICE, SLICE},
    stream::{Unit, part},
};
use psp_core::{
    bus::Bus,
    fault::Fault,
    memory::Memory,
    video_decoder::{DecodeError, Picture},
};
use std::{cell::RefCell, rc::Rc};

pub const WIDTH: usize = 3;
pub const HEIGHT: usize = 2;
const STREAM: u32 = 0x10_0000;
/// The addresses of the first picture of a game on 2.50, in the form of the unit.
pub const OUTPUT: [u32; 4] = [0x400, 0x1400, 0x6400, 0x6C00];

pub struct Player {
    pub unit: Unit,
    pub decoder: Invented,
}

impl Player {
    pub fn new() -> Self {
        let mut unit = Unit::new();
        unit.bus = Bus::new(Memory::local_ram());
        let decoder = Invented::default();
        *decoder.picture.borrow_mut() = picture(WIDTH, HEIGHT);
        unit.unit.connect(Rc::new(RefCell::new(decoder.clone())));
        Self { unit, decoder }
    }

    pub fn fails_with(error: DecodeError) -> Self {
        let player = Self::new();
        *player.decoder.error.borrow_mut() = Some(error);
        player
    }

    /// Does all steps before the first macroblock.
    pub fn start(&mut self, stream: &[u8]) {
        // The zeros remove the data of the last picture from the memory.
        self.unit.start(STREAM, &[stream, &[0; 64]].concat());
        while !matches!(self.unit.next_part().unwrap() & 0x1F, 1 | 5) {
            self.unit.start_header();
        }
        self.unit.start_header();
        self.unit.bits(3);
        self.unit.write(0x400, (HEIGHT << 8 | WIDTH) as u32);
        self.unit.write(0x401, 0);
        for (number, address) in (0x417..).zip(OUTPUT) {
            self.unit.write(number, address);
        }
        self.unit.write(0x350, 2);
    }

    pub fn next_macroblock(&mut self) -> Result<(), Fault> {
        assert_eq!(self.unit.read(0x331) & 1, 1);
        self.unit.try_write(0x33F, 0)
    }

    pub fn play(&mut self, stream: &[u8]) -> Result<(), Fault> {
        self.start(stream);
        (0..WIDTH * HEIGHT).try_for_each(|_| self.next_macroblock())
    }
}

pub fn key_picture() -> Vec<u8> {
    [part(0x67, &[1]), part(KEY_SLICE, &[0x80, 0x55])].concat()
}

pub fn usual_picture() -> Vec<u8> {
    part(SLICE, &[0x80, 0x33])
}

/// Adjacent pixels are different, and so are the three areas.
pub fn picture(width: usize, height: usize) -> Picture {
    let (width, height) = (width * 16, height * 16);
    let area =
        |size: usize, factor: usize| (0..size).map(|at| ((at * factor) >> 3) as u8).collect();
    Picture {
        width,
        height,
        brightness: area(width * height, 13),
        blue: area(width * height / 4, 29),
        red: area(width * height / 4, 53),
    }
}
