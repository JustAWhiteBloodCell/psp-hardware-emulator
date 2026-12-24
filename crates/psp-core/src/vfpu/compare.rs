//! Instructions that write or read the condition bits. See docs/hardware/vfpu.md#comparisons.

use std::cmp::Ordering;

use super::{
    Action, Unknown, Vfpu, number,
    prefix::{Destination, Prefixes, Source},
    register::{Size, Vector},
};
use crate::fpu::float::{is_infinite, is_nan, is_zero};

const ANY: u32 = 1 << 4;
const ALL: u32 = 1 << 5;

impl Vfpu {
    /// `vcmp`.
    pub(super) fn compare_vectors(
        &mut self,
        instruction: u32,
        prefixes: Prefixes,
    ) -> Result<(), Unknown> {
        let condition = instruction & 0x7F;
        if condition > 0xF {
            return Err(Unknown);
        }
        let size = Size::of(instruction);
        let s = self.read(Vector::new(instruction >> 8, size));
        let t = self.read(Vector::new(instruction >> 16, size));
        let s = prefixes.s.apply(s, size)?;
        let t = prefixes.t.apply(t, size)?;
        let lanes = (1 << size.lanes()) - 1;
        let mut bits = 0;
        for lane in 0..size.lanes() {
            bits |= u32::from(is_true(condition, s[lane], t[lane])) << lane;
        }
        if bits != 0 {
            bits |= ANY;
        }
        if bits & lanes == lanes {
            bits |= ALL;
        }
        self.control.set_conditions(lanes | ANY | ALL, bits);
        Ok(())
    }

    /// `vcmovt` and `vcmovf`.
    pub(super) fn move_with_condition(
        &mut self,
        instruction: u32,
        prefixes: Prefixes,
    ) -> Result<(), Unknown> {
        const IF_FALSE: u32 = 1 << 19;
        const EACH_LANE: u32 = 6;
        let size = Size::of(instruction);
        let changes_result =
            (prefixes.t, prefixes.d) != (Source::NO_EFFECT, Destination::NO_EFFECT);
        if changes_result && size != Size::Quad {
            return Err(Unknown);
        }
        let d = Vector::new(instruction, size);
        let s = self.read(Vector::new(instruction >> 8, size));
        let s = prefixes.s.apply(s, size)?;
        let old = prefixes.t.apply(self.read(d), size)?;
        let selector = instruction >> 16 & 7;
        let wanted = instruction & IF_FALSE == 0;
        let results = std::array::from_fn(|lane| {
            let bit = if selector == EACH_LANE {
                lane as u32
            } else {
                selector
            };
            let is_moved = self.control.condition(bit) == wanted;
            if is_moved { s[lane] } else { old[lane] }
        });
        self.write(d, prefixes.d.apply(results));
        Ok(())
    }

    /// `bvf`, `bvt`, `bvfl` and `bvtl`. The bits 6 and 7 of the conditions are always 0.
    pub(super) fn branch(&self, instruction: u32) -> Action {
        const IF_TRUE: u32 = 1 << 16;
        const LIKELY: u32 = 1 << 17;
        let condition = self.control.condition(instruction >> 18 & 7);
        Action::Branch {
            taken: condition == (instruction & IF_TRUE != 0),
            likely: instruction & LIKELY != 0,
        }
    }
}

fn is_true(condition: u32, s: u32, t: u32) -> bool {
    let relation = number::relation(s, t);
    match condition {
        0 => false,
        1 => relation == Some(Ordering::Equal),
        2 => relation == Some(Ordering::Less),
        3 => relation.is_some_and(Ordering::is_le),
        4 => true,
        5 => relation != Some(Ordering::Equal),
        6 => relation.is_some_and(Ordering::is_ge),
        7 => relation == Some(Ordering::Greater),
        // Bit 2 gives the opposite result.
        _ => is_in_class(condition, s) == (condition & 4 == 0),
    }
}

fn is_in_class(condition: u32, s: u32) -> bool {
    match condition & 3 {
        0 => is_zero(number::flush(s)),
        1 => is_nan(s),
        2 => is_infinite(s),
        _ => is_nan(s) || is_infinite(s),
    }
}
