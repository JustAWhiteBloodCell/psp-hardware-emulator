//! The frames in which the program writes a file during a run.

use psp::live_file::LiveFile;
use std::cell::Cell;

/// The file counts how frequently the program writes it.
#[derive(Default)]
struct Counter(Cell<u32>);

fn new() -> LiveFile<Counter> {
    LiveFile::new(Counter::default(), 0)
}

fn show_frames(live: &mut LiveFile<Counter>, count: u32, write_count: u64) {
    for _ in 0..count {
        end_frame(live, write_count);
    }
}

fn end_frame(live: &mut LiveFile<Counter>, write_count: u64) {
    let save = |Counter(count): &Counter| {
        count.set(count.get() + 1);
        Ok(())
    };
    live.end_frame(write_count, save).unwrap();
}

fn saves(live: &LiveFile<Counter>) -> u32 {
    live.file().0.get()
}

#[test]
fn the_program_writes_the_file_one_time_after_120_quiet_frames() {
    let mut live = new();
    end_frame(&mut live, 1);
    show_frames(&mut live, 119, 1);
    assert_eq!(saves(&live), 0);
    end_frame(&mut live, 1);
    assert_eq!(saves(&live), 1);
    show_frames(&mut live, 5000, 1);
    assert_eq!(saves(&live), 1);
}

#[test]
fn a_new_write_starts_the_quiet_time_again() {
    let mut live = new();
    show_frames(&mut live, 100, 1);
    show_frames(&mut live, 120, 2);
    assert_eq!(saves(&live), 0);
    end_frame(&mut live, 2);
    assert_eq!(saves(&live), 1);
}

/// For example, the firmware copies a large file to the stick.
#[test]
fn writes_with_no_pause_delay_the_file_for_a_maximum_of_1800_frames() {
    let mut live = new();
    for frame in 1..=1800 {
        end_frame(&mut live, frame);
    }
    assert_eq!(saves(&live), 0);
    end_frame(&mut live, 1801);
    assert_eq!(saves(&live), 1);
    for frame in 1802..=3601 {
        end_frame(&mut live, frame);
    }
    assert_eq!(saves(&live), 1);
}

#[test]
fn the_data_of_the_last_run_is_not_a_new_write() {
    let mut live = LiveFile::new(Counter::default(), 7);
    show_frames(&mut live, 5000, 7);
    assert_eq!(saves(&live), 0);
}

/// A loaded machine can have the same number of writes, but different data.
#[test]
fn a_load_makes_the_file_new() {
    let mut live = new();
    live.replace_data();
    show_frames(&mut live, 120, 0);
    assert_eq!(saves(&live), 0);
    end_frame(&mut live, 0);
    assert_eq!(saves(&live), 1);
}

/// The texts that the user gets in this number of frames.
fn errors(live: &mut LiveFile<Counter>, count: u32, error: &str) -> Vec<String> {
    let save = |_: &Counter| Err(error.into());
    (0..count)
        .filter_map(|_| live.end_frame(1, save).err())
        .map(|error| error.to_string())
        .collect()
}

#[test]
fn the_program_tries_again_but_tells_the_same_error_one_time() {
    let mut live = new();
    assert_eq!(
        errors(&mut live, 1000, "the disk is full"),
        ["the disk is full"]
    );
    assert_eq!(errors(&mut live, 1000, "no folder"), ["no folder"]);
    show_frames(&mut live, 121, 1);
    assert_eq!(saves(&live), 1);
}

#[test]
fn an_error_after_a_correct_file_is_a_new_one() {
    let mut live = new();
    assert_eq!(errors(&mut live, 200, "the disk is full").len(), 1);
    show_frames(&mut live, 200, 1);
    live.replace_data();
    assert_eq!(errors(&mut live, 200, "the disk is full").len(), 1);
}
