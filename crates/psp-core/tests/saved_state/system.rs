//! The system registers, the Memory Stick controller and KIRK.

use crate::device::{check, load, save, write};
use psp_core::{
    address::PhysAddr,
    debug_chip::DebugChip,
    device::{Device, Narrow},
    kirk::{Kirk, keys::Keys},
    memory::Memory,
    memory_stick::{MemoryStick, Sector, Stick, Storage, StorageError},
    processor::Processor,
    system_registers::SystemRegisters,
};

fn registers() -> SystemRegisters {
    SystemRegisters::new(0x14)
}

#[test]
fn the_system_registers_keep_their_values() {
    let mut registers = registers();
    let clocks = [
        (0x50, 1),
        (0x54, 1),
        (0x58, 2),
        (0x5C, 3),
        (0x60, 4),
        (0x64, 5),
    ];
    let other = [
        (0x3C, 1),
        (0x40, 9),
        (0x70, 4),
        (0x74, 1),
        (0x78, 2),
        (0x7C, 3),
        (0x68, 2),
    ];
    write(&mut registers, &clocks);
    write(&mut registers, &other);
    write(&mut registers, &[(0x48, 1)]);
    assert_eq!(registers.warnings().len(), 2);
    check(0x100, self::registers, registers);
}

#[test]
fn the_system_registers_keep_the_connection_of_the_memory_stick() {
    let mut registers = registers();
    registers.insert_memory_stick();
    let mut loaded = load(self::registers(), &save(&mut registers)).unwrap();
    assert_eq!(loaded.read(0x80), Ok(0x0300));
    assert_eq!(loaded.interrupts(), 1 << 60);
    check(0x100, self::registers, registers);
}

/// The machine does these requests at the next step.
#[test]
fn a_request_between_the_cpus_waits() {
    let mut registers = registers();
    write(&mut registers, &[(0x44, 1), (0x4C, 1 << 1)]);
    let mut loaded = load(self::registers(), &save(&mut registers)).unwrap();
    assert!(loaded.take_cpu_reset());
    assert!(loaded.link.take_interrupt(Processor::MediaEngine));
    assert!(!loaded.link.take_interrupt(Processor::Main));

    let mut registers = self::registers();
    registers
        .write_from(Processor::MediaEngine, 0x44, 1)
        .unwrap();
    let mut loaded = load(self::registers(), &save(&mut registers)).unwrap();
    assert!(!loaded.take_cpu_reset());
    assert!(loaded.link.take_interrupt(Processor::Main));
}

#[test]
fn the_memory_stick_controller_keeps_its_registers() {
    let mut stick = MemoryStick::default();
    let memory = &mut Memory::local_ram();
    for (offset, value) in [(0x04, 0x0204), (0x3C, 0x2005), (0x30, 0x4004)] {
        let result = stick.write_narrow(offset, Narrow::Bits16, value, memory);
        assert_eq!(result, Some(Ok(())));
    }
    assert_ne!(stick.interrupts(), 0);
    check(0x44, MemoryStick::default, stick);
}

#[test]
fn a_memory_stick_packet_continues_after_a_load() {
    let mut stick = MemoryStick::default();
    let memory = &mut Memory::local_ram();
    let result = stick.write_narrow(0x30, Narrow::Bits16, 0x8009, memory);
    assert_eq!(result, Some(Ok(())));
    stick.write(0x34, 0x0403_0201, memory).unwrap();
    let mut loaded = load(MemoryStick::default(), &save(&mut stick)).unwrap();
    for _ in 0..3 {
        let status = loaded.read_narrow(0x38, Narrow::Bits16);
        assert_eq!(status, Some(Ok(0x4020)));
        loaded.write(0x34, 0, memory).unwrap();
    }
    let status = loaded.read_narrow(0x38, Narrow::Bits16);
    assert_eq!(status, Some(Ok(0x1120)));
    check(0x44, MemoryStick::default, stick);
}

/// Each byte of a sector is its number and the value.
struct Sectors {
    count: u32,
    value: u8,
}

impl Storage for Sectors {
    fn sector_count(&self) -> u32 {
        self.count
    }

    fn read_sector(&mut self, number: u32, bytes: &mut Sector) -> Result<(), StorageError> {
        bytes.fill(number as u8 + self.value);
        Ok(())
    }

    fn is_protected(&self) -> bool {
        false
    }

    fn write_sector(&mut self, number: u32, _: &Sector) -> Result<(), StorageError> {
        assert!(number < self.count);
        Ok(())
    }
}

