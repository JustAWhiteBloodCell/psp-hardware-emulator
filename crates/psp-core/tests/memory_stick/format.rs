//! The command FORMAT. See docs/hardware/memory-stick-media.md#format.

use crate::{
    GET_INTERRUPT, receive, send, storage::Sectors, transfers::command, unsupported, with_storage,
};

const FORMAT: u8 = 0x10;
const SET_LONG_COMMAND: u32 = 9;
const REFUSED: u8 = 1 << 0;
const ERROR: u8 = 1 << 6;
const COMPLETE: u8 = 1 << 7;

/// The partition starts here.
const START: usize = 4;
const OLD: u8 = 0x5A;

/// The numbers of a boot sector. The FAT starts after one reserved sector, or after two if the
/// volume has an information sector.
struct Volume {
    reserved: usize,
    fat_sectors: usize,
    root_entries: usize,
    clusters: usize,
    root_cluster: u32,
}

const FAT12: Volume = Volume {
    reserved: 1,
    fat_sectors: 2,
    root_entries: 32,
    clusters: 4085,
    root_cluster: 0,
};
const FAT16: Volume = Volume {
    clusters: 4086,
    ..FAT12
};
const FAT32: Volume = Volume {
    reserved: 2,
    root_entries: 0,
    clusters: 200,
    root_cluster: 130,
    ..FAT12
};

impl Volume {
    fn root(&self) -> usize {
        START + self.reserved + 2 * self.fat_sectors
    }

    /// The first data cluster has the number 2.
    fn data(&self) -> usize {
        self.root() + self.root_entries * 32 / 512
    }

    fn is_fat32(&self) -> bool {
        self.root_entries == 0
    }

    /// Each sector after the boot sector is full of old data.
    fn stick(&self) -> Sectors {
        let end = self.data() + self.clusters;
        let sectors = Sectors::filled(end, OLD);
        sectors.set(0, 0x1BE + 8, &(START as u32).to_le_bytes());
        sectors.set(START, 0, &[0xEB, 0x3C, 0x90]);
        let short = |number: usize| (number as u16).to_le_bytes();
        let long = |number: usize| (number as u32).to_le_bytes();
        let short_fat = if self.is_fat32() { 0 } else { self.fat_sectors };
        sectors.set(START, 11, &[0, 2, 1]);
        sectors.set(START, 14, &short(self.reserved));
        sectors.set(START, 16, &[2]);
        sectors.set(START, 17, &short(self.root_entries));
        sectors.set(START, 19, &short(0));
        sectors.set(START, 21, &[0xF8]);
        sectors.set(START, 22, &short(short_fat));
        sectors.set(START, 32, &long(end - START));
        sectors.set(START, 510, &[0x55, 0xAA]);
        if self.is_fat32() {
            sectors.set(START, 36, &long(self.fat_sectors));
            sectors.set(START, 44, &self.root_cluster.to_le_bytes());
            sectors.set(START, 48, &short(1));
            sectors.set(START + 1, 484, b"rrAa");
        }
        sectors
    }
}

fn format(sectors: &Sectors) -> u8 {
    command(&mut with_storage(sectors.clone()), FORMAT, 0, 0)
}

fn starts_with(bytes: &[u8]) -> [u8; 512] {
    let mut sector = [0; 512];
    sector[..bytes.len()].copy_from_slice(bytes);
    sector
}

#[test]
fn a_format_empties_the_fats_and_the_root_folder() {
    for (volume, first) in [
        (FAT12, &[0xF8, 0xFF, 0xFF][..]),
        (FAT16, &[0xF8, 0xFF, 0xFF, 0xFF]),
    ] {
        let sectors = volume.stick();
        assert_eq!(format(&sectors), COMPLETE);
        for fat in [START + 1, START + 3] {
            assert_eq!(sectors.sector(fat), starts_with(first));
            assert_eq!(sectors.sector(fat + 1), [0; 512]);
        }
        for number in volume.root()..volume.data() {
            assert_eq!(sectors.sector(number), [0; 512], "{number}");
        }
    }
}

#[test]
fn a_format_keeps_the_partition_the_boot_sector_and_the_old_data() {
    for volume in [FAT12, FAT16] {
        let (sectors, old) = (volume.stick(), volume.stick());
        format(&sectors);
        for number in (0..=START).chain([volume.data(), volume.data() + volume.clusters - 1]) {
            assert_eq!(sectors.sector(number), old.sector(number), "{number}");
        }
    }
}

