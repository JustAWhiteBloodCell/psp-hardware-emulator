//! The chip that changes samples to sound. See docs/hardware/i2c.md#audio-codec.

use crate::fault::Fault;

const REGISTER_COUNT: u8 = 43;

/// Examine a write. We make no sound yet, and a program cannot read the registers,
/// so the value has no effect.
pub(crate) fn write(data: &[u8]) -> Result<(), Fault> {
    let &[register_and_bit_8, _] = data else {
        let count = data.len() as u32;
        return Err(unsupported("a write with this number of bytes:", count));
    };
    let register = register_and_bit_8 >> 1;
    if register < REGISTER_COUNT {
        Ok(())
    } else {
        Err(unsupported("the register", register.into()))
    }
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: "audio codec",
        what,
        value,
    }
}
