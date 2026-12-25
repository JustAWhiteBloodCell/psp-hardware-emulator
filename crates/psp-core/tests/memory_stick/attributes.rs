//! The attribute area. See docs/hardware/memory-stick-media.md#attributes.

use crate::{
    receive, send,
    storage::Sectors,
    transfers::{command, interrupt},
    unsupported, with_storage,
};
use psp_core::memory_stick::{MemoryStick, Sector, Storage, StorageError};

const READ_LONG: u32 = 2;
const SET_LONG_COMMAND: u32 = 9;
const READ_ATTRIBUTES: u8 = 0x24;
const STOP: u8 = 0x25;

const NEEDS_PACKET: u8 = 1 << 5;
const COMPLETE: u8 = 1 << 7;
const REFUSED: u8 = COMPLETE | 1 << 0;
const DAMAGED: u8 = COMPLETE | 1 << 6;

const SYSTEM_INFORMATION: u8 = 0x10;
const PARTITION: u8 = 0x20;
const BOOT_SECTOR_16: u8 = 0x21;
const BOOT_SECTOR_32: u8 = 0x22;

/// It has the correct number of sectors, but no data.
struct Empty(u32);

impl Storage for Empty {
    fn sector_count(&self) -> u32 {
        self.0
    }

    fn read_sector(&mut self, _: u32, bytes: &mut Sector) -> Result<(), StorageError> {
        bytes.fill(0);
        Ok(())
    }
}

fn read_area(controller: &mut MemoryStick) -> Vec<u8> {
    assert_eq!(command(controller, READ_ATTRIBUTES, 64, 0), NEEDS_PACKET);
    let area = (0..64).flat_map(|_| receive(controller, READ_LONG, 512).unwrap());
    let area = area.collect();
    assert_eq!(interrupt(controller), COMPLETE);
    area
}

/// The contents of an entry. It does the checks of msstor.prx 1.50.
fn entry(area: &[u8], identifier: u8) -> Option<&[u8]> {
    assert_eq!(area[..2], [0xA5, 0xC3]);
    let count = usize::from(area[4]);
    assert!((1..=12).contains(&count));
    let entries = &area[0x10..0x10 + 12 * count];
    let (entries, _) = entries.as_chunks::<12>();
    let entry = entries.iter().find(|entry| entry[8] == identifier)?;
    let number = |at: usize| u32::from_be_bytes(entry[at..at + 4].try_into().unwrap()) as usize;
    let (address, size) = (number(0), number(4));
    assert!(address >= 0x1A0 && address + size <= 0x8000);
    Some(&area[address..address + size])
}

fn sector_count(information: &[u8]) -> u32 {
    let number = |at| u32::from(u16::from_be_bytes([information[at], information[at + 1]]));
    number(2) * number(0x2C) / 512 * number(6)
}

/// A first partition from sector 3, with a boot sector that has numbers.
fn with_partition(first: u32, fat_size: u8) -> (Sectors, Sector) {
    let mut sectors = Sectors::new(8);
    let mut main = [0; 512];
    for (at, byte) in main[0x1BE..0x1CE].iter_mut().enumerate() {
        *byte = 0xE0 | at as u8;
    }
    main[0x1C6..0x1CA].copy_from_slice(&first.to_le_bytes());
    sectors.write_sector(0, &main).unwrap();
    let mut boot = std::array::from_fn(|at| at as u8);
    boot[0x16..0x18].copy_from_slice(&[fat_size, 0]);
    sectors.write_sector(3, &boot).unwrap();
    (sectors, main)
}

#[test]
fn the_system_information_has_the_number_of_sectors() {
    // The last ones are 32 MB, 1 GB, 4 GB and the largest size.
    let sizes = [
        0,
        8,
        1000,
        0xFFFF,
        0x1_0000,
        0x20_0000,
        0x80_0000,
        0x7FFF_8000,
    ];
    for count in sizes {
        let area = read_area(&mut with_storage(Empty(count)));
        let information = entry(&area, SYSTEM_INFORMATION).unwrap();
        assert_eq!(information.len(), 0x60);
        assert_eq!(sector_count(information), count);
        // The class, the subclass and the type of the device.
        let checked = [0, 0x2E, 0x38].map(|at| information[at]);
        assert_eq!(checked, [2, 0, 0]);
    }
}

