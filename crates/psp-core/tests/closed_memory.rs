//! The graphics memory while a different part has newer data. The part here is invented.
//! See docs/design.md#closed-graphics-memory

use psp_core::{
    access::Access, address::PhysAddr, bus::Bus, closed_memory::NewerData, device::Device,
    dma_copy, fault::Fault, memory::Memory,
};
use std::{cell::RefCell, rc::Rc};

const START: u32 = 0x0400_0000;
const NEW: [u8; 4] = [1, 2, 3, 4];
const NEW_WORD: u32 = 0x0403_0201;
const MAIN_RAM: PhysAddr = PhysAddr(0x0800_0000);

type Read = fn(&mut Bus, PhysAddr) -> u32;
type Write = fn(&mut Bus, PhysAddr);

/// Has four new bytes at the start of the graphics memory.
#[derive(Default)]
struct Part {
    write_backs: u32,
    fails: bool,
}

impl NewerData for Part {
    fn write_back(&mut self, memory: &mut Memory) -> Result<(), Fault> {
        self.write_backs += 1;
        if self.fails {
            return Err(Fault::Renderer);
        }
        memory.write(PhysAddr(START), NEW)
    }
}

/// The bytes after the new ones are 9.
fn closed() -> (Bus, Rc<RefCell<Part>>) {
    let mut memory = Memory::new([0; 0x1000]);
    memory.slice_mut(PhysAddr(START), 64).unwrap().fill(9);
    let part = Rc::new(RefCell::new(Part::default()));
    memory.close(part.clone());
    (Bus::new(memory), part)
}

#[test]
fn a_read_of_the_cpu_gets_the_new_bytes() {
    let at = PhysAddr(START);
    let reads: [(&str, Read, u32); 3] = [
        ("8 bits", |bus, at| bus.read8(at).unwrap().into(), 0x01),
        ("16 bits", |bus, at| bus.read16(at).unwrap().into(), 0x0201),
        ("32 bits", |bus, at| bus.read32(at).unwrap(), NEW_WORD),
    ];
    for (name, read, expected) in reads {
        let (mut bus, part) = closed();
        assert_eq!(read(&mut bus, at), expected, "{name}");
        assert_eq!(read(&mut bus, at), expected, "{name}");
        assert_eq!(part.borrow().write_backs, 1, "{name}");
        assert_eq!(bus.read8(PhysAddr(START + 4)), Ok(9), "{name}");
    }
}

/// The new bytes come first, so they do not replace the bytes of the CPU.
#[test]
fn a_write_of_the_cpu_comes_after_the_new_bytes() {
    let at = PhysAddr(START);
    let writes: [(&str, Write, u32); 3] = [
        (
            "8 bits",
            |bus, at| bus.write8(at, 0xAA).unwrap(),
            0x0403_02AA,
        ),
        (
            "16 bits",
            |bus, at| bus.write16(at, 0xBBAA).unwrap(),
            0x0403_BBAA,
        ),
        (
            "32 bits",
            |bus, at| bus.write32(at, 0xDDCC_BBAA).unwrap(),
            0xDDCC_BBAA,
        ),
    ];
    for (name, write, expected) in writes {
        let (mut bus, part) = closed();
        write(&mut bus, at);
        assert_eq!(bus.read32(at), Ok(expected), "{name}");
        assert_eq!(part.borrow().write_backs, 1, "{name}");
    }
}

/// A device gets the memory from the bus, and it does not know that a region is closed.
#[test]
fn a_direct_access_opens_the_memory() {
    let at = PhysAddr(START);
    let (bus, part) = closed();
    let memory = bus.memory;
    assert_eq!(memory.slice(at, 5), Ok(&[1, 2, 3, 4, 9][..]));
    assert_eq!(memory.read(at), Ok(NEW));
    assert_eq!(part.borrow().write_backs, 1);

    let (bus, part) = closed();
    let mut memory = bus.memory;
    memory.slice_mut(PhysAddr(START + 2), 1).unwrap()[0] = 7;
    assert_eq!(memory.read(at), Ok([1, 2, 7, 4]));
    assert_eq!(part.borrow().write_backs, 1);

    let (bus, _) = closed();
    let mut memory = bus.memory;
    memory.write(PhysAddr(START + 3), [8]).unwrap();
    assert_eq!(memory.read(at), Ok([1, 2, 3, 8]));
}

