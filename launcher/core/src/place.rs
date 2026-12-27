//! The folders of the project and the programs in it. See docs/launcher.md#decisions

use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const SETUP: &str = "tools/start.py";

#[derive(Clone)]
pub struct Place(PathBuf);

impl Place {
    /// `file` is in the folder of the project, for example the program of the app.
    pub fn above(file: &Path) -> Option<Self> {
        let folder = file
            .ancestors()
            .find(|folder| folder.join(SETUP).is_file())?;
        Some(Self(folder.to_owned()))
    }

    pub fn consoles(&self) -> PathBuf {
        self.0.join("firmware/consoles")
    }

    /// The text of the programs that the setup starts.
    pub fn log(&self) -> PathBuf {
        self.0.join("firmware/launcher-setup.log")
    }

    /// The discs that the person selected. See `disc_list.rs`.
    pub fn disc_list(&self) -> PathBuf {
        self.0.join("firmware/launcher-discs.txt")
    }

    pub fn discs(&self) -> PathBuf {
        self.0.join("firmware/games")
    }

    /// The Memory Sticks that are in no console.
    pub fn sticks(&self) -> PathBuf {
        self.0.join("firmware/sticks")
    }

    pub fn new_stick(&self, contents: &Path, image: &Path, megabytes: Option<u32>) -> Command {
        let mut command = self.tool("tools/stick_image.py");
        command.arg(contents).arg(image);
        if let Some(megabytes) = megabytes {
            command.arg("--megabytes").arg(megabytes.to_string());
        }
        command
    }

    /// Starts one console in its own window.
    pub fn emulator(&self, console: &str, disc: Option<&Path>) -> Command {
        let mut command = Command::new(self.0.join("target/fast/psp"));
        command.arg("--console").arg(self.consoles().join(console));
        if let Some(disc) = disc {
            command.arg("--disc").arg(disc);
        }
        command.current_dir(&self.0).stdin(Stdio::null());
        command
    }

    /// `ark` is the folder of an ARK-4 release. Only 6.61 uses it.
    pub fn check(&self, updater: &Path, ark: Option<&Path>) -> Command {
        let mut command = self.tool(SETUP);
        command.arg("--check");
        add_files(&mut command, updater, ark);
        command
    }

    pub fn setup(&self, updater: &Path, ark: Option<&Path>, console: &str) -> Command {
        let mut command = self.tool(SETUP);
        command.args(["--events", "--setup-only", "--console"]);
        command.arg(self.consoles().join(console));
        add_files(&mut command, updater, ark);
        command
    }

    fn tool(&self, name: &str) -> Command {
        let mut command = Command::new("python3");
        command
            .arg("-I")
            .arg(self.0.join(name))
            .current_dir(&self.0);
        command
    }
}

fn add_files(command: &mut Command, updater: &Path, ark: Option<&Path>) {
    if let Some(ark) = ark {
        command.arg("--ark").arg(ark);
    }
    command.arg(updater);
}
