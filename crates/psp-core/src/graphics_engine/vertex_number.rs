//! The number formats in a vertex. See docs/hardware/graphics-engine.md#vertex-type.

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Number {
    Bits8,
    Bits16,
    Float,
}

impl Number {
    /// The numbers of the vertex type. 0 is no number.
    pub fn new(number: u32) -> Option<Self> {
        match number {
            1 => Some(Self::Bits8),
            2 => Some(Self::Bits16),
            3 => Some(Self::Float),
            _ => None,
        }
    }

    pub fn size(self) -> u32 {
        match self {
            Self::Bits8 => 1,
            Self::Bits16 => 2,
            Self::Float => 4,
        }
    }

    /// Without through mode, the largest bit of an integer without a sign is 1.
    pub fn scale(self) -> f32 {
        match self {
            Self::Bits8 => 1.0 / 128.0,
            Self::Bits16 => 1.0 / 32768.0,
            Self::Float => 1.0,
        }
    }

    pub fn signed(self, bytes: &[u8], index: usize) -> f32 {
        match self {
            Self::Bits8 => i8::from_le_bytes(element(bytes, index)).into(),
            Self::Bits16 => i16::from_le_bytes(element(bytes, index)).into(),
            Self::Float => f32::from_le_bytes(element(bytes, index)),
        }
    }

    /// A floating-point number keeps its sign.
    pub fn unsigned(self, bytes: &[u8], index: usize) -> f32 {
        match self {
            Self::Bits8 => bytes[index].into(),
            Self::Bits16 => u16::from_le_bytes(element(bytes, index)).into(),
            Self::Float => f32::from_le_bytes(element(bytes, index)),
        }
    }
}

fn element<const N: usize>(bytes: &[u8], index: usize) -> [u8; N] {
    std::array::from_fn(|byte| bytes[index * N + byte])
}
