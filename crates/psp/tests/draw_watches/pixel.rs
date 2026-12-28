//! Finds the draw that changes a pixel.

use crate::bench::{Bench, LEFT, MIDDLE, RED, RIGHT};
use psp::pixel_watch::PixelWatch;

fn bench(x: &str, y: &str, frame: &str) -> Bench {
    Bench::new(PixelWatch::new(x, y, frame).unwrap())
}

#[test]
fn it_names_the_draw_that_changes_the_pixel() {
    let mut bench = bench("15", "7", "3");
    bench.draw(3, &[LEFT, MIDDLE, RIGHT]);
    let report = bench.report();
    assert_eq!(report.len(), 2, "{report:?}");
    let expected = "draw 2: 0x00000000 -> 0xFF00FF00, Rectangles with 2 vertices";
    assert!(report[0].starts_with(expected), "{report:?}");
    assert!(report[0].contains("color buffer 0x04000000"), "{report:?}");
    assert_eq!(
        report[1],
        "pixel (15, 7) in frame 3: 1 of 3 draws changed it"
    );
}

#[test]
fn it_names_all_draws_that_change_the_pixel() {
    let mut bench = bench("19", "7", "1");
    bench.draw(1, &[LEFT, MIDDLE, RIGHT]);
    let report = bench.report();
    assert!(report[0].starts_with("draw 2: 0x00000000 -> 0xFF00FF00"));
    assert!(report[1].starts_with("draw 3: 0xFF00FF00 -> 0xFFFF0000"));
}

#[test]
fn only_the_frame_of_the_user_has_more_writes() {
    let mut bench = bench("15", "7", "2");
    let mut writes = |frame| {
        let before = bench.writes.get();
        bench.draw(frame, &[LEFT, MIDDLE, RIGHT]);
        bench.writes.get() - before
    };
    assert_eq!(writes(1), 0, "nothing reads the pixels");
    assert!(writes(2) >= 4);
    assert_eq!(writes(3), 0);
    // The pixel had its color before.
    let expected = "pixel (15, 7) in frame 2: 0 of 3 draws changed it";
    assert_eq!(bench.report(), [expected]);
}

#[test]
fn a_pixel_that_no_draw_changes_gives_a_text() {
    let mut bench = bench("40", "40", "1");
    bench.draw(1, &[LEFT]);
    let expected = "pixel (40, 40) in frame 1: 0 of 1 draws changed it";
    assert_eq!(bench.report(), [expected]);
}

#[test]
fn a_frame_without_draws_gives_a_text() {
    let mut bench = bench("1", "1", "2");
    bench.draw(1, &[LEFT]);
    bench.watch.start_frame(2);
    let expected = "pixel (1, 1) in frame 2: there was no draw";
    assert_eq!(bench.report(), [expected]);
}

#[test]
fn a_frame_that_did_not_run_gives_a_text() {
    let mut bench = bench("1", "1", "9");
    bench.draw(1, &[LEFT]);
    let expected = "pixel (1, 1) in frame 9: this frame did not run";
    assert_eq!(bench.report(), [expected]);
}

/// The user can load a state on the menu bar.
#[test]
fn a_second_run_of_the_frame_replaces_the_first_one() {
    let mut bench = bench("1", "1", "1");
    bench.draw(1, &[LEFT, LEFT]);
    bench.draw(2, &[LEFT]);
    bench.draw(1, &[RIGHT]);
    let expected = "pixel (1, 1) in frame 1: 0 of 1 draws changed it";
    assert_eq!(bench.report(), [expected]);
}

/// A pixel after the stride is a pixel of the next line in the memory.
#[test]
fn a_pixel_outside_the_buffer_does_not_change() {
    let mut bench = bench("512", "0", "1");
    bench.draw(1, &[([0, 0], [10, 10], RED)]);
    let expected = "pixel (512, 0) in frame 1: 0 of 1 draws changed it";
    assert_eq!(bench.report(), [expected]);
}

#[test]
fn an_error_names_the_value_that_is_not_correct() {
    let cases = [
        (["a", "1", "1"], "X is a"),
        (["1024", "1", "1"], "X is 1024"),
        (["1", "-1", "1"], "Y is -1"),
        (["1", "1024", "1"], "Y is 1024"),
        (["1", "1", "0"], "FRAME is 0"),
    ];
    for ([x, y, frame], expected) in cases {
        let error = PixelWatch::new(x, y, frame).err().unwrap();
        assert!(error.contains(expected), "{error}");
    }
}

#[test]
fn the_renderer_behind_a_watch_shows_the_picture() {
    let mut bench = bench("15", "7", "2");
    assert!(!bench.shows_picture());
    bench.draw(1, &[LEFT]);
    assert!(bench.shows_picture());
}
