//! Accesses of the CPU and of the DMA through the four ranges of the graphics memory.
//! See docs/hardware/graphics-memory.md#second-range.

use psp_core::{
    access::Access, address::PhysAddr, bus::Bus, closed_memory::NewerData, device::Device,
    dma_copy, fault::Fault, graphics_memory::GraphicsMemory, memory::Memory,
    saved_state::StateFile,
};
use std::{cell::RefCell, ops::Range, rc::Rc};

const START: u32 = 0x0400_0000;
const SECOND: u32 = 0x0420_0000;
const THIRD: u32 = 0x0440_0000;
const FOURTH: u32 = 0x0460_0000;
const END: u32 = 0x0480_0000;
const REGISTERS: u32 = 0x1D50_0000;
const MAIN_RAM: u32 = 0x0800_0000;

/// Each 32 bits of the first range have their offset. The translation is off.
fn bus() -> Bus {
    let mut memory = Memory::new([0; 0x1000]);
    let bytes = memory.slice_mut(PhysAddr(START), 0x20_0000).unwrap();
    for (offset, word) in (0_u32..).step_by(4).zip(bytes.as_chunks_mut::<4>().0) {
        *word = offset.to_le_bytes();
    }
    let registers = Box::new(GraphicsMemory::new(&memory));
    let mut bus = Bus::new(memory);
    bus.attach(PhysAddr(REGISTERS), 0x100, registers);
    bus
}

/// The driver writes half of the width, and then 0 to the switch.
fn set_width(bus: &mut Bus, width: u32) {
    bus.write32(PhysAddr(REGISTERS + 0x80), width / 2).unwrap();
    bus.write32(PhysAddr(REGISTERS + 0x70), 0).unwrap();
}

fn read(bus: &mut Bus, at: u32) -> u32 {
    bus.read32(PhysAddr(at)).unwrap()
}

#[test]
fn the_cpu_reads_through_each_range() {
    let mut bus = bus();
    let without_translation = [
        (START, 0x20),
        (SECOND, 0x620),
        (THIRD, 0x20),
        (FOURTH, 0x620),
    ];
    for (range, expected) in without_translation {
        assert_eq!(read(&mut bus, range + 0x20), expected, "{range:#x}");
    }
    set_width(&mut bus, 0x400);
    for (range, expected) in [
        (START, 0x20),
        (SECOND, 0x2060),
        (THIRD, 0x20),
        (FOURTH, 0x2000),
    ] {
        assert_eq!(read(&mut bus, range + 0x20), expected, "{range:#x}");
    }
    bus.write32(PhysAddr(REGISTERS + 0x70), 1).unwrap();
    assert_eq!(
        read(&mut bus, SECOND),
        0x600,
        "the translation is off again"
    );
}

/// Each access size uses the same rule.
#[test]
fn the_cpu_writes_through_a_range() {
    let mut bus = bus();
    set_width(&mut bus, 0x400);
    bus.write8(PhysAddr(FOURTH + 0x20), 0x11).unwrap();
    bus.write8(PhysAddr(FOURTH + 0x21), 0x22).unwrap();
    bus.write16(PhysAddr(FOURTH + 0x22), 0x4433).unwrap();
    bus.write32(PhysAddr(FOURTH + 0x24), 0x8877_6655).unwrap();
    assert_eq!(read(&mut bus, START + 0x2000), 0x4433_2211);
    assert_eq!(read(&mut bus, START + 0x2004), 0x8877_6655);
    assert_eq!(bus.read8(PhysAddr(FOURTH + 0x21)), Ok(0x22));
    assert_eq!(bus.read16(PhysAddr(FOURTH + 0x22)), Ok(0x4433));
    assert_eq!(read(&mut bus, START + 0x20), 0x20, "the simple place");
}

