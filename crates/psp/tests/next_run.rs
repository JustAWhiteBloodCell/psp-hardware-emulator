//! The files for the next run, which the program also writes during a run.

#[path = "program/temporary.rs"]
mod temporary;

use console_files::stick_image::StickImage;
use psp::{
    boot,
    next_run::{NextRun, Options},
};
use psp_core::{
    graphics_engine::GraphicsEngine,
    machine::Machine,
    memory_stick::{SECTOR_SIZE, Storage},
    nand::{ChangedPage, IMAGE_SIZE, PAGE_SIZE},
};
use std::{fs, path::PathBuf};
use temporary::Temporary;

const NO_ERROR: [&str; 0] = [];

struct Run {
    folder: Temporary,
    machine: Machine,
    image: StickImage,
    files: NextRun,
}

impl Run {
    fn new(name: &str) -> Self {
        let folder = Temporary::new(name);
        fs::create_dir(folder.path()).unwrap();
        for (name, bytes) in [
            ("rom", vec![0; 16]),
            ("nand", vec![0xFF; IMAGE_SIZE]),
            ("keys", b"kirk1 = 11111111111111111111111111111111".to_vec()),
            ("stick", vec![1; 32 * SECTOR_SIZE]),
        ] {
            fs::write(folder.path().join(name), bytes).unwrap();
        }
        fs::create_dir(folder.path().join("kept")).unwrap();
        let files = [
            "rom",
            "nand",
            "keys",
            "stick",
            "kept/nand",
            "kept/clock",
            "kept/stick",
        ];
        let files = files.map(|name| format!("{}/{name}", folder.text()));
        let [rom, nand, keys, stick, nand_changes, clock, stick_changes] =
            files.each_ref().map(String::as_str);
        let engine = GraphicsEngine::default();
        let mut machine = boot::load([rom, nand, keys], false, engine).unwrap();
        let options = Options {
            nand_changes: Some(nand_changes),
            syscon_state: Some(clock),
            memory_stick: Some(stick),
            memory_stick_changes: Some(stick_changes),
            ..Options::default()
        };
        let (next_run, slot) = options.continue_last_run(nand, &mut machine).unwrap();
        let image = slot.image().unwrap().clone();
        Self {
            folder,
            machine,
            image,
            files: next_run,
        }
    }

    fn write_nand(&self) {
        let page = ChangedPage::new(3, [5; PAGE_SIZE]).unwrap();
        self.machine.nand.apply(&[page]);
    }

    fn write_stick(&mut self) {
        self.image.write_sector(3, &[5; SECTOR_SIZE]).unwrap();
    }

    /// Gives the data of each error.
    fn show_frames(&mut self, count: u32) -> Vec<&'static str> {
        let errors = (0..count).flat_map(|_| self.files.end_frame(&mut self.machine));
        errors.map(|error| error.data).collect()
    }

    fn kept(&self) -> PathBuf {
        self.folder.path().join("kept")
    }

    fn file_names(&self) -> Vec<String> {
        let files = fs::read_dir(self.kept()).unwrap();
        let names = files.map(|file| file.unwrap().file_name().into_string().unwrap());
        let mut names: Vec<_> = names.collect();
        names.sort();
        names
    }

    fn read(&self, name: &str) -> Vec<u8> {
        fs::read(self.kept().join(name)).unwrap()
    }
}

/// Regression: a stop of the computer lost all data of the run.
#[test]
fn each_device_has_its_own_file_with_the_data_of_the_end() {
    let mut run = Run::new("next-run");
    run.write_nand();
    assert_eq!(run.show_frames(60), NO_ERROR);
    run.write_stick();
    run.show_frames(61);
    assert_eq!(run.file_names(), ["nand"]);
    run.show_frames(60);
    assert_eq!(run.file_names(), ["nand", "stick"]);

    let [nand, stick] = ["nand", "stick"].map(|name| run.read(name));
    for result in run.files.save(&mut run.machine) {
        result.unwrap();
    }
    assert_eq!([run.read("nand"), run.read("stick")], [nand, stick]);
}

#[test]
fn a_run_without_a_new_write_writes_no_file() {
    let mut run = Run::new("next-run-empty");
    run.show_frames(5000);
    assert_eq!(run.file_names(), [""; 0]);
}

#[test]
fn a_load_writes_all_files_again() {
    let mut run = Run::new("next-run-load");
    run.files.replace_machine();
    run.show_frames(121);
    assert_eq!(run.file_names(), ["clock", "nand", "stick"]);
}

/// The other files do not depend on the one with the error.
#[test]
fn an_error_names_the_data_and_the_program_tries_again() {
    let mut run = Run::new("next-run-error");
    fs::create_dir(run.kept().join("nand.new")).unwrap();
    run.write_nand();
    run.write_stick();
    assert_eq!(run.show_frames(1000), ["NAND"]);
    assert_eq!(run.file_names(), ["nand.new", "stick"]);
    fs::remove_dir(run.kept().join("nand.new")).unwrap();
    assert_eq!(run.show_frames(121), NO_ERROR);
    assert_eq!(run.file_names(), ["nand", "stick"]);
}
