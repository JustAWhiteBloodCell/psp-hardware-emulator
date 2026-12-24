use std::{cell::RefCell, rc::Rc};

use psp_core::{
    access::Access,
    address::PhysAddr,
    bus::Bus,
    device::{Device, Narrow},
    fault::Fault,
    memory::Memory,
};

const RAM: PhysAddr = PhysAddr(0x0800_0000);
const BASE: u32 = 0x1C10_0000;

/// Register 0 holds a value. A write to register 4 copies it to RAM.
struct Copier(u32);

impl Device for Copier {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset {
            0 => Ok(self.0),
            _ => Err(Fault::Register {
                device: "copier",
                offset,
            }),
        }
    }

    fn write(&mut self, offset: u32, value: u32, memory: &mut Memory) -> Result<(), Fault> {
        match offset {
            0 => self.0 = value,
            4 => memory.write(PhysAddr(value), self.0.to_le_bytes())?,
            _ => {
                return Err(Fault::Register {
                    device: "copier",
                    offset,
                });
            }
        }
        Ok(())
    }
}

fn bus() -> Bus {
    let mut bus = Bus::new(Memory::new([0; 0x1000]));
    bus.attach(PhysAddr(BASE), 0x100, Box::new(Copier(0)));
    bus
}

#[test]
fn memory_is_little_endian() {
    let mut bus = bus();
    bus.write32(RAM, 0x1234_5678).unwrap();
    assert_eq!(bus.read8(RAM), Ok(0x78));
    assert_eq!(bus.read16(PhysAddr(RAM.0 + 2)), Ok(0x1234));
    bus.write8(RAM, 0xFF).unwrap();
    bus.write16(PhysAddr(RAM.0 + 2), 0xABCD).unwrap();
    assert_eq!(bus.read32(RAM), Ok(0xABCD_56FF));
}

#[test]
fn a_device_gets_offsets_and_can_write_to_memory() {
    let mut bus = bus();
    bus.write32(PhysAddr(BASE), 42).unwrap();
    bus.write32(PhysAddr(BASE + 4), RAM.0).unwrap();
    assert_eq!(bus.read32(PhysAddr(BASE)), Ok(42));
    assert_eq!(bus.read32(RAM), Ok(42));
}

#[test]
fn unknown_accesses_are_faults() {
    let mut bus = bus();
    let after = PhysAddr(BASE + 0x100);
    assert_eq!(bus.read32(after), Err(Fault::Unmapped(after)));
    let unknown = Fault::Register {
        device: "copier",
        offset: 8,
    };
    assert_eq!(bus.read32(PhysAddr(BASE + 8)), Err(unknown));
    assert_eq!(bus.read8(PhysAddr(BASE)), Err(Fault::Width(PhysAddr(BASE))));
    assert_eq!(
        bus.write16(PhysAddr(BASE), 0),
        Err(Fault::Width(PhysAddr(BASE)))
    );
    let odd = PhysAddr(BASE + 2);
    assert_eq!(bus.read32(odd), Err(Fault::Unaligned(odd)));
}

/// Keeps the last narrow access. A read gives a value with more bits than the access.
struct Recorder(Option<(u32, Narrow, u32)>);

impl Device for Recorder {
    fn read(&mut self, _: u32) -> Result<u32, Fault> {
        Ok(0)
    }

    fn write(&mut self, _: u32, _: u32, _: &mut Memory) -> Result<(), Fault> {
        Ok(())
    }

    fn read_narrow(&mut self, offset: u32, width: Narrow) -> Option<Result<u32, Fault>> {
        self.0 = Some((offset, width, 0));
        Some(Ok(0xABCD))
    }

    fn write_narrow(
        &mut self,
        offset: u32,
        width: Narrow,
        value: u32,
        _: &mut Memory,
    ) -> Option<Result<(), Fault>> {
        self.0 = Some((offset, width, value));
        Some(Ok(()))
    }
}

