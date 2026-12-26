//! The actions on the Memory Sticks and their files. The pages are in `sticks_page.rs`.

use crate::app::Launcher;
use gpui::{AppContext, Context};
use launcher_core::{
    partition::StickFiles,
    placement,
    stick::{self, Entry},
    sticks::{self, Home, Stick, Sticks},
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Default)]
pub struct SticksState {
    pub(crate) list: Vec<Stick>,
    /// Files with saved data that have no image.
    pub(crate) without_image: Vec<PathBuf>,
    /// The stick that shows its other buttons.
    pub(crate) menu: Option<Home>,
    /// The person wants to delete this free stick.
    pub(crate) deletion: Option<Home>,
    /// The person selects the size of a new stick.
    pub(crate) is_new: bool,
    pub(crate) open: Option<OpenStick>,
}

/// The files of one folder on a stick.
pub struct OpenStick {
    pub(crate) home: Home,
    pub(crate) folder: String,
    pub(crate) entries: Vec<Entry>,
    /// The person wants to delete this file or folder.
    pub(crate) deletion: Option<String>,
}

impl OpenStick {
    pub(crate) fn path_of(&self, name: &str) -> String {
        if self.folder.is_empty() {
            name.to_owned()
        } else {
            format!("{}/{name}", self.folder)
        }
    }
}

type Files = Result<Vec<Entry>, String>;

impl Launcher {
    pub(crate) fn stick_store(&self) -> Sticks {
        Sticks::new(&self.place.consoles(), &self.place.sticks())
    }

    pub(crate) fn load_sticks(&mut self) {
        match self.stick_store().list() {
            Ok(list) => self.sticks.list = list,
            Err(error) => self.tell(error.to_string()),
        }
        // During a job, a copy can have its image as the last file.
        if self.busy.is_none() {
            match self.stick_store().without_image() {
                Ok(files) => self.sticks.without_image = files,
                Err(error) => self.tell(error.to_string()),
            }
        }
    }

    pub fn take_out(&mut self, console: &str) {
        self.move_stick(|store| store.take_out(console).map(|_| ()));
    }

    pub fn give(&mut self, stick: &str, console: &str) {
        self.move_stick(|store| store.give(stick, console));
    }

    /// The person confirmed this.
    pub fn delete_stick(&mut self, stick: &str) {
        self.move_stick(|store| store.delete(stick));
    }

    fn move_stick(&mut self, act: impl FnOnce(&Sticks) -> sticks::Result<()>) {
        if self.is_busy() {
            return;
        }
        // A new stick can get the same name, and its menu must be closed.
        self.sticks.menu = None;
        if let Err(error) = act(&self.stick_store()) {
            self.tell(error.to_string());
        }
        self.load_sticks();
    }

    /// Reads the folder in the background, because a stick can have many changes.
    pub fn open_folder(&mut self, home: Home, folder: String, cx: &mut Context<'_, Self>) {
        let read = {
            let (store, home, folder) = (self.stick_store(), home.clone(), folder.clone());
            cx.background_spawn(async move { read_folder(&store, &home, &folder) })
        };
        cx.spawn(async move |this, cx| {
            let files = read.await;
            this.update(cx, |launcher, cx| {
                match files {
                    Ok(entries) => {
                        launcher.sticks.open = Some(OpenStick {
                            home,
                            folder,
                            entries,
                            deletion: None,
                        });
                    }
                    Err(text) => {
                        launcher.sticks.open = None;
                        launcher.tell(text);
                    }
                }
                cx.notify();
            })
        })
        .detach();
    }

    pub(crate) fn open_again(&mut self, cx: &mut Context<'_, Self>) {
        if let Some(open) = &self.sticks.open {
            self.open_folder(open.home.clone(), open.folder.clone(), cx);
        }
    }

    pub fn add_files(&mut self, sources: Vec<PathBuf>, cx: &mut Context<'_, Self>) {
        self.change_files(
            "The app copies the files to the Memory Stick.",
            cx,
            move |files, open| {
                for source in sources {
                    let folder = placement::folder_for(&source, open);
                    stick::add(files, &[source], &folder)?;
                }
                Ok(())
            },
        );
    }

    pub fn delete_file(&mut self, path: String, cx: &mut Context<'_, Self>) {
        self.change_files("The app deletes the files.", cx, move |files, _| {
            stick::delete(files, &path)
        });
    }

    /// Copies a file or a folder of the stick into `target` on the computer.
    pub fn copy_out(&mut self, path: String, target: &Path, cx: &mut Context<'_, Self>) {
        let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
        let target = target.join(&name);
        if target.exists() {
            self.tell(format!(
                "The folder has \"{name}\" already. Select a different folder."
            ));
            return;
        }
        self.change_files(
            "The app copies the files to the computer.",
            cx,
            move |files, _| stick::get(files, &path, &target),
        );
    }

    fn change_files(
        &mut self,
        text: &'static str,
        cx: &mut Context<'_, Self>,
        act: impl FnOnce(&StickFiles, &str) -> stick::Result<()> + Send + 'static,
    ) {
        let Some(open) = &self.sticks.open else {
            return;
        };
        let (store, home, folder) = (self.stick_store(), open.home.clone(), open.folder.clone());
        self.work(text, cx, move || {
            let result = store.with_stick(&home, |files| act(files, &folder));
            let result = result.map_err(|error| error.to_string())?;
            result.map_err(|error| error.to_string())
        });
    }

    /// Without a size, the stick gets the smallest size that is sufficient for `contents`.
    pub fn make_stick(
        &mut self,
        contents: Option<PathBuf>,
        megabytes: Option<u32>,
        cx: &mut Context<'_, Self>,
    ) {
        self.sticks.is_new = false;
        let (store, place) = (self.stick_store(), self.place.clone());
        self.work("The app makes the Memory Stick.", cx, move || {
            let new = store.new_image("Memory Stick");
            let (image, _) = new.map_err(|error| error.to_string())?;
            if let Some(contents) = contents {
                return run(place.new_stick(&contents, &image, megabytes));
            }
            let empty = image.with_extension("empty");
            fs::create_dir_all(&empty).map_err(|error| error.to_string())?;
            let result = run(place.new_stick(&empty, &image, megabytes));
            fs::remove_dir(&empty).map_err(|error| error.to_string())?;
            result
        });
    }
}

fn read_folder(store: &Sticks, home: &Home, folder: &str) -> Files {
    let files = store.with_stick(home, |files| stick::list(files, folder));
    let files = files.map_err(|error| error.to_string())?;
    files.map_err(|error| error.to_string())
}

fn run(mut command: Command) -> Result<(), String> {
    let output = command.output().map_err(|error| error.to_string())?;
    if output.status.success() {
        return Ok(());
    }
    let text = String::from_utf8_lossy(&output.stderr);
    let last = text.lines().next_back().unwrap_or("no reason");
    Err(format!("The app cannot make the Memory Stick: {last}"))
}
