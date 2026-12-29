use crate::{
    access::Access,
    address::PhysAddr,
    bus::Bus,
    cpu::{Cpu, Decoded, FastMemory},
    fault::Fault,
    quiet_ticks::QuietBus,
};

/// We do not know if the Media Engine can use the graphics memory. These are its four ranges.
const GRAPHICS_MEMORY: std::ops::Range<u32> = 0x0400_0000..0x0480_0000;

/// Sends an access to the private parts first, and then to the shared bus.
pub struct View<'a> {
    private: &'a mut Bus,
    shared: &'a mut Bus,
}

impl<'a> View<'a> {
    pub(super) fn new(private: &'a mut Bus, shared: &'a mut Bus) -> Self {
        Self { private, shared }
    }

    fn bus(&mut self, at: PhysAddr) -> Result<&mut Bus, Fault> {
        if self.private.contains(at) {
            Ok(self.private)
        } else if GRAPHICS_MEMORY.contains(&at.0) {
            Err(Fault::Unmapped(at))
        } else {
            Ok(self.shared)
        }
    }
}

impl QuietBus for View<'_> {
    fn run_fast(&mut self, cpu: &mut Cpu, limit: u32) -> u32 {
        cpu.run_fast(self, limit)
    }

    /// The private devices get no time.
    fn advance(&mut self, ticks: u32) {
        self.shared.advance(ticks);
    }

    fn has_change(&self) -> bool {
        self.private.has_change() || self.shared.has_change()
    }
}

impl FastMemory for View<'_> {
    /// Only the shared main RAM has decoded code, and no private part is at its addresses.
    fn decoded(&mut self, at: PhysAddr) -> Option<Decoded> {
        self.shared.memory.decoded(at)
    }

    fn first_entry(&self, at: PhysAddr) -> Option<usize> {
        self.shared.memory.first_entry(at)
    }

    #[inline]
    fn next_slot(&self) -> usize {
        self.shared.memory.next_slot()
    }

    #[inline]
    fn entry(&self, number: usize) -> Decoded {
        self.shared.memory.entry(number)
    }

    fn load<const N: usize>(&mut self, at: PhysAddr) -> Option<[u8; N]> {
        self.bus(at).ok()?.memory.load(at)
    }

    fn store<const N: usize>(&mut self, at: PhysAddr, data: [u8; N]) -> Option<Result<(), Fault>> {
        self.bus(at).ok()?.memory.store(at, data)
    }
}

impl Access for View<'_> {
    fn read8(&mut self, at: PhysAddr) -> Result<u8, Fault> {
        self.bus(at)?.read8(at)
    }

    fn read16(&mut self, at: PhysAddr) -> Result<u16, Fault> {
        self.bus(at)?.read16(at)
    }

    fn read32(&mut self, at: PhysAddr) -> Result<u32, Fault> {
        self.bus(at)?.read32(at)
    }

    fn write8(&mut self, at: PhysAddr, value: u8) -> Result<(), Fault> {
        self.bus(at)?.write8(at, value)
    }

    fn write16(&mut self, at: PhysAddr, value: u16) -> Result<(), Fault> {
        self.bus(at)?.write16(at, value)
    }

    fn write32(&mut self, at: PhysAddr, value: u32) -> Result<(), Fault> {
        self.bus(at)?.write32(at, value)
    }
}