/// See docs/hardware/memory-stick-media.md#magicgate
#[test]
fn the_stick_has_no_identity() {
    let area = read_area(&mut with_storage(Sectors::new(8)));
    let information = entry(&area, SYSTEM_INFORMATION).unwrap();
    assert_eq!(information[0x14..0x18], [0; 4]);
    assert_eq!(information[0x40..0x50], [0; 16]);
}

#[test]
fn a_size_that_the_attributes_cannot_show_is_a_fault() {
    for count in [0x1_0001, u32::MAX] {
        let mut controller = with_storage(Empty(count));
        let data = [READ_ATTRIBUTES, 0, 1, 0, 0, 0, 0];
        let fault = unsupported("a stick with the number of sectors", count);
        let result = send(&mut controller, SET_LONG_COMMAND, &data);
        assert_eq!(result, Err(fault), "{count:#x}");
    }
}

#[test]
fn the_attributes_have_the_first_partition() {
    for (fat_size, size, present, absent) in [
        (1, 0x40, BOOT_SECTOR_16, BOOT_SECTOR_32),
        (0, 0x60, BOOT_SECTOR_32, BOOT_SECTOR_16),
    ] {
        let (sectors, main) = with_partition(3, fat_size);
        let area = read_area(&mut with_storage(sectors.clone()));
        assert_eq!(entry(&area, PARTITION), Some(&main[0x1BE..0x1CE]));
        assert_eq!(entry(&area, present), Some(&sectors.sector(3)[..size]));
        assert_eq!(entry(&area, absent), None);
    }
}

/// msstor.prx refuses a stick without a boot sector entry.
#[test]
fn a_partition_outside_the_stick_gives_an_empty_boot_sector() {
    for first in [8, u32::MAX] {
        let (sectors, _) = with_partition(first, 1);
        let area = read_area(&mut with_storage(sectors));
        assert_eq!(entry(&area, BOOT_SECTOR_32), Some(&[0; 0x60][..]));
    }
}

#[test]
fn the_attributes_show_a_new_partition() {
    let (sectors, _) = with_partition(3, 1);
    let mut controller = with_storage(sectors.clone());
    let old = read_area(&mut controller);
    let mut writer = sectors.clone();
    writer.write_sector(0, &[0x77; 512]).unwrap();
    let new = read_area(&mut controller);
    assert_ne!(entry(&old, PARTITION), entry(&new, PARTITION));
    assert_eq!(entry(&new, PARTITION), Some(&[0x77; 16][..]));
}

#[test]
fn the_stick_refuses_attributes_after_the_end_of_the_area() {
    let mut controller = with_storage(Sectors::new(8));
    for (first, count) in [(64, 1), (63, 2), (u32::MAX, 1)] {
        let actual = command(&mut controller, READ_ATTRIBUTES, count, first);
        assert_eq!(actual, REFUSED, "{first} {count}");
    }
    let last = command(&mut controller, READ_ATTRIBUTES, 1, 63);
    assert_eq!(last, NEEDS_PACKET);
    assert_eq!(receive(&mut controller, READ_LONG, 512), Ok(vec![0; 512]));
}

#[test]
fn stop_ends_a_read_of_attributes() {
    let mut controller = with_storage(Sectors::new(8));
    command(&mut controller, READ_ATTRIBUTES, 2, 0);
    assert_eq!(command(&mut controller, STOP, 0, 0), COMPLETE);
    let fault = unsupported("a data packet without a command", READ_LONG);
    assert_eq!(receive(&mut controller, READ_LONG, 512), Err(fault));
}

#[test]
fn a_partition_that_the_host_cannot_read_gives_an_error() {
    for damaged in [0, 3] {
        let (mut sectors, _) = with_partition(3, 1);
        sectors.damaged = Some(damaged);
        let mut controller = with_storage(sectors);
        let actual = command(&mut controller, READ_ATTRIBUTES, 1, 0);
        assert_eq!(actual, DAMAGED, "{damaged}");
    }
}
