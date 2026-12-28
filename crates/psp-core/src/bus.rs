use crate::{
    access::Access,
    address::PhysAddr,
    device::{Device, Narrow},
    fault::Fault,
    memory::{Memory, check_alignment},
    saved_state::{SectionId, StateError, StateFile},
    warning::Warning,
};

struct Slot {
    base: u32,
    size: u32,
    device: Box<dyn Device>,
    /// The interrupt lines after the last access or event.
    lines: u64,
}

impl Slot {
    fn contains(&self, at: PhysAddr) -> bool {
        at.0.checked_sub(self.base)
            .is_some_and(|offset| offset < self.size)
    }
}

/// The devices get their ticks at least after this number.
const LONGEST_WAIT: u32 = 1 << 24;

const SECTION: SectionId = SectionId {
    name: "bus",
    version: 1,
};

/// Sends each access to memory or to a device. The devices get their ticks only before an
/// access or at an event. See docs/design.md#events
pub struct Bus {
    pub memory: Memory,
    slots: Vec<Slot>,
    /// The interrupt lines of all devices.
    lines: u64,
    /// The ticks that the devices did not get yet.
    pending: u32,
    /// The ticks until time can change `lines`.
    until_event: u32,
    /// An access or an event occurred after the last `take_change`.
    has_change: bool,
    checks_events: bool,
}

impl Bus {
    pub fn new(memory: Memory) -> Self {
        Self {
            memory,
            slots: Vec::new(),
            lines: 0,
            pending: 0,
            until_event: LONGEST_WAIT,
            has_change: false,
            checks_events: cfg!(debug_assertions),
        }
    }

    pub fn attach(&mut self, base: PhysAddr, size: u32, device: Box<dyn Device>) {
        let end = base.0 + size;
        let is_free = |slot: &Slot| end <= slot.base || slot.base + slot.size <= base.0;
        assert!(
            self.slots.iter().all(is_free) && !self.memory.overlaps(base.0, end),
            "the device at {base} overlaps a different one or memory"
        );
        self.catch_up();
        self.slots.push(Slot {
            base: base.0,
            size,
            device,
            lines: 0,
        });
        self.find_next_event();
    }

    /// Tells if memory or a device is at this address.
    pub fn contains(&self, at: PhysAddr) -> bool {
        self.memory.contains(at) || self.slots.iter().any(|slot| slot.contains(at))
    }

    /// Gives each tick to the devices immediately, and finds a device that forgets an event.
    /// This is slow. A debug build does it from the start.
    pub fn check_events(&mut self, is_on: bool) {
        self.checks_events = is_on;
    }

    pub(crate) fn checks_events(&self) -> bool {
        self.checks_events
    }

    /// The active interrupt lines of all devices.
    pub fn interrupts(&self) -> u64 {
        if self.checks_events {
            self.slots.iter().for_each(check_lines);
        }
        self.lines
    }

    /// Tells if a device can have new work for the machine, after an access or an event.
    pub fn take_change(&mut self) -> bool {
        std::mem::take(&mut self.has_change)
    }

    pub(crate) fn has_change(&self) -> bool {
        self.has_change
    }

    /// The ticks before the next event. In them, time changes no interrupt line.
    pub(crate) fn quiet_ticks(&self) -> u32 {
        if self.checks_events {
            0
        } else {
            self.until_event.saturating_sub(1)
        }
    }

    /// The warnings of all devices.
    pub fn warnings(&self) -> Vec<Warning> {
        self.slots
            .iter()
            .flat_map(|slot| slot.device.warnings())
            .collect()
    }

    pub fn advance(&mut self, ticks: u32) {
        if ticks < self.until_event {
            self.until_event -= ticks;
            self.pending += ticks;
            if self.checks_events {
                self.catch_up();
            }
        } else {
            self.catch_up();
            self.move_devices(ticks);
            self.find_next_event();
        }
    }

    /// Do this before a save. See docs/design.md#saved-states
    pub fn write_back(&mut self) -> Result<(), Fault> {
        let memory = &mut self.memory;
        self.slots
            .iter_mut()
            .try_for_each(|slot| slot.device.write_back(memory))
    }

