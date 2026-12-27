use psp::frame_times::{FrameTime, FrameTimes, Table};
use std::time::Duration;

/// One slow frame changes the mean, but not the median.
#[test]
fn the_table_has_the_median_the_mean_and_the_late_frames() {
    let mut times = FrameTimes::new("SDL renderer");
    for (work, complete) in [(8, 16), (100, 100), (9, 16), (7, 16), (6, 17)] {
        times.add(FrameTime {
            work: Duration::from_millis(work),
            complete: Duration::from_millis(complete),
            is_late: work > 16,
        });
    }
    let table = Table(vec![times, FrameTimes::new("SDL_GPU")]).to_string();
    let lines: Vec<Vec<_>> = table
        .lines()
        .map(|line| line.split_whitespace().collect())
        .collect();
    let first = "SDL renderer 8.00 ms 26.00 ms 33.00 ms 1 of 5";
    assert_eq!(lines[1].join(" "), first);
    // No frame is not an error.
    assert_eq!(lines[2].join(" "), "SDL_GPU 0.00 ms 0.00 ms 0.00 ms 0 of 0");
}
