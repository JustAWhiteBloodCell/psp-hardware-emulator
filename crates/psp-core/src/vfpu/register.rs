//! The 128 registers, and their use as vectors and matrices. See docs/hardware/vfpu.md#registers.

use crate::saved_state::{Section, StateError, Value};

/// The kernel gives this value to each register of a new thread. We also use it after a reset.
const INITIAL: u32 = 0x7F80_0001;
const TRANSPOSED: u32 = 1 << 5;
const SECOND_HALF: u32 = 1 << 6;

/// The number of lanes in a vector, and of lines in a matrix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Single = 1,
    Pair,
    Triple,
    Quad,
}

impl Size {
    /// Bits 7 and 15 of most instructions give the size.
    pub fn of(instruction: u32) -> Self {
        match (instruction >> 15 & 1, instruction >> 7 & 1) {
            (0, 0) => Self::Single,
            (0, _) => Self::Pair,
            (_, 0) => Self::Triple,
            _ => Self::Quad,
        }
    }

    pub fn lanes(self) -> usize {
        self as usize
    }

    /// The first lane of a vector if bit 6 of its number is 1.
    fn second_start(self) -> usize {
        match self {
            Self::Single | Self::Triple => 1,
            Self::Pair | Self::Quad => 2,
        }
    }
}

/// A part of one column, or of one row if it is transposed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Vector {
    matrix: usize,
    line: usize,
    first: usize,
    transposed: bool,
    size: Size,
}

impl Vector {
    pub fn new(number: u32, size: Size) -> Self {
        let (first, transposed) = if size == Size::Single {
            ((number >> 5 & 3) as usize, false)
        } else {
            let is_second = number & SECOND_HALF != 0;
            let first = if is_second { size.second_start() } else { 0 };
            (first, number & TRANSPOSED != 0)
        };
        Self {
            matrix: (number >> 2 & 7) as usize,
            line: (number & 3) as usize,
            first,
            transposed,
            size,
        }
    }

    pub fn size(self) -> Size {
        self.size
    }

    /// The console uses the size of the instruction for this vector, although it has another size.
    /// See docs/hardware/vfpu.md#transforms.
    #[must_use]
    pub fn starting_as(self, size: Size) -> Self {
        let first = if self.first == 0 {
            0
        } else {
            size.second_start()
        };
        Self { first, ..self }
    }

    /// One bit for each register.
    pub fn registers(self) -> u128 {
        self.places()
            .fold(0, |registers, place| registers | 1 << place)
    }

    #[must_use]
    pub fn lane(self, lane: usize) -> Self {
        Self {
            first: self.first + lane,
            size: Size::Single,
            ..self
        }
    }

    pub fn line(self) -> usize {
        self.line
    }

    /// The positions of the lanes in the register file.
    pub fn places(self) -> impl Iterator<Item = usize> {
        (0..self.size.lanes()).map(move |lane| {
            let across = (self.first + lane) % 4;
            let (column, row) = if self.transposed {
                (across, self.line)
            } else {
                (self.line, across)
            };
            self.matrix * 16 + column * 4 + row
        })
    }
}

/// Lines with the same size as the matrix. A line after line 3 is line 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Matrix {
    first_line: Vector,
}

impl Matrix {
    pub fn new(number: u32, size: Size) -> Self {
        Self {
            first_line: Vector::new(number, size),
        }
    }

    pub fn lines(self) -> impl Iterator<Item = Vector> {
        let first = self.first_line;
        (0..first.size.lanes()).map(move |index| Vector {
            line: (first.line + index) % 4,
            ..first
        })
    }

    /// One bit for each register.
    pub fn registers(self) -> u128 {
        self.lines()
            .fold(0, |registers, line| registers | line.registers())
    }
}

/// The registers hold bits, because integers and numbers use the same registers.
#[repr(transparent)]
pub struct Registers([u32; 128]);

impl Value for Registers {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self(values) = self;
        section.value(values)
    }
}

impl Default for Registers {
    fn default() -> Self {
        Self([INITIAL; 128])
    }
}

impl Registers {
    /// The lanes that the vector does not have are 0.
    pub fn read(&self, vector: Vector) -> [u32; 4] {
        let mut values = [0; 4];
        for (value, place) in values.iter_mut().zip(vector.places()) {
            *value = self.0[place];
        }
        values
    }

    /// Changes only the lanes that have a value.
    pub fn write(&mut self, vector: Vector, values: [Option<u32>; 4]) {
        for (place, value) in vector.places().zip(values) {
            if let Some(value) = value {
                self.0[place] = value;
            }
        }
    }
}
