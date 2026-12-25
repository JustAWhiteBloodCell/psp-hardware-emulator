//! One folder with all files of a console. See docs/playing.md#files-of-a-console

use std::{error::Error, path::Path};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub struct ConsoleFolder {
    files: [String; 3],
    options: Vec<String>,
}

impl ConsoleFolder {
    /// `place` is the folder of this repo, which has the boot ROM and the keys.
    pub fn open(place: &Path, folder: &str) -> Result<Self> {
        let folder = Path::new(folder);
        existing(folder)?;
        let files = [
            existing(&place.join("bootrom/build/bootrom.bin"))?,
            existing(&folder.join("nand.bin"))?,
            existing(&place.join("firmware/keys.txt"))?,
        ];
        let mut options = vec!["--window".to_owned(), "--add-closed-time".to_owned()];
        let mut add = |option: &str, file: String| options.extend([option.to_owned(), file]);
        for (option, name) in [
            ("--nand-changes", "nand.changes"),
            ("--syscon-state", "syscon"),
            ("--menu-state", "menu.state"),
        ] {
            add(option, text(&folder.join(name))?);
        }
        let [image, changes] = ["stick.img", "stick.changes"].map(|name| folder.join(name));
        // Changes without their image are an error, because the data of the user is in them.
        if image.exists() || changes.exists() {
            add("--memory-stick", existing(&image)?);
            add("--memory-stick-changes", text(&changes)?);
        }
        Ok(Self { files, options })
    }

    /// The boot ROM, the NAND and the keys.
    pub fn files(&self) -> &[String; 3] {
        &self.files
    }

    /// The options of `--boot` for a player.
    pub fn options(&self) -> &[String] {
        &self.options
    }
}

/// The page tells how to make each file.
fn existing(path: &Path) -> Result<String> {
    if path.exists() {
        text(path)
    } else {
        Err(format!("{} does not exist. See docs/playing.md", path.display()).into())
    }
}

fn text(path: &Path) -> Result<String> {
    let text = path.to_str().map(str::to_owned);
    text.ok_or_else(|| format!("{} is not UTF-8 text", path.display()).into())
}