fn with_sectors(count: u32, value: u8) -> MemoryStick {
    let mut controller = MemoryStick::default();
    controller.insert(Stick::new(Box::new(Sectors { count, value })));
    controller.switch_on();
    controller
}

fn with_stick() -> MemoryStick {
    with_sectors(8, 1)
}

/// Sends packets of not more than eight bytes.
fn send_packets(controller: &mut MemoryStick, packets: &[(u32, u64)]) {
    let memory = &mut Memory::local_ram();
    for &(packet, data) in packets {
        let result = controller.write_narrow(0x30, Narrow::Bits16, packet, memory);
        assert_eq!(result, Some(Ok(())));
        controller.write(0x34, data as u32, memory).unwrap();
        controller.write(0x34, (data >> 32) as u32, memory).unwrap();
    }
}

#[test]
fn a_memory_stick_keeps_its_registers_and_the_data_of_a_packet() {
    let mut controller = with_stick();
    let memory = &mut Memory::local_ram();
    let serial = controller.write_narrow(0x3C, Narrow::Bits16, 0x6017, memory);
    assert_eq!(serial, Some(Ok(())));
    // The stick then has parallel mode, a data count and an address.
    let packets = [(0x8004, 0x0810_0810), (0xB008, 0x0706_0504_0302_0100)];
    send_packets(&mut controller, &packets);
    let parallel = controller.write_narrow(0x3C, Narrow::Bits16, 0x2007, memory);
    assert_eq!(parallel, Some(Ok(())));
    let packet = controller.write_narrow(0x30, Narrow::Bits16, 0x4008, memory);
    assert_eq!(packet, Some(Ok(())));
    assert_eq!(controller.read(0x34), Ok(0x0302_0100));
    let mut loaded = load(with_stick(), &save(&mut controller)).unwrap();
    assert_eq!(loaded.read(0x34), Ok(0x0706_0504));
    check(0x44, with_stick, controller);
}

#[test]
fn a_memory_stick_keeps_its_power() {
    let status = |controller: &mut MemoryStick| {
        let memory = &mut Memory::local_ram();
        for (at, value) in [(0x3C, 0x6017), (0x30, 0x7001)] {
            let result = controller.write_narrow(at, Narrow::Bits16, value, memory);
            assert_eq!(result, Some(Ok(())));
        }
        controller.read_narrow(0x38, Narrow::Bits16)
    };
    let mut loaded = load(with_stick(), &save(&mut with_stick())).unwrap();
    assert_eq!(status(&mut loaded), Some(Ok(0x6020)));
    let mut without_power = with_stick();
    without_power.switch_off();
    let mut loaded = load(with_stick(), &save(&mut without_power)).unwrap();
    assert_eq!(status(&mut loaded), Some(Ok(0x1120)));
}

fn read_words(controller: &mut MemoryStick, packet: u32) -> Vec<u32> {
    let memory = &mut Memory::local_ram();
    let result = controller.write_narrow(0x30, Narrow::Bits16, packet, memory);
    assert_eq!(result, Some(Ok(())));
    (0..(packet & 0x3FF).div_ceil(8) * 2)
        .map(|_| controller.read(0x34).unwrap())
        .collect()
}

#[test]
fn a_read_of_sectors_continues_after_a_load() {
    let mut controller = with_stick();
    let memory = &mut Memory::local_ram();
    let serial = controller.write_narrow(0x3C, Narrow::Bits16, 0x6017, memory);
    assert_eq!(serial, Some(Ok(())));
    // Reads three sectors from sector 4.
    send_packets(&mut controller, &[(0x9007, 0x0004_0000_0003_0020)]);
    assert_eq!(read_words(&mut controller, 0x2200)[127], 0x0505_0505);
    let mut loaded = load(with_stick(), &save(&mut controller)).unwrap();
    assert_eq!(read_words(&mut loaded, 0x7001)[0], 0x20);
    assert_eq!(read_words(&mut loaded, 0x2200)[127], 0x0606_0606);
    assert_eq!(read_words(&mut loaded, 0x2200)[127], 0x0707_0707);
    assert_eq!(read_words(&mut loaded, 0x7001)[0], 0x80);
    check(0x44, with_stick, controller);
}

#[test]
fn a_write_without_a_count_continues_after_a_load() {
    let new = || with_sectors(0x1_0001, 1);
    let mut controller = new();
    send_packets(&mut controller, &[(0x9007, 0x21)]);
    let mut loaded = load(new(), &save(&mut controller)).unwrap();
    let memory = &mut Memory::local_ram();
    let packet = loaded.write_narrow(0x30, Narrow::Bits16, 0xD200, memory);
    assert_eq!(packet, Some(Ok(())));
    (0..128).for_each(|_| loaded.write(0x34, 0, memory).unwrap());
    assert_eq!(read_words(&mut loaded, 0x7001)[0], 0x20);
    check(0x44, new, controller);
}