/// The root folder of FAT32 is a cluster, and its entry in the FAT ends the chain.
#[test]
fn a_format_of_fat32_keeps_one_cluster_for_the_root_folder() {
    let sectors = FAT32.stick();
    assert_eq!(format(&sectors), COMPLETE);
    let first = [0xF8, 0xFF, 0xFF, 0x0F, 0xFF, 0xFF, 0xFF, 0x0F];
    let mut second = [0; 512];
    second[(130 - 128) * 4..][..4].copy_from_slice(&[0xFF, 0xFF, 0xFF, 0x0F]);
    for fat in [START + 2, START + 4] {
        assert_eq!(sectors.sector(fat), starts_with(&first));
        assert_eq!(sectors.sector(fat + 1), second);
    }
    let root = FAT32.data() + 130 - 2;
    assert_eq!(sectors.sector(root - 1), [OLD; 512]);
    assert_eq!(sectors.sector(root), [0; 512]);
    assert_eq!(sectors.sector(root + 1), [OLD; 512]);
}

/// The two numbers are the free clusters and the next free one. The old ones are incorrect now.
#[test]
fn a_format_of_fat32_removes_the_numbers_of_free_clusters() {
    let (sectors, mut expected) = (FAT32.stick(), FAT32.stick().sector(START + 1));
    format(&sectors);
    expected[488..496].fill(0xFF);
    assert_eq!(sectors.sector(START + 1), expected);
}

#[test]
fn a_protected_stick_refuses_a_format() {
    let mut sectors = FAT16.stick();
    sectors.is_protected = true;
    assert_eq!(format(&sectors), COMPLETE | ERROR | REFUSED);
    assert_eq!(sectors.sector(START + 1), [OLD; 512]);
}

#[test]
fn a_format_tells_about_a_sector_that_the_host_cannot_use() {
    for damaged in [0, START, START + 1, FAT16.root()] {
        let mut sectors = FAT16.stick();
        sectors.damaged = Some(damaged as u32);
        assert_eq!(format(&sectors), COMPLETE | ERROR, "{damaged}");
    }
}

fn fault_of(sectors: Sectors, count: u8) -> psp_core::fault::Fault {
    let mut controller = with_storage(sectors);
    let result = send(
        &mut controller,
        SET_LONG_COMMAND,
        &[FORMAT, 0, count, 0, 0, 0, 0],
    );
    result.unwrap_err()
}

/// We do not know which volume a real stick makes then.
#[test]
fn a_format_without_a_known_volume_is_a_fault() {
    let fault = unsupported("a format of a stick with no FAT volume in the partition", 0);
    let changes: [(usize, usize, &[u8]); 12] = [
        (0, 0x1BE + 8, &[0xFF; 4]),
        (0, 0x1BE + 8, &[0; 4]),
        (START, 0, &[0]),
        (START, 510, &[0]),
        (START, 11, &[0, 4]),
        (START, 13, &[0]),
        (START, 14, &[0, 0]),
        (START, 16, &[0]),
        (START, 16, &[3]),
        (START, 22, &[0xFF, 0xFF]),
        (START, 32, &[0xFF; 4]),
        (START, 32, &[2, 0, 0, 0]),
    ];
    for (sector, at, bytes) in changes {
        let sectors = FAT16.stick();
        sectors.set(sector, at, bytes);
        assert_eq!(fault_of(sectors, 0), fault, "{sector} {at} {bytes:?}");
    }
    for root in [0_u32, 1, 202, u32::MAX] {
        let sectors = FAT32.stick();
        sectors.set(START, 44, &root.to_le_bytes());
        assert_eq!(fault_of(sectors, 0), fault, "{root}");
    }
}

#[test]
fn a_format_with_a_data_count_is_a_fault() {
    let fault = unsupported("a format with the data count", 1);
    assert_eq!(fault_of(FAT16.stick(), 1), fault);
}

#[test]
fn the_stick_accepts_a_command_after_a_format() {
    let mut controller = with_storage(FAT16.stick());
    command(&mut controller, FORMAT, 0, 0);
    assert_eq!(command(&mut controller, 0x20, 1, 0), 1 << 5);
    let bytes = receive(&mut controller, GET_INTERRUPT, 1).unwrap();
    assert_eq!(bytes[0], 1 << 5);
}