#[test]
fn a_device_gets_the_width_of_each_access() {
    let mut bus = bus();
    let recorder = Rc::new(RefCell::new(Recorder(None)));
    bus.attach(PhysAddr(0x1000_0000), 8, Box::new(recorder.clone()));
    assert_eq!(bus.read8(PhysAddr(0x1000_0003)), Ok(0xCD));
    assert_eq!(recorder.borrow().0, Some((3, Narrow::Bits8, 0)));
    assert_eq!(bus.read16(PhysAddr(0x1000_0006)), Ok(0xABCD));
    assert_eq!(recorder.borrow().0, Some((6, Narrow::Bits16, 0)));
    bus.write8(PhysAddr(0x1000_0001), 0xFE).unwrap();
    assert_eq!(recorder.borrow().0, Some((1, Narrow::Bits8, 0xFE)));
    bus.write16(PhysAddr(0x1000_0002), 0x8765).unwrap();
    assert_eq!(recorder.borrow().0, Some((2, Narrow::Bits16, 0x8765)));
}

#[test]
fn a_device_access_that_is_not_aligned_is_a_fault() {
    let mut bus = bus();
    let recorder = Rc::new(RefCell::new(Recorder(None)));
    bus.attach(PhysAddr(0x1000_0000), 8, Box::new(recorder.clone()));
    let odd = PhysAddr(0x1000_0001);
    assert_eq!(bus.read16(odd), Err(Fault::Unaligned(odd)));
    assert_eq!(bus.write16(odd, 0), Err(Fault::Unaligned(odd)));
    assert_eq!(recorder.borrow().0, None);
}

/// Keeps the interrupt lines in its bits active.
struct Lines(u64);

impl Device for Lines {
    fn read(&mut self, _: u32) -> Result<u32, Fault> {
        Ok(0)
    }

    fn write(&mut self, _: u32, _: u32, _: &mut Memory) -> Result<(), Fault> {
        self.0 = 0;
        Ok(())
    }

    fn interrupts(&self) -> u64 {
        self.0
    }
}

#[test]
fn the_bus_joins_the_interrupts_of_all_devices() {
    let mut bus = bus();
    assert_eq!(bus.interrupts(), 0);
    bus.attach(PhysAddr(0x1000_0000), 4, Box::new(Lines(1 << 4)));
    bus.attach(PhysAddr(0x1000_0010), 4, Box::new(Lines(1 << 63)));
    assert_eq!(bus.interrupts(), 1 << 63 | 1 << 4);
    bus.write32(PhysAddr(0x1000_0000), 0).unwrap();
    assert_eq!(bus.interrupts(), 1 << 63);
}

/// Counts cycles in register 0.
struct Clock(u32);

impl Device for Clock {
    fn read(&mut self, _: u32) -> Result<u32, Fault> {
        Ok(self.0)
    }

    fn write(&mut self, _: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        self.0 = value;
        Ok(())
    }

    fn advance(&mut self, cycles: u32) {
        self.0 += cycles;
    }
}

#[test]
fn the_machine_can_keep_a_handle_to_a_device() {
    let mut bus = bus();
    let at = PhysAddr(0x1000_0000);
    let clock = Rc::new(RefCell::new(Clock(0)));
    bus.attach(at, 4, Box::new(clock.clone()));
    bus.advance(3);
    assert_eq!(bus.read32(at), Ok(3));
    bus.write32(at, 10).unwrap();
    assert_eq!(clock.borrow().0, 10);
}

#[test]
#[should_panic(expected = "overlaps")]
fn two_devices_cannot_share_an_address() {
    bus().attach(PhysAddr(BASE + 0xFC), 8, Box::new(Clock(0)));
}

#[test]
#[should_panic(expected = "overlaps")]
fn a_device_cannot_be_on_top_of_memory() {
    bus().attach(PhysAddr(RAM.0 - 4), 8, Box::new(Clock(0)));
}
