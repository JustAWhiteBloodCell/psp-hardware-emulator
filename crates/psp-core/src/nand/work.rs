//! The operation that the chip does now. See docs/hardware/nand.md#timing

use super::image::{PAGE_SIZE, PAGES};
use crate::{
    rate::TICKS_PER_MICROSECOND,
    saved_state::{Section, StateError, Value},
};

const NANOSECONDS_PER_MICROSECOND: u32 = 1000;

/// All times are from the data sheet of a similar chip. See docs/hardware/nand.md#timing
const READ_CELLS: u32 = cycles(10_000);
const READ_PAGE: u32 = cycles(10_000 + 50 * PAGE_SIZE as u32);
const PROGRAM_PAGE: u32 = cycles(200_000 + 45 * PAGE_SIZE as u32);
const ERASE_BLOCK: u32 = cycles(2_000_000);
const RESET: u32 = cycles(5_000);

/// The bits of the interrupt register. See docs/hardware/nand.md#interrupt
const READY_EVENT: u32 = 1 << 0;
const TRANSFER_EVENT: u32 = 1 << 1;

const fn cycles(nanoseconds: u32) -> u32 {
    nanoseconds / NANOSECONDS_PER_MICROSECOND * TICKS_PER_MICROSECOND
        + nanoseconds % NANOSECONDS_PER_MICROSECOND * TICKS_PER_MICROSECOND
            / NANOSECONDS_PER_MICROSECOND
}

/// What the end of the operation changes in the controller.
#[derive(Default)]
pub(super) struct End {
    pub events: u32,
    pub page_to_read: Option<u32>,
}

/// The chip is busy while there are cycles.
#[derive(Default)]
pub(super) struct Work {
    cycles: u32,
    /// The first page of a write or an erase. The image already has the result.
    page_to_change: Option<u32>,
    end: End,
}

impl Work {
    pub fn read_page(page: u32) -> Self {
        let mut work = Self::new(READ_PAGE, TRANSFER_EVENT);
        work.end.page_to_read = Some(page);
        work
    }

    pub fn program_page(page: u32) -> Self {
        Self::change(page, PROGRAM_PAGE, TRANSFER_EVENT)
    }

    pub fn erase_block(first_page: u32) -> Self {
        Self::change(first_page, ERASE_BLOCK, READY_EVENT)
    }

    pub fn reset() -> Self {
        Self::new(RESET, READY_EVENT)
    }

    /// This has no event. See docs/hardware/nand.md#time-in-the-drivers
    pub fn read_spare() -> Self {
        Self::new(READ_CELLS, 0)
    }

    fn change(page: u32, cycles: u32, events: u32) -> Self {
        let mut work = Self::new(cycles, events);
        work.page_to_change = Some(page);
        work
    }

    fn new(cycles: u32, events: u32) -> Self {
        let end = End {
            events,
            page_to_read: None,
        };
        Self {
            cycles,
            page_to_change: None,
            end,
        }
    }

    /// Does nothing to a different operation.
    pub fn end_spare_read(&mut self) {
        if self.end.events == 0 {
            self.cycles = 0;
        }
    }

    pub fn is_active(&self) -> bool {
        self.cycles != 0
    }

    pub fn page_to_change(&self) -> Option<u32> {
        self.page_to_change
    }

    pub fn cycles_to_end(&self) -> Option<u64> {
        self.is_active().then_some(self.cycles.into())
    }

    /// Gives the end if it comes in these cycles.
    pub fn advance(&mut self, cycles: u32) -> Option<End> {
        if !self.is_active() {
            return None;
        }
        self.cycles = self.cycles.saturating_sub(cycles);
        (!self.is_active()).then(|| std::mem::take(self).end)
    }
}

impl Value for Work {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            cycles,
            page_to_change,
            end: End {
                events,
                page_to_read,
            },
        } = self;
        section.value(cycles)?;
        section.check(*cycles <= ERASE_BLOCK, "the cycles of an operation")?;
        section.value(page_to_change)?;
        section.check(
            page_to_change.is_none_or(|page| page < PAGES),
            "the page that an operation changes",
        )?;
        section.value(events)?;
        section.check(
            *events <= READY_EVENT | TRANSFER_EVENT,
            "the events of an operation",
        )?;
        section.value(page_to_read)?;
        section.check(
            page_to_read.is_none_or(|page| page < PAGES),
            "the page that an operation reads",
        )
    }
}