#[test]
fn a_stick_sleeps_after_a_load() {
    let mut controller = with_stick();
    // Sleep, and then select status 0.
    let packets = [(0x9007, 0x11), (0x8004, 0x0102)];
    send_packets(&mut controller, &packets);
    let mut loaded = load(with_stick(), &save(&mut controller)).unwrap();
    assert_eq!(read_words(&mut loaded, 0x4001)[0], 0b10);
    check(0x44, with_stick, controller);
}

#[test]
fn a_read_of_attributes_continues_after_a_load() {
    let mut controller = with_stick();
    let memory = &mut Memory::local_ram();
    let serial = controller.write_narrow(0x3C, Narrow::Bits16, 0x6017, memory);
    assert_eq!(serial, Some(Ok(())));
    // Reads two sectors from sector 0 of the attribute area.
    send_packets(&mut controller, &[(0x9007, 0x0000_0000_0002_0024)]);
    let mut loaded = load(with_stick(), &save(&mut controller)).unwrap();
    for _ in 0..2 {
        assert_eq!(read_words(&mut loaded, 0x7001)[0], 0x20);
        let words = read_words(&mut loaded, 0x2200);
        assert_eq!(words, read_words(&mut controller, 0x2200));
        assert_ne!(words, [0; 128]);
    }
    assert_eq!(read_words(&mut loaded, 0x7001)[0], 0x80);
    check(0x44, with_stick, controller);
}

#[test]
fn a_write_of_sectors_continues_after_a_load() {
    let mut controller = with_stick();
    let memory = &mut Memory::local_ram();
    let serial = controller.write_narrow(0x3C, Narrow::Bits16, 0x6017, memory);
    assert_eq!(serial, Some(Ok(())));
    // Writes one sector to sector 7.
    send_packets(&mut controller, &[(0x9007, 0x0007_0000_0001_0021)]);
    controller.write(0x40, 0x0001_2000, memory).unwrap();
    let packet = controller.write_narrow(0x30, Narrow::Bits16, 0xD200, memory);
    assert_eq!(packet, Some(Ok(())));
    let mut loaded = load(with_stick(), &save(&mut controller)).unwrap();
    assert_eq!(loaded.dma_requests(), 1 << 1);
    for _ in 0..128 {
        loaded.write(0x34, 0, memory).unwrap();
    }
    assert_eq!(read_words(&mut loaded, 0x7001)[0], 0x80);
    check(0x44, with_stick, controller);
}

/// The program waits between two steps that need the same value.
fn with_program() -> MemoryStick {
    let mut controller = with_stick();
    let memory = &mut Memory::local_ram();
    let mut write = |offset, value| {
        let result = controller.write_narrow(offset, Narrow::Bits16, value, memory);
        assert_eq!(result, Some(Ok(())), "{offset:#x}");
    };
    write(0x3C, 0x6017);
    write(0x04, 0x025C);
    let select = [0x2C21, 0x8004, 0x1008, 0x1001];
    let receive_mode = [0x24A2, 0x7001];
    let write_mode_from_port_a = [0x2721, 0xB401];
    let compare_mode = [0x41B4, 0x8900, 0x8000, 0x00FF];
    let read_through_port_b = [0x27A2, 0x4408];
    let stop_if_different = [0xA182, 0xA282, 0x0005];
    let compare_again = [0x8800, 0x8000, 0x00FF, 0xA182, 0x0001, 0x0002];
    let program = [
        &select[..],
        &receive_mode,
        &write_mode_from_port_a,
        &compare_mode,
        &read_through_port_b,
        &stop_if_different,
        &compare_again,
    ];
    for word in program.concat() {
        write(0x20, word);
    }
    for (offset, value) in [(0x02, 0), (0x10, 7), (0x12, 8), (0x14, 9), (0x00, 0xE1)] {
        write(offset, value);
    }
    controller
}

