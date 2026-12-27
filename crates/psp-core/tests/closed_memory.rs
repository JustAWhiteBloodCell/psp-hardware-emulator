//! The graphics memory while a different part has newer data. The part here is invented.
//! See docs/design.md#closed-graphics-memory

use psp_core::{
    access::Access, address::PhysAddr, bus::Bus, closed_memory::NewerData, device::Device,
    dma_copy, fault::Fault, memory::Memory, saved_state::StateFile,
};
use std::{cell::RefCell, ops::Range, rc::Rc};

const START: u32 = 0x0400_0000;
const NEW: [u8; 4] = [1, 2, 3, 4];
const NEW_WORD: u32 = 0x0403_0201;
const MAIN_RAM: PhysAddr = PhysAddr(0x0800_0000);

type Read = fn(&mut Bus, PhysAddr) -> u32;
type Write = fn(&mut Bus, PhysAddr);

/// The new bytes at the start of the graphics memory are 1, 2, 3 and so on.
#[derive(Default)]
struct Part {
    written: Vec<Range<u64>>,
    fails: bool,
}

impl Part {
    fn new_byte(at: u32) -> u8 {
        (at - START + 1) as u8
    }

    fn write_backs(&self) -> usize {
        self.written.len()
    }
}

impl NewerData for Part {
    fn write_back(&mut self, area: &Range<u64>, memory: &mut Memory) -> Result<(), Fault> {
        self.written.push(area.clone());
        if self.fails {
            return Err(Fault::Renderer);
        }
        (area.start as u32..area.end as u32)
            .try_for_each(|at| memory.write(PhysAddr(at), [Self::new_byte(at)]))
    }
}

/// The part has four new bytes. The bytes after them are 9.
fn closed() -> (Bus, Rc<RefCell<Part>>) {
    closed_areas(&[area(0, 4)])
}

/// The offsets are from the start of the graphics memory.
fn area(start: u32, end: u32) -> Range<u64> {
    (START + start).into()..(START + end).into()
}

fn closed_areas(areas: &[Range<u64>]) -> (Bus, Rc<RefCell<Part>>) {
    let mut memory = Memory::new([0; 0x1000]);
    memory.slice_mut(PhysAddr(START), 64).unwrap().fill(9);
    let part = Rc::new(RefCell::new(Part::default()));
    memory.close(areas.to_vec(), part.clone());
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
        assert_eq!(part.borrow().write_backs(), 1, "{name}");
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
        assert_eq!(part.borrow().write_backs(), 1, "{name}");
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
    assert_eq!(part.borrow().write_backs(), 1);

    let (bus, part) = closed();
    let mut memory = bus.memory;
    memory.slice_mut(PhysAddr(START + 2), 1).unwrap()[0] = 7;
    assert_eq!(memory.read(at), Ok([1, 2, 7, 4]));
    assert_eq!(part.borrow().write_backs(), 1);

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
    assert_eq!(part.borrow().write_backs(), 1);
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
        assert_eq!(part.borrow().write_backs(), 1);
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
    assert_eq!(part.borrow().write_backs(), 0);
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
    assert_eq!(part.borrow().write_backs(), 0);
    memory.close([area(0, 4)], part.clone());
    assert_eq!(memory.read(PhysAddr(START)), Ok(NEW));
    // A reader opened it, so the bytes are the new ones.
    memory.uncover().unwrap();
    assert_eq!(memory.read(PhysAddr(START)), Ok(NEW));
    assert_eq!((part.borrow().write_backs(), memory.openings()), (1, 1));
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

/// An access beside an area does not need its new bytes. The offsets of the area are 8 and 16.
#[test]
fn an_access_opens_only_the_area_that_it_touches() {
    type Try = fn(&mut Bus, PhysAddr);
    let tries: [(&str, u32, Try); 7] = [
        ("read of 8 bits", 1, |bus, at| {
            bus.read8(at).unwrap();
        }),
        ("write of 8 bits", 1, |bus, at| bus.write8(at, 5).unwrap()),
        ("read of 32 bits", 4, |bus, at| {
            bus.read32(at).unwrap();
        }),
        ("write of 32 bits", 4, |bus, at| {
            bus.write32(at, 5).unwrap();
        }),
        ("direct read", 1, |bus, at| {
            bus.memory.read::<1>(at).unwrap();
        }),
        ("direct write", 1, |bus, at| {
            bus.memory.write(at, [5]).unwrap();
        }),
        ("slice to change", 1, |bus, at| {
            bus.memory.slice_mut(at, 1).unwrap()[0] = 5;
        }),
    ];
    let areas = [area(8, 16), area(32, 40)];
    for (name, size, access) in tries {
        for (at, opens) in [(8 - size, false), (8, true), (16 - size, true), (16, false)] {
            let (mut bus, part) = closed_areas(&areas);
            access(&mut bus, PhysAddr(START + at));
            let expected = &areas[..usize::from(opens)];
            assert_eq!(part.borrow().written, expected, "{name} at {at}");
            assert_eq!(bus.memory.openings(), u64::from(opens), "{name} at {at}");
        }
    }
}

#[test]
fn a_large_access_gets_the_bytes_of_all_areas() {
    let areas = [area(1, 3), area(5, 6)];
    let (mut bus, part) = closed_areas(&areas);
    let expected = [9, 2, 3, 9, 9, 6, 9, 9];
    assert_eq!(bus.memory.slice(PhysAddr(START), 8), Ok(&expected[..]));
    assert_eq!(
        bus.memory.slice(PhysAddr(START + 2), 4),
        Ok(&[3, 9, 9, 6][..])
    );
    assert_eq!(bus.memory.slice(PhysAddr(START), 8), Ok(&expected[..]));
    assert_eq!(part.borrow().written, areas);
    // The next read must not get the bytes from before this write.
    bus.write8(PhysAddr(START + 3), 7).unwrap();
    let expected = [9, 2, 3, 7, 9, 6, 9, 9];
    assert_eq!(bus.memory.slice(PhysAddr(START), 8), Ok(&expected[..]));
}

/// The part gets a memory with only the area, so an error in it cannot change other bytes.
#[test]
fn the_part_cannot_write_beside_its_area() {
    struct Wrong;
    impl NewerData for Wrong {
        fn write_back(&mut self, area: &Range<u64>, memory: &mut Memory) -> Result<(), Fault> {
            memory.write(PhysAddr(area.end as u32), [1])
        }
    }
    let mut memory = Memory::new([0; 0x1000]);
    memory.close([area(4, 8)], Rc::new(RefCell::new(Wrong)));
    let after = PhysAddr(START + 8);
    let result = memory.read::<1>(PhysAddr(START + 4));
    assert_eq!(result, Err(Fault::Unmapped(after)));
}

/// Numbers without a system. The same start gives the same numbers.
struct Random(u32);

impl Random {
    fn below(&mut self, limit: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) % limit
    }
}