#[test]
fn an_access_after_the_ranges_or_at_an_odd_address_is_a_fault() {
    let mut bus = bus();
    assert_eq!(read(&mut bus, END - 4), 0x1F_F9FC);
    let after = PhysAddr(END);
    assert_eq!(bus.read32(after), Err(Fault::Unmapped(after)));
    assert_eq!(bus.write32(after, 0), Err(Fault::Unmapped(after)));
    let odd = PhysAddr(SECOND + 2);
    assert_eq!(bus.read32(odd), Err(Fault::Unaligned(odd)));
}

/// We have no evidence for the parts that use these functions.
#[test]
fn a_slice_through_a_range_stays_a_fault() {
    let mut bus = bus();
    let at = PhysAddr(SECOND);
    assert_eq!(bus.memory.read::<4>(at), Err(Fault::Unmapped(at)));
    assert_eq!(bus.memory.slice(at, 4), Err(Fault::Unmapped(at)));
    assert_eq!(bus.memory.slice_mut(at, 4), Err(Fault::Unmapped(at)));
}

fn words(bytes: &[u8]) -> Vec<u32> {
    let words = bytes.as_chunks().0.iter();
    words.map(|word| u32::from_le_bytes(*word)).collect()
}

#[test]
fn many_bytes_can_continue_in_the_next_range() {
    let mut bus = bus();
    set_width(&mut bus, 0x400);
    let cases = [
        (SECOND, [0x1F_FFFC, 0x2040]),
        (THIRD, [0x1F_DFBC, 0]),
        (FOURTH, [0x1F_FFFC, 0x2040]),
    ];
    for (border, expected) in cases {
        let at = PhysAddr(border - 4);
        let bytes = bus.memory.read_range(at, 8).unwrap();
        assert_eq!(words(&bytes), expected, "{border:#x}");
        bus.memory.write_range(at, &[7; 8]).unwrap();
        for offset in expected {
            assert_eq!(read(&mut bus, START + offset), 0x0707_0707, "{border:#x}");
            bus.write32(PhysAddr(START + offset), offset).unwrap();
        }
    }
}

#[test]
fn many_bytes_after_the_last_range_are_a_fault() {
    let mut bus = bus();
    let at = PhysAddr(END - 4);
    let fault = Fault::Unmapped(at);
    assert_eq!(bus.memory.read_range(at, 8).unwrap_err(), fault);
    assert_eq!(bus.memory.write_range(at, &[7; 8]), Err(fault));
    assert_eq!(read(&mut bus, END - 4), 0x1F_F9FC, "no byte changed");
}

/// Copies four units of 4 bytes.
fn copy(bus: &mut Bus, source: u32, destination: u32) {
    let (mut channel, _) = dma_copy::new();
    let control = 0x8C00_0000 | 2 << 21 | 2 << 18 | 4;
    let registers = [source, destination, 0, control, 0xC001];
    for (offset, value) in (0..).step_by(4).zip(registers) {
        channel.write(offset, value, &mut bus.memory).unwrap();
    }
}

/// Source [6] of the page has the writes. That a read uses the same rule is `inferred`.
#[test]
fn a_dma_copy_can_use_and_cross_the_ranges() {
    let mut bus = bus();
    set_width(&mut bus, 0x400);
    copy(&mut bus, SECOND - 8, MAIN_RAM);
    let copied = bus.memory.slice(PhysAddr(MAIN_RAM), 16).unwrap();
    assert_eq!(words(copied), [0x1F_FFF8, 0x1F_FFFC, 0x2040, 0x2044]);
    // The third range ends at the same bytes as the first one.
    copy(&mut bus, MAIN_RAM + 4, FOURTH - 8);
    assert_eq!(read(&mut bus, START + 0x1F_FFF8), 0x1F_FFFC);
    assert_eq!(read(&mut bus, START + 0x1F_FFFC), 0x2040);
    assert_eq!(read(&mut bus, START + 0x2040), 0x2044);
    copy(&mut bus, MAIN_RAM, FOURTH + 0x20);
    assert_eq!(read(&mut bus, START + 0x2000), 0x1F_FFF8);
}

