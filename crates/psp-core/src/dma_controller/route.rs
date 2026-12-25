//! The device of a channel, and the direction. See docs/hardware/dma-controller.md#registers.

/// The driver always sets bit 24, but we do not know its function.
const TO_DEVICE: u32 = 1 << 24 | 1 << 11;
const TO_MEMORY: u32 = 1 << 24 | 2 << 11;
const AUDIO_OUTPUT: u32 = 5;
const CONVERTED_AUDIO_OUTPUT: u32 = 6;
const MEMORY_STICK: u32 = 1;

/// Words, and only the address of the source increases.
const CONTROL_TO_DEVICE: u32 = 1 << 26 | 2 << 21 | 2 << 18;
/// Words, and only the address of the destination increases.
const CONTROL_TO_MEMORY: u32 = 1 << 27 | 2 << 21 | 2 << 18;

#[derive(Clone, Copy)]
pub(super) enum Route {
    ToAudioOutput,
    ToConvertedAudioOutput,
    ToMemoryStick,
    FromMemoryStick,
}

impl Route {
    /// The value has only the bits for the device and the direction.
    pub(super) fn parse(value: u32) -> Option<Self> {
        const TO_AUDIO_OUTPUT: u32 = TO_DEVICE | AUDIO_OUTPUT << 6;
        const TO_CONVERTED_AUDIO_OUTPUT: u32 = TO_DEVICE | CONVERTED_AUDIO_OUTPUT << 6;
        const TO_MEMORY_STICK: u32 = TO_DEVICE | MEMORY_STICK << 6;
        const FROM_MEMORY_STICK: u32 = TO_MEMORY | MEMORY_STICK << 1;
        match value {
            TO_AUDIO_OUTPUT => Some(Self::ToAudioOutput),
            TO_CONVERTED_AUDIO_OUTPUT => Some(Self::ToConvertedAudioOutput),
            TO_MEMORY_STICK => Some(Self::ToMemoryStick),
            FROM_MEMORY_STICK => Some(Self::FromMemoryStick),
            _ => None,
        }
    }

    /// The bit of the device in the requests.
    pub(super) fn request(self) -> u32 {
        match self {
            Self::ToAudioOutput => 1 << AUDIO_OUTPUT,
            Self::ToConvertedAudioOutput => 1 << CONVERTED_AUDIO_OUTPUT,
            Self::ToMemoryStick | Self::FromMemoryStick => 1 << MEMORY_STICK,
        }
    }

    /// The control value, without the interrupt, the burst size and the number of words.
    pub(super) fn control(self) -> u32 {
        match self {
            Self::ToAudioOutput | Self::ToConvertedAudioOutput | Self::ToMemoryStick => {
                CONTROL_TO_DEVICE
            }
            Self::FromMemoryStick => CONTROL_TO_MEMORY,
        }
    }
}
