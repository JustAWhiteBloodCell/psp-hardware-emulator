//! Examines the slice of a picture before the decoder gets it.
//! See docs/hardware/video-decoder.md#emulation-with-a-decoder

use super::{bit_reader::BitReader, input::Input, unsupported};
use crate::{access::Access, fault::Fault};

const TYPE_BITS: u8 = 0x1F;
/// The types of a slice of a usual picture and of a key picture.
const SLICE_TYPES: [u8; 2] = [1, 5];
/// The slice starts with the number of its first macroblock. This bit is 1 only for the number 0.
const STARTS_AT_ZERO: u8 = 0x80;

/// Uses the complete slice. The program permits only one for each picture.
pub fn finish(
    reader: &mut BitReader,
    input: &mut Input,
    bus: &mut impl Access,
) -> Result<(), Fault> {
    reader.finish_part(input, bus)?;
    let (first, second) = match input.last_part() {
        [first, second, ..] => (*first, *second),
        [] | [_] => return Err(unsupported("a slice with the number of bytes", 1)),
    };
    if !is_slice(first) {
        return Err(unsupported("a slice with the first byte", first.into()));
    }
    if second & STARTS_AT_ZERO == 0 || is_later_slice_next(input, bus)? {
        return Err(unsupported(
            "a picture of more than one slice, with the first byte",
            first.into(),
        ));
    }
    Ok(())
}

fn is_slice(first: u8) -> bool {
    SLICE_TYPES.contains(&(first & TYPE_BITS))
}

/// The end of an older picture can be there. Its slice also starts at macroblock 0.
fn is_later_slice_next(input: &Input, bus: &mut impl Access) -> Result<bool, Fault> {
    let mut offset = 0;
    while input.look_at(offset, bus)? == Some(0) {
        offset += 1;
    }
    let mut next = |place| input.look_at(offset + place, bus);
    let is_start = next(0)? == Some(1);
    let is_slice = next(1)?.is_some_and(is_slice);
    Ok(is_start && is_slice && next(2)?.is_some_and(|byte| byte & STARTS_AT_ZERO == 0))
}
