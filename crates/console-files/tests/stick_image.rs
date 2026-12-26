use console_files::{stick_changes::StickChanges, stick_image::StickImage};
use psp_core::memory_stick::{Sector, Storage, StorageError};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

const SECTORS: usize = 4;

/// A folder with an invented image. The end of the test removes it.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let name = format!("psp-stick-{name}-{}", std::process::id());
        let folder = Self(env::temp_dir().join(name));
        fs::create_dir(&folder.0).unwrap();
        fs::write(folder.image(), contents()).unwrap();
        folder
    }

    fn image(&self) -> PathBuf {
        self.0.join("stick.img")
    }

    fn file(&self) -> PathBuf {
        self.0.join("stick.changes")
    }

    fn open(&self) -> StickImage {
        StickImage::open(text(&self.image())).unwrap()
    }

    fn open_changes(&self, image: &StickImage) -> Result<StickChanges, String> {
        StickChanges::open(text(&self.file()), image.clone()).map_err(|error| error.to_string())
    }

    /// Writes 7 to sector 1 and 9 to sector 3, and saves the changes.
    fn save_two_changes(&self) {
        let mut image = self.open();
        let changes = self.open_changes(&image).unwrap();
        image.write_sector(3, &[9; 512]).unwrap();
        image.write_sector(1, &[7; 512]).unwrap();
        changes.save().unwrap();
    }

    /// The error for the changes with the present image.
    fn refuse(&self) -> String {
        let image = self.open();
        let error = self.open_changes(&image).err();
        assert!(image.changes().is_empty());
        error.expect("the program must refuse the changes")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn text(path: &Path) -> &str {
    path.to_str().unwrap()
}

/// Each byte of a sector has the number of the sector plus 1.
fn contents() -> Vec<u8> {
    (0..SECTORS).flat_map(|at| [at as u8 + 1; 512]).collect()
}

fn read(image: &mut StickImage, number: u32) -> Sector {
    let mut bytes = [0; 512];
    image.read_sector(number, &mut bytes).unwrap();
    bytes
}

#[test]
fn it_reads_each_sector() {
    let folder = Folder::new("read");
    let mut image = folder.open();
    assert_eq!(image.sector_count(), 4);
    for number in [3, 0, 1] {
        assert_eq!(read(&mut image, number), [number as u8 + 1; 512]);
    }
}

#[test]
fn a_write_never_changes_the_file() {
    let folder = Folder::new("write");
    let mut image = folder.open();
    assert!(!image.is_protected());
    image.write_sector(3, &[9; 512]).unwrap();
    assert_eq!(read(&mut image, 3), [9; 512]);
    assert_eq!(read(&mut image, 2), [3; 512]);
    drop(image);
    assert_eq!(fs::read(folder.image()).unwrap(), contents());
}

#[test]
fn a_sector_after_the_end_is_an_error() {
    let folder = Folder::new("end");
    let mut image = folder.open();
    for number in [4, u32::MAX] {
        let result = image.read_sector(number, &mut [0; 512]);
        assert_eq!(result, Err(StorageError));
        assert_eq!(image.write_sector(number, &[0; 512]), Err(StorageError));
    }
    assert!(image.changes().is_empty());
}

#[test]
fn a_sector_with_its_old_contents_is_not_a_change() {
    let folder = Folder::new("equal");
    let mut image = folder.open();
    image.write_sector(1, &[2; 512]).unwrap();
    assert!(image.changes().is_empty());
    image.write_sector(1, &[7; 512]).unwrap();
    assert_eq!(image.changes().len(), 1);
    image.write_sector(1, &[2; 512]).unwrap();
    assert!(image.changes().is_empty());
}

#[test]
fn a_file_without_complete_sectors_is_not_an_image() {
    let folder = Folder::new("size");
    for size in [0, 511, 513] {
        fs::write(folder.image(), vec![0; size]).unwrap();
        let error = StickImage::open(text(&folder.image())).err().unwrap();
        let error = error.to_string();
        assert!(error.contains("stick.img"), "{error}");
        assert!(error.contains("512 bytes"), "{error}");
    }
}

/// See docs/design.md#saved-states
#[test]
fn each_change_gives_a_different_identity() {
    let folder = Folder::new("identity");
    let mut image = folder.open();
    let first = image.identity().unwrap();
    image.write_sector(3, &[9; 512]).unwrap();
    let second = image.identity().unwrap();
    image.write_sector(3, &[8; 512]).unwrap();
    let third = image.identity().unwrap();
    assert!(first != second && second != third && first != third);
    image.write_sector(3, &[4; 512]).unwrap();
    assert_eq!(image.identity().unwrap(), first);
}

#[test]
fn the_next_run_gets_the_changes() {
    let folder = Folder::new("next");
    folder.save_two_changes();
    let mut image = folder.open();
    let changes = folder.open_changes(&image).unwrap();
    let values = [0, 1, 2, 3].map(|number| read(&mut image, number)[511]);
    assert_eq!(values, [1, 7, 3, 9]);
    // A header of 40 bytes, 516 bytes for each sector and a hash of 20 bytes.
    let size = fs::metadata(folder.file()).unwrap().len();
    assert_eq!(size, 40 + 2 * 516 + 20);
    image.write_sector(1, &[2; 512]).unwrap();
    changes.save().unwrap();
    let image = folder.open();
    folder.open_changes(&image).unwrap();
    assert_eq!(image.changes().into_keys().collect::<Vec<_>>(), [3]);
}

/// The changes are a part of a file system, so the other part must be the same.
#[test]
fn changes_for_a_different_image_are_an_error() {
    let folder = Folder::new("different");
    folder.save_two_changes();
    let mut longer = contents();
    longer.extend([0; 512]);
    let change = |at: usize| {
        let mut bytes = contents();
        bytes[at] ^= 1;
        bytes
    };
    // The first sector identifies the image. The two other sectors are under a change.
    for bytes in [longer, change(0), change(512), change(2047)] {
        fs::write(folder.image(), bytes).unwrap();
        let error = folder.refuse();
        assert!(error.contains("different Memory Stick image"), "{error}");
        assert!(error.contains("stick.changes"), "{error}");
    }
}

#[test]
fn a_damaged_file_is_an_error() {
    let folder = Folder::new("damage");
    folder.save_two_changes();
    let good = fs::read(folder.file()).unwrap();
    for size in [0, 7, 40, good.len() - 1] {
        fs::write(folder.file(), &good[..size]).unwrap();
        assert!(folder.refuse().contains("damaged"), "{size} bytes");
    }
    for at in [0, 41, good.len() - 1] {
        let mut bytes = good.clone();
        bytes[at] ^= 1;
        fs::write(folder.file(), bytes).unwrap();
        assert!(folder.refuse().contains("damaged"), "byte {at}");
    }
}

/// Without this, a long run loses its changes at the end.
#[test]
fn an_absent_folder_is_an_error_at_the_start() {
    let folder = Folder::new("absent");
    let file = folder.0.join("no-folder").join("changes");
    let error = StickChanges::open(text(&file), folder.open())
        .err()
        .unwrap();
    assert!(error.to_string().contains("no-folder"), "{error}");
}

#[test]
fn the_image_counts_each_write_but_no_read() {
    let folder = Folder::new("count");
    let mut image = folder.open();
    assert_eq!(image.write_count(), 0);
    image.write_sector(1, &[7; 512]).unwrap();
    image.write_sector(1, &[8; 512]).unwrap();
    image.read_sector(1, &mut [0; 512]).unwrap();
    assert_eq!(image.write_count(), 2);
}

/// The program itself reads the sectors below the changes, and this is not a read of the guest.
#[test]
fn it_shows_only_the_reads_of_the_guest() {
    let folder = Folder::new("reads");
    folder.save_two_changes();
    let mut image = folder.open();
    let _changes = folder.open_changes(&image).unwrap();
    image.write_sector(2, &[1; 512]).unwrap();
    assert_eq!(image.reads().to_string(), "no sector");
    image.read_sector(3, &mut [0; 512]).unwrap();
    assert_eq!(image.reads().to_string(), "the sectors 3");
}
