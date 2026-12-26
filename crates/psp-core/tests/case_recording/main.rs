//! Compares our CPU, FPU and VFPU with short programs that a console ran.
//! See docs/testing.md#recording-of-cases

mod comparison;
mod console;
#[path = "../cpu/encode.rs"]
mod encode;
#[path = "../cpu/machine.rs"]
#[expect(dead_code, reason = "the tests of the CPU use the other parts")]
mod machine;
mod reader;
#[path = "../recorded_file/mod.rs"]
mod recorded_file;
mod state;

use std::{env, fs};

/// The recording is not in git, so the default test run does not include this test.
#[test]
#[ignore = "needs the file CASE_RECORDING. See docs/testing.md#recording-of-cases"]
fn our_cpu_gives_the_results_of_the_console() {
    let path = env::var("CASE_RECORDING").expect("NOT RUN: CASE_RECORDING is not set");
    let data = fs::read(&path).expect("NOT RUN: there is no recording");
    let groups = reader::read(&data).unwrap();
    assert!(!groups.is_empty(), "NOT RUN: the recording is empty");
    let table = comparison::compare(&groups);
    print!("{table}");
    assert_eq!(table.differences(), 0, "cases are different");
}
