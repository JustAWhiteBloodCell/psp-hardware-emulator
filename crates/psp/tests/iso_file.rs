use psp::iso_file::IsoFile;
use psp_core::disc::{Disc, Region, SECTOR_SIZE, SectorError};
use std::{env, fs, fs::File, path::PathBuf};

const SECTORS: u8 = 3;

/// An invented image. Each byte of a sector has the number of the sector plus 1.
struct Image(PathBuf);

impl Image {
    fn new(name: &str, size: usize) -> Self {
        let path = env::temp_dir().join(format!("psp-iso-{name}-{}", std::process::id()));
        let bytes: Vec<u8> = (0..size).map(|at| (at / SECTOR_SIZE) as u8 + 1).collect();
        fs::write(&path, bytes).unwrap();
        Self(path)
    }

    fn open(&self) -> Result<IsoFile, String> {
        IsoFile::open(self.0.to_str().unwrap()).map_err(|error| error.to_string())
    }
}

impl Drop for Image {
    fn drop(&mut self) {
        fs::remove_file(&self.0).unwrap();
    }
}

#[test]
fn it_reads_each_sector_in_any_sequence() {
    let image = Image::new("sectors", usize::from(SECTORS) * SECTOR_SIZE);
    let mut disc = image.open().unwrap();
    assert_eq!(disc.sector_count(), 3);
    for number in [2, 0, 1, 1] {
        let mut bytes = [0; SECTOR_SIZE];
        assert_eq!(disc.read_sector(number, &mut bytes), Ok(()));
        assert_eq!(bytes, [number as u8 + 1; SECTOR_SIZE]);
    }
}

#[test]
fn a_sector_after_the_end_is_an_error() {
    let image = Image::new("end", usize::from(SECTORS) * SECTOR_SIZE);
    let mut disc = image.open().unwrap();
    for number in [3, u32::MAX] {
        let result = disc.read_sector(number, &mut [0; SECTOR_SIZE]);
        assert_eq!(result, Err(SectorError::Missing));
    }
}

#[test]
fn a_file_that_becomes_shorter_is_an_error() {
    let image = Image::new("shorter", usize::from(SECTORS) * SECTOR_SIZE);
    let mut disc = image.open().unwrap();
    File::create(&image.0).unwrap();
    let result = disc.read_sector(0, &mut [0; SECTOR_SIZE]);
    assert_eq!(result, Err(SectorError::Unreadable));
    assert_eq!(disc.reads().to_string(), "no sector");
}

#[test]
fn a_file_without_complete_sectors_is_not_an_image() {
    for size in [0, SECTOR_SIZE - 1, SECTOR_SIZE + 1] {
        let image = Image::new(&format!("size-{size}"), size);
        let error = image.open().err().unwrap();
        assert!(error.contains("2048"), "{error}");
        assert!(error.contains("psp-iso-size"), "{error}");
    }
}

#[test]
fn a_file_that_does_not_exist_is_an_error_with_its_name() {
    let error = IsoFile::open("/no/such/image").err().unwrap().to_string();
    assert!(error.starts_with("/no/such/image: "), "{error}");
}

#[cfg(unix)]
#[test]
fn it_opens_a_file_that_the_user_cannot_write() {
    use std::os::unix::fs::PermissionsExt;

    let image = Image::new("read-only", SECTOR_SIZE);
    fs::set_permissions(&image.0, fs::Permissions::from_mode(0o400)).unwrap();
    assert_eq!(image.open().unwrap().sector_count(), 1);
}

/// See docs/hardware/umd.md#region-codes
#[test]
fn a_disc_has_all_region_codes_of_a_game() {
    let image = Image::new("regions", SECTOR_SIZE);
    let regions = image.open().unwrap().regions();
    let codes: Vec<u32> = regions.iter().map(|region| region.code).collect();
    let expected = [2, 3, 4, 5, 6, 7, 8, 9, 0xA, 0xF, 0x1000_000F, 1];
    assert_eq!(codes, expected);
}

/// See docs/hardware/umd.md#region-codes
#[test]
fn the_user_can_select_the_region_codes_of_a_disc() {
    let image = Image::new("one-region", SECTOR_SIZE);
    let mut disc = image.open().unwrap();
    disc.set_region_codes(&[0x1F, 0x1000_002F]);
    let expected = [(0x1F, 1 << 31), (0x1000_002F, 1 << 31), (1, 0)];
    let expected = expected.map(|(code, flags)| Region { code, flags });
    assert_eq!(disc.regions(), expected);
}

#[test]
fn it_shows_the_ranges_that_the_guest_read() {
    let image = Image::new("reads", 200 * SECTOR_SIZE);
    let mut disc = image.open().unwrap();
    assert_eq!(disc.reads().to_string(), "no sector");
    let mut machine_disc = disc.clone();
    for number in [199, 66, 0, 63, 64, 65, 5, 64] {
        machine_disc
            .read_sector(number, &mut [0; SECTOR_SIZE])
            .unwrap();
    }
    disc.read_sector(200, &mut [0; SECTOR_SIZE]).unwrap_err();
    assert_eq!(disc.reads().to_string(), "the sectors 0, 5, 63-66, 199");
}
