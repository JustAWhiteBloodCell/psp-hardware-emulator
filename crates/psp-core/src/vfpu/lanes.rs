//! Instructions that calculate each lane by itself. See docs/hardware/vfpu.md#arithmetic.

use super::{
    Unknown, Vfpu, number,
    prefix::{Destination, Prefixes, Source},
    register::{Size, Vector},
};

pub type Operation = fn(u32, u32) -> u32;

impl Vfpu {
    /// All lanes at the same time, from the vectors S and T.
    pub(super) fn each_lane(&mut self, instruction: u32, prefixes: Prefixes, operation: Operation) {
        let size = Size::of(instruction);
        let s = self.read(Vector::new(instruction >> 8, size));
        let t = self.read(Vector::new(instruction >> 16, size));
        let s = prefixes.s.select(s, size);
        let t = prefixes.t.select(t, size);
        self.write_lanes(instruction, prefixes.d, both(s, t, operation));
    }

    /// All lanes at the same time, from the vector S.
    pub(super) fn each_lane_of_one(
        &mut self,
        instruction: u32,
        s: Source,
        d: Destination,
        operation: impl Fn(u32) -> u32,
    ) {
        let size = Size::of(instruction);
        let values = self.read(Vector::new(instruction >> 8, size));
        let results = s
            .select(values, size)
            .map(|value| value.map_or(0, &operation));
        self.write_lanes(instruction, d, results);
    }

    /// `vscl`. Each lane uses the same number, but the other bits of the prefix T have an effect.
    pub(super) fn scale(&mut self, instruction: u32, prefixes: Prefixes) {
        let size = Size::of(instruction);
        let s = self.read(Vector::new(instruction >> 8, size));
        let t = self.read(Vector::new(instruction >> 16, Size::Single));
        let s = prefixes.s.select(s, size);
        let t = prefixes.t.with_lanes([0; 4]).select(t, Size::Single);
        self.write_lanes(instruction, prefixes.d, both(s, t, number::multiply));
    }

    /// `vcrs`.
    pub(super) fn half_cross_product(
        &mut self,
        instruction: u32,
        prefixes: Prefixes,
    ) -> Result<(), Unknown> {
        if Size::of(instruction) != Size::Triple {
            return Err(Unknown);
        }
        let prefixes = Prefixes {
            s: prefixes.s.with_lanes([1, 2, 0]),
            t: prefixes.t.with_lanes([2, 0, 1]),
            ..prefixes
        };
        self.each_lane(instruction, prefixes, number::multiply);
        Ok(())
    }

    /// One lane after the other, from the last one to the first one. The last lane thus uses the
    /// prefixes. See docs/hardware/vfpu.md#instructions-with-more-than-one-step.
    pub(super) fn lane_after_lane(
        &mut self,
        instruction: u32,
        prefixes: Prefixes,
        operation: Operation,
    ) -> Result<(), Unknown> {
        let size = Size::of(instruction);
        let [d, s, t] = [0, 8, 16].map(|bit| Vector::new(instruction >> bit, size));
        for source in [s, t] {
            if source != d && source.registers() & d.registers() != 0 && size != Size::Single {
                return Err(Unknown);
            }
        }
        let (s, t) = (self.read(s), self.read(t));
        let last = size.lanes() - 1;
        let mut results = std::array::from_fn(|lane| Some(operation(s[lane], t[lane])));
        let only = |values: [u32; 4]| [values[last], 0, 0, 0];
        let s = prefixes.s.select(only(s), Size::Single);
        let t = prefixes.t.select(only(t), Size::Single);
        let [result, ..] = both(s, t, operation);
        results[last] = prefixes.d.apply_to_single(result);
        self.write(d, results);
        Ok(())
    }

    pub(super) fn write_lanes(&mut self, instruction: u32, d: Destination, results: [u32; 4]) {
        let vector = Vector::new(instruction, Size::of(instruction));
        self.write(vector, d.apply(results));
    }
}

/// See docs/hardware/vfpu.md#lanes-outside-the-vector for a lane without a value.
fn both(s: [Option<u32>; 4], t: [Option<u32>; 4], operation: Operation) -> [u32; 4] {
    std::array::from_fn(|lane| match (s[lane], t[lane]) {
        (Some(s), Some(t)) => operation(s, t),
        (None, _) | (_, None) => 0,
    })
}
