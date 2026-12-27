//! The comparison of the two types of window, with a few frames of an invented machine.

#[path = "../../gpu/tests/images/software_gpu.rs"]
mod software_gpu;
#[path = "program/temporary.rs"]
mod temporary;

use psp::run::{Frames, Request};
use psp_core::nand::IMAGE_SIZE;
use std::fs;
use temporary::Temporary;

const FRAMES: Frames = Frames {
    start: 2,
    skipped: 1,
    measured: 3,
};

/// An endless loop, and a NAND with no data.
fn write_files(folder: &Temporary) -> [String; 3] {
    fs::create_dir(folder.path()).unwrap();
    let files = [
        ("rom", [0x1000_FFFF_u32.to_le_bytes(), [0; 4]].concat()),
        ("nand", vec![0xFF; IMAGE_SIZE]),
        ("keys", b"kirk1 = 11111111111111111111111111111111".to_vec()),
    ];
    files.map(|(name, bytes)| {
        let path = format!("{}/{name}", folder.text());
        fs::write(&path, bytes).unwrap();
        path
    })
}

#[test]
fn a_measurement_compares_the_windows_and_writes_no_file() {
    software_gpu::run(
        "a_measurement_compares_the_windows_and_writes_no_file",
        |_| {
            let folder = Temporary::new("window-measurement");
            let files = write_files(&folder);
            let [changes, syscon] =
                ["changes", "syscon"].map(|name| format!("{}/{name}", folder.text()));
            let options = [
                "--window",
                "--nand-changes",
                &changes,
                "--syscon-state",
                &syscon,
            ];
            let files = files.each_ref().map(String::as_str);
            let request = Request::new(files, "0", &options).unwrap();
            let table = request.measure_windows(&FRAMES).unwrap().to_string();
            for name in ["SDL renderer", "SDL_GPU"] {
                let line = table.lines().find(|line| line.starts_with(name));
                assert!(line.unwrap().ends_with("of 3"), "{table}");
            }
            assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 3);
        },
    );
}
