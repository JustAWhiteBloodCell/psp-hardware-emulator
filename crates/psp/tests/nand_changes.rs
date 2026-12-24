use psp::nand_changes::NandChanges;
use psp_core::nand::{ChangedPage, PAGE_SIZE};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

/// A folder with an invented image. The end of the test removes it.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let name = format!("psp-changes-{name}-{}", std::process::id());
        let folder = Self(env::temp_dir().join(name));
        fs::create_dir(&folder.0).unwrap();
        fs::write(folder.image(), "an image").unwrap();
        folder
    }

    fn image(&self) -> PathBuf {
        self.0.join("nand.bin")
    }

    fn file(&self) -> PathBuf {
        self.0.join("changes")
    }

    fn open(&self) -> Result<NandChanges, String> {
        open(&self.file(), &self.image())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn open(file: &Path, image: &Path) -> Result<NandChanges, String> {
    let paths = [file, image].map(|path| path.to_str().unwrap());
    NandChanges::open(paths[0], paths[1]).map_err(|error| error.to_string())
}

fn pages() -> Vec<ChangedPage> {
    let page = |number, byte| ChangedPage::new(number, [byte; PAGE_SIZE]).unwrap();
    vec![page(3, 0x5A), page(0xFFFF, 0xFF)]
}

#[test]
fn the_next_run_gets_the_pages() {
    let folder = Folder::new("next");
    let changes = folder.open().unwrap();
    assert_eq!(changes.pages(), [], "there is no file");
    changes.save(&pages()).unwrap();
    assert_eq!(folder.open().unwrap().pages(), pages());
    // A header of 36 bytes, 532 bytes for each page and a hash of 20 bytes.
    let size = fs::metadata(folder.file()).unwrap().len();
    assert_eq!(size, 36 + 2 * 532 + 20);
    changes.save(&[]).unwrap();
    assert_eq!(folder.open().unwrap().pages(), []);
}

#[test]
fn a_file_for_a_different_image_is_an_error() {
    let folder = Folder::new("image");
    folder.open().unwrap().save(&pages()).unwrap();
    fs::write(folder.image(), "a different image").unwrap();
    let error = folder.open().err().unwrap();
    assert!(error.contains("different NAND image"), "{error}");
    assert!(error.contains("changes"), "{error}");
}

#[test]
fn a_damaged_file_is_an_error() {
    let folder = Folder::new("damage");
    folder.open().unwrap().save(&pages()).unwrap();
    let good = fs::read(folder.file()).unwrap();
    let examine = |bytes: &[u8], name: &str| {
        fs::write(folder.file(), bytes).unwrap();
        let error = folder.open().err();
        assert!(error.is_some_and(|text| text.contains("damaged")), "{name}");
    };
    for size in [0, 7, 36, good.len() - 1] {
        examine(&good[..size], "a short file");
    }
    examine(&[&good[..], &[0]].concat(), "a long file");
    for at in [0, 40, 600, good.len() - 1] {
        let mut bytes = good.clone();
        bytes[at] ^= 1;
        examine(&bytes, "a different byte");
    }
}

#[test]
fn a_failure_of_the_write_keeps_the_old_file() {
    let folder = Folder::new("failure");
    let changes = folder.open().unwrap();
    changes.save(&pages()).unwrap();
    // The program cannot write its new file, because a folder has this name.
    fs::create_dir(folder.0.join("changes.new")).unwrap();
    let error = changes.save(&[]).unwrap_err().to_string();
    assert!(error.contains("changes.new"), "{error}");
    assert_eq!(folder.open().unwrap().pages(), pages());
}

/// Without this, a long run loses its changes at the end.
#[test]
fn an_absent_folder_is_an_error_at_the_start() {
    let folder = Folder::new("absent");
    let file = folder.0.join("no-folder").join("changes");
    let error = open(&file, &folder.image()).err().unwrap();
    assert!(error.contains("no-folder"), "{error}");
}
