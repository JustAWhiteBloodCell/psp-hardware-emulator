//! Compares our VFPU with a recording of a console. See docs/testing.md#recording-of-the-vfpu

mod comparison;
mod operands;
mod reader;
#[path = "../recorded_file/mod.rs"]
mod recorded_file;
#[path = "../vfpu_program/mod.rs"]
mod vfpu_program;

use std::{env, fs};

/// The recording is not in git, so the default test run does not include this test.
#[test]
#[ignore = "needs the file VFPU_RECORDING. See docs/testing.md#recording-of-the-vfpu"]
fn our_vfpu_gives_the_results_of_the_console() {
    let path = env::var("VFPU_RECORDING").expect("NOT RUN: VFPU_RECORDING is not set");
    let data = fs::read(&path).expect("NOT RUN: there is no recording");
    let sections = reader::read(&data).unwrap();
    assert!(!sections.is_empty(), "NOT RUN: the recording is empty");
    let table = comparison::compare(&sections);
    print!("{table}");
    assert_eq!(table.differences(), 0, "calculations are different");
}
