//! Tells how many instructions a CPU runs in each tick. See docs/design.md#ticks

use crate::saved_state::{Section, SectionId, StateError, StateFile};

pub const STATE: SectionId = SectionId {
    name: "CPU clock",
    version: 1,
};

/// More than the largest product of the registers. Larger numbers can overflow.
const LIMIT: u32 = 1 << 16;

/// A fraction. The products of the registers are always much smaller than 32 bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ratio {
    pub numerator: u32,
    pub denominator: u32,
}

impl Ratio {
    pub const ONE: Self = Self::new(1, 1);

    pub const fn new(numerator: u32, denominator: u32) -> Self {
        Self {
            numerator,
            denominator,
        }
    }

    /// Does not reduce the fraction, because a large denominator loses less time at a change.
    #[must_use]
    pub fn times(self, other: Self) -> Self {
        Self {
            numerator: self.numerator * other.numerator,
            denominator: self.denominator * other.denominator,
        }
    }

    /// The format of the registers. The driver never writes the numerator 0 or a ratio above 1, so
    /// their speed is not known. See docs/hardware/clock-ratio.md#registers
    pub fn of_register(value: u32) -> Option<Self> {
        let ratio = Self::new(value >> 16, value & 0xFFFF);
        (1..=ratio.denominator)
            .contains(&ratio.numerator)
            .then_some(ratio)
    }

    pub fn state(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            numerator,
            denominator,
        } = self;
        section.value(numerator)?;
        section.value(denominator)?;
        let is_known = (1..LIMIT).contains(numerator) && (1..LIMIT).contains(denominator);
        section.check(is_known, "the speed")
    }

    fn is_one(self) -> bool {
        self.numerator == self.denominator
    }
}

#[derive(Debug)]
pub struct CpuClock {
    /// The instructions in one tick.
    speed: Ratio,
    /// The part of the next instruction that is complete. Its unit is `1 / speed.denominator`.
    remainder: u32,
    /// The instructions that the present tick still has. It is 0 between two ticks.
    owed: u32,
}

impl Default for CpuClock {
    fn default() -> Self {
        Self {
            speed: Ratio::ONE,
            remainder: 0,
            owed: 0,
        }
    }
}

/// How instructions and ticks belong together. The short loop of the machine uses it.
/// See docs/design.md#quiet-steps
pub trait Pace {
    /// The instructions that end in this number of ticks.
    fn instructions_in(&self, ticks: u32) -> u32;
    /// Goes into the tick of the next instruction, and gives the number of ticks before it.
    fn go_to_instruction(&mut self) -> u32;
    /// Counts instructions, and gives the number of ticks that are now complete.
    fn count(&mut self, instructions: u32) -> u32;
    /// Does complete ticks that have no instruction.
    fn skip_empty(&mut self, ticks: u32);
}

/// 222 MHz: one instruction in each tick. The compiler makes a loop without calculations from it.
pub struct UsualClock;

impl Pace for UsualClock {
    fn instructions_in(&self, ticks: u32) -> u32 {
        ticks
    }

    fn go_to_instruction(&mut self) -> u32 {
        0
    }

    fn count(&mut self, instructions: u32) -> u32 {
        instructions
    }

    fn skip_empty(&mut self, _: u32) {}
}

impl CpuClock {
    /// `UsualClock` then gives the same results.
    pub fn is_usual(&self) -> bool {
        self.speed.is_one()
    }

    /// The next tick has the new speed. The CPU loses less than one unit of the remainder.
    pub fn set_speed(&mut self, speed: Ratio) {
        if speed != self.speed {
            let units = u64::from(self.remainder) * u64::from(speed.denominator);
            self.remainder = (units / u64::from(self.speed.denominator)) as u32;
            self.speed = speed;
        }
    }

    pub fn start_tick(&mut self) {
        // The two CPUs do this in each tick, so it uses no number of 64 bits.
        let units = self.remainder + self.speed.numerator;
        self.owed = units / self.speed.denominator;
        self.remainder = units % self.speed.denominator;
    }

    /// The number of instructions that the present tick still has.
    pub fn in_tick(&self) -> u32 {
        self.owed
    }

    /// The present tick still has an instruction.
    pub fn is_in_tick(&self) -> bool {
        self.owed != 0
    }

    /// The ticks that have together not more than this number of instructions.
    pub fn ticks_with(&self, instructions: u32) -> u32 {
        if self.speed.is_one() {
            return instructions;
        }
        let end = (u64::from(instructions) + 1) * u64::from(self.speed.denominator);
        let units = end - u64::from(self.remainder) - 1;
        u32::try_from(units / u64::from(self.speed.numerator)).unwrap_or(u32::MAX)
    }

    /// Does complete ticks, and gives the number of their instructions.
    pub fn skip_ticks(&mut self, ticks: u32) -> u32 {
        if self.speed.is_one() {
            return ticks;
        }
        let (instructions, remainder) = self.after(ticks);
        self.remainder = remainder;
        instructions as u32
    }

    /// The instructions and the remainder after this number of ticks.
    fn after(&self, ticks: u32) -> (u64, u32) {
        let units = u64::from(self.remainder) + u64::from(ticks) * u64::from(self.speed.numerator);
        let denominator = u64::from(self.speed.denominator);
        (units / denominator, (units % denominator) as u32)
    }

    pub fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let Self {
            speed,
            remainder,
            // A save is between two ticks.
            owed: _,
        } = self;
        file.section(STATE, |section| {
            speed.state(section)?;
            section.value(remainder)?;
            section.check(*remainder < speed.denominator, "the remainder")
        })
    }
}

impl Pace for CpuClock {
    fn instructions_in(&self, ticks: u32) -> u32 {
        let new = ticks - u32::from(self.owed != 0);
        let (instructions, _) = self.after(new);
        u32::try_from(instructions + u64::from(self.owed)).unwrap_or(u32::MAX)
    }

    fn go_to_instruction(&mut self) -> u32 {
        if self.owed != 0 {
            return 0;
        }
        let empty = self.ticks_with(0);
        self.skip_ticks(empty);
        self.start_tick();
        empty
    }

    fn count(&mut self, instructions: u32) -> u32 {
        if instructions < self.owed {
            self.owed -= instructions;
            return 0;
        }
        let present = u32::from(self.owed != 0);
        let new = instructions - self.owed;
        self.owed = 0;
        if new == 0 {
            return present;
        }
        // All instructions but one, the ticks before the last one, and its tick.
        let before = self.ticks_with(new - 1);
        let done = self.skip_ticks(before);
        self.start_tick();
        self.owed -= new - done;
        present + before + u32::from(self.owed == 0)
    }

    fn skip_empty(&mut self, ticks: u32) {
        self.skip_ticks(ticks);
    }
}
