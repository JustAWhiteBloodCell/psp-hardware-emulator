use crate::{
    access::Access,
    address::PhysAddr,
    device::Device,
    fault::Fault,
    memory::{Memory, check_alignment},
    warning::Warning,
};

struct Slot {
    base: u32,
    size: u32,
    device: Box<dyn Device>,
}

impl Slot {
    fn contains(&self, at: PhysAddr) -> bool {
        at.0.checked_sub(self.base)
            .is_some_and(|offset| offset < self.size)
    }
}

/// Sends each access to memory or to a device.
pub struct Bus {
    pub memory: Memory,
    slots: Vec<Slot>,
}

impl Bus {
    pub fn new(memory: Memory) -> Self {
        Self {
            memory,
            slots: Vec::new(),
        }
    }

    pub fn attach(&mut self, base: PhysAddr, size: u32, device: Box<dyn Device>) {
        let end = base.0 + size;
        let is_free = |slot: &Slot| end <= slot.base || slot.base + slot.size <= base.0;
        assert!(
            self.slots.iter().all(is_free) && !self.memory.overlaps(base.0, end),
            "the device at {base} overlaps a different one or memory"
        );
        self.slots.push(Slot {
            base: base.0,
            size,
            device,
        });
    }

    /// Tells if memory or a device is at this address.
    pub fn contains(&self, at: PhysAddr) -> bool {
        self.memory.contains(at) || self.slots.iter().any(|slot| slot.contains(at))
    }

    /// The active interrupt lines of all devices.
    pub fn interrupts(&self) -> u64 {
        self.slots
            .iter()
            .fold(0, |lines, slot| lines | slot.device.interrupts())
    }

    /// The warnings of all devices.
    pub fn warnings(&self) -> Vec<Warning> {
        self.slots
            .iter()
            .flat_map(|slot| slot.device.warnings())
            .collect()
    }

    pub fn advance(&mut self, cycles: u32) {
        for slot in &mut self.slots {
            slot.device.advance(cycles);
        }
    }

    fn read_memory<const N: usize>(&mut self, at: PhysAddr) -> Result<[u8; N], Fault> {
        self.refuse_device(at)?;
        self.memory.read(at)
    }

    fn write_memory<const N: usize>(&mut self, at: PhysAddr, data: [u8; N]) -> Result<(), Fault> {
        self.refuse_device(at)?;
        self.memory.write(at, data)
    }

    fn refuse_device(&mut self, at: PhysAddr) -> Result<(), Fault> {
        match find(&mut self.slots, at) {
            Ok(_) => Err(Fault::Width(at)),
            Err(_) => Ok(()),
        }
    }
}

impl Access for Bus {
    fn read8(&mut self, at: PhysAddr) -> Result<u8, Fault> {
        self.read_memory(at).map(u8::from_le_bytes)
    }

    fn read16(&mut self, at: PhysAddr) -> Result<u16, Fault> {
        self.read_memory(at).map(u16::from_le_bytes)
    }

    fn read32(&mut self, at: PhysAddr) -> Result<u32, Fault> {
        check_alignment(at, 4)?;
        if self.memory.contains(at) {
            return self.memory.read(at).map(u32::from_le_bytes);
        }
        let slot = find(&mut self.slots, at)?;
        slot.device.read(at.0 - slot.base)
    }

    fn write8(&mut self, at: PhysAddr, value: u8) -> Result<(), Fault> {
        self.write_memory(at, value.to_le_bytes())
    }

    fn write16(&mut self, at: PhysAddr, value: u16) -> Result<(), Fault> {
        self.write_memory(at, value.to_le_bytes())
    }

    fn write32(&mut self, at: PhysAddr, value: u32) -> Result<(), Fault> {
        check_alignment(at, 4)?;
        if self.memory.contains(at) {
            return self.memory.write(at, value.to_le_bytes());
        }
        let slot = find(&mut self.slots, at)?;
        slot.device.write(at.0 - slot.base, value, &mut self.memory)
    }
}

fn find(slots: &mut [Slot], at: PhysAddr) -> Result<&mut Slot, Fault> {
    slots
        .iter_mut()
        .find(|slot| slot.contains(at))
        .ok_or(Fault::Unmapped(at))
}
