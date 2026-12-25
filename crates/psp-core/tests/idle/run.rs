//! Compares `Machine::run` with a machine that does each step. See docs/design.md#quiet-steps

use crate::{RECORDS, STEPS, Task, machine, record, state};

/// The parts of the run have different lengths, so they end at different places of the programs.
const LENGTHS: [u64; 5] = [1, 997, 2, 64, 350];

pub fn compare_run(main: Task<'_>, media_engine: Task<'_>) {
    let mut fast = machine(main, media_engine);
    fast.check_events(false);
    let mut slow = machine(main, media_engine);
    let mut step = 0;
    for length in LENGTHS.into_iter().cycle() {
        let start = step;
        fast.run(&mut step, (start + length).min(STEPS)).unwrap();
        for _ in start..step {
            slow.step().unwrap();
        }
        assert_eq!(state(&fast), state(&slow), "a run to step {step}");
        if step == STEPS {
            break;
        }
    }
    for cpu in 0..RECORDS.len() {
        let times = record(&mut fast, cpu);
        assert_eq!(times, record(&mut slow, cpu), "a run, CPU {cpu}");
    }
}

/// A stop gives the same place and the same number of steps.
#[test]
fn a_stop_has_the_correct_step() {
    // No memory and no device is there.
    let main = Task {
        start: &[(0x0010_0000, 1)],
        ..Task::default()
    };
    let mut fast = machine(main, Task::default());
    fast.check_events(false);
    let mut step = 0;
    let stop = fast.run(&mut step, STEPS).unwrap_err();
    let mut slow = machine(main, Task::default());
    for _ in 0..step {
        slow.step().unwrap();
    }
    assert_eq!(slow.step().unwrap_err(), stop);
    assert_eq!(state(&fast), state(&slow));
}