/// The simple way writes all areas at the start. The two ways must have the same bytes after each
/// access, and in a saved state.
#[test]
fn many_accesses_get_the_same_bytes_as_a_memory_that_was_always_open() {
    const SIZE: u32 = 96;
    let areas = [area(8, 24), area(24, 29), area(41, 42), area(60, 90)];
    let save = |memory: &mut Memory| {
        let mut file = StateFile::save();
        memory.state(&mut file).unwrap();
        file.into_bytes().unwrap()
    };
    for seed in 0..300 {
        let mut random = Random(seed);
        let (mut bus, part) = closed_areas(&areas);
        let (mut open, _) = closed_areas(&areas);
        open.memory
            .slice_mut(PhysAddr(START), SIZE as usize)
            .unwrap();
        let mut touched = [false; 4];
        for step in 0..random.below(8) {
            let name = format!("seed {seed}, step {step}");
            let kind = random.below(6);
            let size = if kind < 2 { 4 } else { 1 + random.below(40) };
            let offset = random.below(SIZE - size);
            let offset = if kind < 2 { offset & !3 } else { offset };
            let at = PhysAddr(START + offset);
            let value = random.below(256);
            match kind {
                0 => assert_eq!(bus.read32(at), open.read32(at), "{name}"),
                1 => [&mut bus, &mut open].map(|bus| bus.write32(at, value).unwrap())[0],
                2 | 3 => {
                    let size = size as usize;
                    let bytes = bus.memory.slice(at, size);
                    assert_eq!(bytes, open.memory.slice(at, size), "{name}");
                }
                _ => {
                    for bus in [&mut bus, &mut open] {
                        let bytes = bus.memory.slice_mut(at, size as usize).unwrap();
                        bytes[0] ^= value as u8;
                    }
                }
            }
            let end = u64::from(at.0 + size);
            for (touched, area) in touched.iter_mut().zip(&areas) {
                *touched |= area.start < end && u64::from(at.0) < area.end;
            }
        }
        let expected = touched.iter().filter(|&&touched| touched).count();
        assert_eq!(part.borrow().write_backs(), expected, "seed {seed}");
        assert_eq!(bus.memory.openings(), expected as u64, "seed {seed}");
        if seed < 3 {
            // A state is large, so only the first cases compare it.
            assert!(
                save(&mut bus.memory) == save(&mut open.memory),
                "seed {seed}"
            );
        }
        let [bytes, expected] = [&mut bus, &mut open].map(|bus| {
            let bytes = bus.memory.slice_mut(PhysAddr(START), SIZE as usize);
            bytes.unwrap().to_vec()
        });
        assert_eq!(bytes, expected, "seed {seed}");
        assert_eq!(part.borrow().write_backs(), areas.len(), "seed {seed}");
    }
}
