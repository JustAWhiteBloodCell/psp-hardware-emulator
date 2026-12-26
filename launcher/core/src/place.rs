//! The folders of the project and the programs in it. See docs/launcher.md#design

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

    pub fn check(&self, updater: &Path) -> Command {
        let mut command = self.setup_tool();
        command.arg("--check").arg(updater);
        command
    }

    pub fn setup(&self, updater: &Path, console: &str) -> Command {
        let mut command = self.setup_tool();
        command.args(["--events", "--setup-only", "--console"]);
        command.arg(self.consoles().join(console)).arg(updater);
        command
    }

    fn setup_tool(&self) -> Command {
        let mut command = Command::new("python3");
        command
            .arg("-I")
            .arg(self.0.join(SETUP))
            .current_dir(&self.0);
        command
    }
}
