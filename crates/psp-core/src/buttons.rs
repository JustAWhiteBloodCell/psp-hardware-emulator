//! The buttons that a person presses. See docs/hardware/syscon.md#buttons.

use crate::saved_state::{Section, StateError, Value};

/// The value is the bit in the answer of syscon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Up = 0,
    Right = 1,
    Down = 2,
    Left = 3,
    Triangle = 4,
    Circle = 5,
    Cross = 6,
    Square = 7,
    Select = 8,
    L = 9,
    R = 10,
    Start = 11,
    Home = 12,
    VolumeUp = 16,
    VolumeDown = 17,
    Display = 18,
    Sound = 19,
    /// The answer of syscon has this one in a different byte. See docs/hardware/syscon.md#answer
    Power = 31,
}

/// The buttons that are pressed at the same time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Buttons(u32);

impl Buttons {
    #[must_use]
    pub fn with(self, button: Button) -> Self {
        Self(self.0 | 1 << button as u32)
    }

    /// The buttons that are pressed in one of the two.
    #[must_use]
    pub fn with_all(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub(crate) fn has(self, button: Button) -> bool {
        self.0 & 1 << button as u32 != 0
    }

    /// One bit for each pressed button.
    pub(crate) fn bits(self) -> u32 {
        self.0
    }
}

impl FromIterator<Button> for Buttons {
    fn from_iter<T: IntoIterator<Item = Button>>(buttons: T) -> Self {
        buttons.into_iter().fold(Self::default(), Self::with)
    }
}

/// The position of the analog stick. See docs/hardware/syscon.md#buttons-and-stick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stick {
    /// 0 is left and 255 is right.
    pub x: u8,
    /// 0 is up and 255 is down.
    pub y: u8,
}

impl Default for Stick {
    fn default() -> Self {
        Self { x: 0x80, y: 0x80 }
    }
}

impl Value for Buttons {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self(bits) = self;
        section.value(bits)
    }
}

impl Value for Stick {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self { x, y } = self;
        section.value(x)?;
        section.value(y)
    }
}
