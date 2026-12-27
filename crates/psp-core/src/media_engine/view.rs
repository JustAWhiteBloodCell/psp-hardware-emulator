use crate::{
    access::Access, address::PhysAddr, bus::Bus, cpu::Cpu, fault::Fault, quiet_ticks::QuietBus,
};

/// We do not know if the Media Engine can use the graphics memory.
const GRAPHICS_MEMORY: std::ops::Range<u32> = 0x0400_0000..0x0420_0000;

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
    fn run_fast(&mut self, _: &mut Cpu, _: u32) -> u32 {
        0
    }

    /// The private devices get no time.
    fn advance(&mut self, ticks: u32) {
        self.shared.advance(ticks);
    }

    fn has_change(&self) -> bool {
        self.private.has_change() || self.shared.has_change()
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
