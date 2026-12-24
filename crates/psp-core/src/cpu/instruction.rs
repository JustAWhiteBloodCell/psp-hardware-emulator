use std::fmt;

/// One 32-bit instruction and its fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Instruction(pub u32);

impl Instruction {
    pub(super) fn opcode(self) -> u32 {
        self.0 >> 26
    }

    pub(super) fn rs(self) -> usize {
        self.field(21)
    }

    pub(super) fn rt(self) -> usize {
        self.field(16)
    }

    pub(super) fn rd(self) -> usize {
        self.field(11)
    }

    pub(super) fn shift(self) -> u32 {
        self.field(6) as u32
    }

    pub(super) fn function(self) -> u32 {
        self.0 & 0x3F
    }

    pub(super) fn immediate(self) -> u32 {
        self.0 & 0xFFFF
    }

    pub(super) fn signed_immediate(self) -> u32 {
        self.0 as i16 as u32
    }

    fn field(self, first_bit: u32) -> usize {
        (self.0 >> first_bit & 0x1F) as usize
    }
}

impl fmt::Display for Instruction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:#010x}", self.0)
    }
}