    /// The memories, the time and all devices.
    pub fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let Self {
            memory,
            slots,
            // The devices give the lines again.
            lines,
            pending,
            until_event,
            has_change,
            // The user of the machine selects it.
            checks_events: _,
        } = self;
        memory.state(file)?;
        file.section(SECTION, |section| {
            section.value(pending)?;
            section.value(until_event)?;
            let has_limit = *pending <= LONGEST_WAIT && *until_event <= LONGEST_WAIT;
            section.check(has_limit, "the cycles until the next event")?;
            section.value(has_change)
        })?;
        for slot in &mut *slots {
            slot.device.state(file)?;
        }
        *lines = 0;
        for slot in slots {
            slot.lines = slot.device.interrupts();
            *lines |= slot.lines;
        }
        Ok(())
    }

    /// Gives the devices the ticks that they did not get yet.
    pub(crate) fn catch_up(&mut self) {
        let ticks = std::mem::take(&mut self.pending);
        if ticks != 0 {
            self.move_devices(ticks);
        }
    }

    fn move_devices(&mut self, ticks: u32) {
        for slot in &mut self.slots {
            slot.device.advance(ticks);
        }
    }

    /// Reads the lines and the next event of all devices again. The machine calls it after it
    /// changes a device through a handle.
    pub fn find_next_event(&mut self) {
        self.has_change = true;
        self.lines = 0;
        let mut until_event = u64::from(LONGEST_WAIT);
        for slot in &mut self.slots {
            slot.lines = slot.device.interrupts();
            self.lines |= slot.lines;
            if let Some(ticks) = slot.device.cycles_to_event() {
                until_event = until_event.min(ticks);
            }
        }
        self.until_event = until_event as u32;
    }

    /// An access can change the lines and the next event of each device, not only of its own.
    fn use_device<T>(
        &mut self,
        at: PhysAddr,
        access: impl FnOnce(&mut dyn Device, u32, &mut Memory) -> Result<T, Fault>,
    ) -> Result<T, Fault> {
        self.catch_up();
        let slot = find(&mut self.slots, at)?;
        let result = access(&mut *slot.device, at.0 - slot.base, &mut self.memory);
        self.find_next_event();
        result
    }

    /// Gives nothing if there is no memory at this address.
    #[inline]
    fn load<const N: usize>(&mut self, at: PhysAddr) -> Result<Option<[u8; N]>, Fault> {
        if let Some(bytes) = self.memory.load(at) {
            return Ok(Some(bytes));
        }
        let bytes = self.memory.find_bytes(at, N)?;
        Ok(bytes.and_then(|bytes| bytes.first_chunk().copied()))
    }

    /// Tells if there is memory at this address.
    #[inline]
    fn store<const N: usize>(&mut self, at: PhysAddr, data: [u8; N]) -> Result<bool, Fault> {
        if let Some(stored) = self.memory.store(at, data) {
            return stored.map(|()| true);
        }
        let place = self.memory.find_bytes(at, N)?;
        Ok(place.map(|place| place.copy_from_slice(&data)).is_some())
    }

    fn read_narrow(&mut self, at: PhysAddr, width: Narrow) -> Result<u32, Fault> {
        self.use_device(at, |device, offset, _| {
            device
                .read_narrow(offset, width)
                .unwrap_or(Err(Fault::Width(at)))
        })
    }

    fn write_narrow(&mut self, at: PhysAddr, width: Narrow, value: u32) -> Result<(), Fault> {
        self.use_device(at, |device, offset, memory| {
            device
                .write_narrow(offset, width, value, memory)
                .unwrap_or(Err(Fault::Width(at)))
        })
    }
}

impl Access for Bus {
    fn read8(&mut self, at: PhysAddr) -> Result<u8, Fault> {
        if let Some(bytes) = self.load(at)? {
            return Ok(u8::from_le_bytes(bytes));
        }
        self.read_narrow(at, Narrow::Bits8).map(|value| value as u8)
    }

    fn read16(&mut self, at: PhysAddr) -> Result<u16, Fault> {
        check_alignment(at, 2)?;
        if let Some(bytes) = self.load(at)? {
            return Ok(u16::from_le_bytes(bytes));
        }
        self.read_narrow(at, Narrow::Bits16)
            .map(|value| value as u16)
    }

    fn read32(&mut self, at: PhysAddr) -> Result<u32, Fault> {
        check_alignment(at, 4)?;
        if let Some(bytes) = self.load(at)? {
            return Ok(u32::from_le_bytes(bytes));
        }
        self.use_device(at, |device, offset, _| device.read(offset))
    }

    fn write8(&mut self, at: PhysAddr, value: u8) -> Result<(), Fault> {
        if self.store(at, value.to_le_bytes())? {
            return Ok(());
        }
        self.write_narrow(at, Narrow::Bits8, value.into())
    }

    fn write16(&mut self, at: PhysAddr, value: u16) -> Result<(), Fault> {
        check_alignment(at, 2)?;
        if self.store(at, value.to_le_bytes())? {
            return Ok(());
        }
        self.write_narrow(at, Narrow::Bits16, value.into())
    }

    fn write32(&mut self, at: PhysAddr, value: u32) -> Result<(), Fault> {
        check_alignment(at, 4)?;
        if self.store(at, value.to_le_bytes())? {
            return Ok(());
        }
        self.use_device(at, |device, offset, memory| {
            device.write(offset, value, memory)
        })
    }
}

fn check_lines(slot: &Slot) {
    assert!(
        slot.device.interrupts() == slot.lines,
        "{} changed its interrupt lines, but it did not give this event to the bus",
        slot.device.name()
    );
}

fn find(slots: &mut [Slot], at: PhysAddr) -> Result<&mut Slot, Fault> {
    slots
        .iter_mut()
        .find(|slot| slot.contains(at))
        .ok_or(Fault::Unmapped(at))
}