/// The memory gets the width from the registers, and the state has no second copy of it.
#[test]
fn a_loaded_state_has_the_width() {
    let mut old = bus();
    set_width(&mut old, 0x400);
    let mut file = StateFile::save();
    old.state(&mut file).unwrap();
    let bytes = file.into_bytes().unwrap();
    let mut new = bus();
    let mut file = StateFile::load(&bytes).unwrap();
    new.state(&mut file).unwrap();
    file.end().unwrap();
    assert_eq!(read(&mut new, SECOND), 0x2040);
}

/// The emulator does not have the sequence of the depths, so a program can get wrong depths there.
/// The state of the console does not have the warning.
#[test]
fn the_first_access_through_a_changed_range_gives_a_warning() {
    let accesses: [fn(&mut Bus); 3] = [
        |bus| bus.write32(PhysAddr(FOURTH + 4), 7).unwrap(),
        |bus| drop(bus.memory.read_range(PhysAddr(FOURTH + 4), 8).unwrap()),
        |bus| bus.memory.write_range(PhysAddr(FOURTH + 4), &[7]).unwrap(),
    ];
    for access in accesses {
        let mut bus = bus();
        read(&mut bus, THIRD);
        // A texture of the menu starts in the first range and continues in the second one.
        bus.memory.read_range(PhysAddr(SECOND - 4), 8).unwrap();
        assert_eq!(bus.warnings(), []);
        access(&mut bus);
        read(&mut bus, SECOND);
        let warnings = bus.warnings();
        assert_eq!(warnings.len(), 1);
        assert_eq!((warnings[0].value, warnings[0].count), (FOURTH + 4, 1));
        assert!(warnings[0].what.contains("depths"), "{}", warnings[0]);
    }
}

/// All new bytes are 5.
#[derive(Default)]
struct Part(Vec<Range<u64>>);

impl NewerData for Part {
    fn write_back(&mut self, area: &Range<u64>, memory: &mut Memory) -> Result<(), Fault> {
        self.0.push(area.clone());
        let size = (area.end - area.start) as usize;
        memory.slice_mut(PhysAddr(area.start as u32), size)?.fill(5);
        Ok(())
    }
}

/// The two parts have new bytes at 0x2040 and at 0x3000.
fn closed() -> (Bus, Rc<RefCell<Part>>) {
    let mut bus = bus();
    set_width(&mut bus, 0x400);
    let part = Rc::new(RefCell::new(Part::default()));
    let area = |offset| u64::from(START + offset)..u64::from(START + offset + 8);
    bus.memory.close([area(0x2040), area(0x3000)], part.clone());
    (bus, part)
}

#[test]
fn a_read_through_a_range_gets_the_newer_bytes() {
    let (mut bus, part) = closed();
    assert_eq!(read(&mut bus, SECOND + 0x40), 0x2000, "no new bytes there");
    assert_eq!(part.borrow().0, []);
    assert_eq!(read(&mut bus, SECOND), 0x0505_0505);
    assert_eq!(part.borrow().0.len(), 1, "the other area stays closed");
    let (bus, part) = closed();
    let bytes = bus.memory.read_range(PhysAddr(SECOND), 12).unwrap();
    assert_eq!(words(&bytes), [0x0505_0505, 0x0505_0505, 0x2048]);
    assert_eq!(part.borrow().0.len(), 1);
}

#[test]
fn a_write_through_a_range_comes_after_the_newer_bytes() {
    let writes: [fn(&mut Bus); 2] = [
        |bus| bus.write32(PhysAddr(SECOND), 7).unwrap(),
        |bus| {
            let bytes = 7_u32.to_le_bytes();
            bus.memory.write_range(PhysAddr(SECOND), &bytes).unwrap();
        },
    ];
    for write in writes {
        let (mut bus, part) = closed();
        write(&mut bus);
        assert_eq!(part.borrow().0.len(), 1);
        assert_eq!(read(&mut bus, START + 0x2040), 7);
        assert_eq!(read(&mut bus, START + 0x2044), 0x0505_0505);
        assert_eq!(part.borrow().0.len(), 1);
    }
}