#[test]
fn a_program_of_the_memory_stick_continues_after_a_load() {
    let memory = &mut Memory::local_ram();
    let waits_for_port_a = save(&mut with_program());
    let mut controller = load(with_stick(), &waits_for_port_a).unwrap();
    check(0x44, with_stick, with_program());
    let result = controller.write_narrow(0x24, Narrow::Bits8, 0x80, memory);
    assert_eq!(result, Some(Ok(())));
    assert_eq!(controller.read(0x28), Ok(0x80));
    let waits_for_port_b = save(&mut controller);
    let mut loaded = load(with_stick(), &waits_for_port_b).unwrap();
    assert_eq!(loaded.read(0x28), Ok(0));
    assert_eq!(loaded.read_narrow(0x08, Narrow::Bits16), Some(Ok(0x41)));
    assert_eq!(loaded.read_narrow(0x00, Narrow::Bits16), Some(Ok(0xE4)));
    assert_ne!(loaded.interrupts(), 0);
    check(0x44, with_stick, controller);
}

#[test]
fn a_load_needs_the_same_memory_stick() {
    let with = save(&mut with_stick());
    assert!(load(MemoryStick::default(), &with).is_err());
    let without = save(&mut MemoryStick::default());
    assert!(load(with_stick(), &without).is_err());
    assert!(load(with_sectors(8, 1), &with).is_ok());
    assert!(load(with_sectors(9, 1), &with).is_err());
    assert!(load(with_sectors(8, 2), &with).is_err());
}

/// A storage that also identifies the changes to its other sectors.
struct Changed(Sectors, u8);

impl Storage for Changed {
    fn sector_count(&self) -> u32 {
        self.0.sector_count()
    }

    fn read_sector(&mut self, number: u32, bytes: &mut Sector) -> Result<(), StorageError> {
        self.0.read_sector(number, bytes)
    }

    fn identity(&mut self) -> Result<[u8; 20], StorageError> {
        Ok([self.1; 20])
    }
}

#[test]
fn a_storage_can_identify_its_changes() {
    let with_identity = |identity| {
        let mut controller = MemoryStick::default();
        let sectors = Sectors { count: 8, value: 1 };
        controller.insert(Stick::new(Box::new(Changed(sectors, identity))));
        controller
    };
    let saved = save(&mut with_identity(5));
    assert!(load(with_identity(5), &saved).is_ok());
    assert!(load(with_identity(6), &saved).is_err());
}

/// An invented key.
const KEY: u128 = 0x0123_4567_89AB_CDEF_1122_3344_5566_7788;

fn kirk() -> Kirk {
    let keys = Keys::parse(&format!("kirk1 = {KEY:032x}\nkirk7-21 = {KEY:032x}")).unwrap();
    Kirk::new(keys, [7; 32])
}

/// The command refuses a certificate, because there is no key for it.
#[test]
fn kirk_keeps_its_result_and_no_keys() {
    let mut kirk = kirk();
    let command = [(0x10, 18), (0x2C, 0x1000), (0x30, 0x2000), (0x0C, 1)];
    write(&mut kirk, &[(0x20, 1)]);
    write(&mut kirk, &command);
    assert_ne!(kirk.interrupts(), 0);
    assert_eq!(kirk.warnings().len(), 1);
    let bytes = save(&mut kirk);
    assert!(!bytes.windows(16).any(|window| window == KEY.to_be_bytes()));
    check(0x34, self::kirk, kirk);
}

#[test]
fn the_chip_of_the_debug_units_keeps_its_warning() {
    let mut chip = DebugChip::default();
    assert_eq!(chip.read_narrow(0, Narrow::Bits16), Some(Ok(0)));
    assert_eq!(chip.warnings().len(), 1);
    check(4, DebugChip::default, chip);
}

/// Command 15 makes the seed, and command 14 makes the next number.
#[test]
fn kirk_continues_its_random_numbers() {
    let number = |kirk: &mut Kirk| {
        let mut memory = Memory::local_ram();
        for (offset, value) in [(0x10, 14), (0x2C, 0x1000), (0x30, 0x2000), (0x0C, 1)] {
            kirk.write(offset, value, &mut memory).unwrap();
        }
        kirk.write(0x28, 1, &mut memory).unwrap();
        memory.slice(PhysAddr(0x2000), 20).unwrap().to_vec()
    };
    let mut kirk = kirk();
    write(
        &mut kirk,
        &[
            (0x10, 15),
            (0x2C, 0x1000),
            (0x30, 0x1000),
            (0x0C, 1),
            (0x28, 1),
        ],
    );
    let mut loaded = load(self::kirk(), &save(&mut kirk)).unwrap();
    let next = number(&mut loaded);
    assert_ne!(next, [0; 20]);
    assert_eq!(next, number(&mut kirk));
    assert_ne!(next, number(&mut loaded));
    check(0x34, self::kirk, kirk);
}