/// A read without a change of the memory comes first here.
#[test]
fn a_write_after_a_direct_read_keeps_all_bytes() {
    let at = PhysAddr(START);
    let (mut bus, part) = closed();
    assert_eq!(bus.memory.read(at), Ok(NEW));
    bus.write8(at, 6).unwrap();
    assert_eq!(bus.read32(at), Ok(0x0403_0206));
    assert_eq!(bus.memory.slice(PhysAddr(START + 4), 2), Ok(&[9, 9][..]));
    assert_eq!(part.borrow().write_backs, 1);
}

#[test]
fn a_dma_copy_opens_the_memory() {
    // The unit has 2 bytes, and the two addresses increase.
    let control = 0x0C00_0000 | 1 << 21 | 1 << 18 | 2;
    let copies = [
        (START, MAIN_RAM.0, MAIN_RAM.0, NEW),
        (MAIN_RAM.0, START + 2, START, [1, 2, 0, 0]),
    ];
    for (source, destination, result, expected) in copies {
        let (bus, part) = closed();
        let mut memory = bus.memory;
        let (mut channel, _) = dma_copy::new();
        let registers = [source, destination, 0, control, 0xC001];
        for (offset, value) in (0..).step_by(4).zip(registers) {
            channel.write(offset, value, &mut memory).unwrap();
        }
        assert_eq!(memory.read(PhysAddr(result)), Ok(expected));
        assert_eq!(part.borrow().write_backs, 1);
    }
}

#[test]
fn an_access_to_a_different_region_keeps_the_memory_closed() {
    let (mut bus, part) = closed();
    bus.write32(MAIN_RAM, 5).unwrap();
    assert_eq!(bus.read32(MAIN_RAM), Ok(5));
    assert_eq!(bus.read32(PhysAddr(0x0001_0000)), Ok(0));
    assert!(bus.contains(PhysAddr(START)));
    // The mirrors of the graphics memory do not exist. See docs/hardware/memory.md
    let mirror = PhysAddr(0x0420_0000);
    assert_eq!(bus.read32(mirror), Err(Fault::Unmapped(mirror)));
    assert_eq!(bus.memory.read::<4>(mirror), Err(Fault::Unmapped(mirror)));
    assert_eq!(part.borrow().write_backs, 0);
    assert_eq!(bus.memory.openings(), 0);
}

/// The size of an access has the same limits as in the open memory.
#[test]
fn an_access_at_the_end_of_the_closed_memory_has_its_usual_faults() {
    let last = PhysAddr(0x041F_FFFC);
    let (bus, _) = closed();
    assert_eq!(bus.memory.slice(last, 4), Ok(&[0; 4][..]));
    assert_eq!(bus.memory.slice(last, 5), Err(Fault::Unmapped(last)));
    let (mut bus, _) = closed();
    assert_eq!(bus.memory.slice_mut(last, 5), Err(Fault::Unmapped(last)));
    let odd = PhysAddr(START + 1);
    assert_eq!(bus.read16(odd), Err(Fault::Unaligned(odd)));
    assert_eq!(bus.memory.read::<4>(odd), Err(Fault::Unaligned(odd)));
}

/// The part itself uses the old data, so it gets the region without a write-back.
#[test]
fn the_part_can_uncover_the_old_bytes() {
    let (bus, part) = closed();
    let mut memory = bus.memory;
    memory.uncover().unwrap();
    assert_eq!(memory.read(PhysAddr(START)), Ok([9; 4]));
    assert_eq!(part.borrow().write_backs, 0);
    memory.close(part.clone());
    assert_eq!(memory.read(PhysAddr(START)), Ok(NEW));
    // A reader opened it, so the bytes are the new ones.
    memory.uncover().unwrap();
    assert_eq!(memory.read(PhysAddr(START)), Ok(NEW));
    assert_eq!((part.borrow().write_backs, memory.openings()), (1, 1));
}

#[test]
fn a_fault_of_the_part_stops_the_access() {
    let at = PhysAddr(START);
    let (mut bus, part) = closed();
    part.borrow_mut().fails = true;
    assert_eq!(bus.memory.read::<4>(at), Err(Fault::Renderer));
    assert_eq!(bus.read32(at), Err(Fault::Renderer));
    let (mut bus, part) = closed();
    part.borrow_mut().fails = true;
    assert_eq!(bus.write8(at, 0), Err(Fault::Renderer));
}
