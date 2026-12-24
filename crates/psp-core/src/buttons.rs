//! The buttons that a person presses. See docs/hardware/syscon.md#buttons.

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
}

/// The buttons that are pressed at the same time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Buttons(u32);

impl Buttons {
    #[must_use]
    pub fn with(self, button: Button) -> Self {
        Self(self.0 | 1 << button as u32)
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
