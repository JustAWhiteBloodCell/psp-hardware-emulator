//! A run that a save divides into two processes. See docs/design.md#saved-states

use super::{program::Task, *};
use psp_core::saved_state::Origin;

/// Between two interrupts, while both CPUs halt.
const IN_A_HALT: u64 = 7000;

/// Does steps and jumps, but no jump goes past the end.
fn run(machine: &mut Machine, mut step: u64, end: u64) {
    while step < end {
        step += machine.skip_idle(end - step);
        if step < end {
            machine.step().unwrap();
            step += 1;
        }
    }
}

fn tasks() -> [Task<'static>; 2] {
    let main = Task {
        status: SWITCH | CONTROLLER | TIMER,
        timer: 3000,
        start: &[
            CLOCK_ON,
            (MASK, 1 << 15),
            (0x1C50_0000, 1 << 31 | 1000),
            (0x1C50_0000, 3 << 22 | 1000),
        ],
        handler: &[(0x1C50_0000, 1 << 31 | 1000), (0x1C50_0000, 3 << 22 | 1000)],
        ..Task::default()
    };
    let media_engine = Task {
        status: SWITCH | TIMER,
        timer: 1700,
        ..Task::default()
    };
    [main, media_engine]
}

fn new() -> Machine {
    let [main, media_engine] = tasks();
    let mut machine = machine(main, media_engine);
    machine.check_events(false);
    machine
}

pub fn origin() -> Origin {
    Origin::new(b"the ROM", b"the image")
}

#[test]
fn a_loaded_machine_does_the_same_as_one_run() {
    let mut expected = new();
    run(&mut expected, 0, STEPS);
    for step in [1, 40, IN_A_HALT, STEPS - 1] {
        let mut first = new();
        run(&mut first, 0, step);
        let bytes = first.save_state(&origin(), step).unwrap();
        let loaded = new().load_state(&origin(), &bytes).unwrap();
        assert_eq!(loaded.step, step);
        assert!(!loaded.has_different_boot_rom);
        // The save does not change the first machine.
        for mut machine in [first, loaded.machine] {
            run(&mut machine, step, STEPS);
            assert_eq!(state(&machine), state(&expected), "from step {step}");
            for cpu in [0, 1] {
                let times = record(&mut expected, cpu);
                assert!(times.len() > 3, "CPU {cpu}");
                assert_eq!(record(&mut machine, cpu), times, "from step {step}");
            }
        }
    }
}

/// The state of the end shows also the parts that the program does not read.
#[test]
fn a_loaded_machine_has_the_complete_state_of_one_run() {
    let mut expected = new();
    run(&mut expected, 0, IN_A_HALT);
    let mut idle_steps = new();
    run(&mut idle_steps, 0, IN_A_HALT);
    assert!(
        idle_steps.skip_idle(STEPS) > 10,
        "this step is not in a halt"
    );
    let bytes = expected.save_state(&origin(), IN_A_HALT).unwrap();
    let mut loaded = new().load_state(&origin(), &bytes).unwrap().machine;
    for machine in [&mut expected, &mut loaded] {
        run(machine, IN_A_HALT, STEPS);
    }
    let [first, second] =
        [expected, loaded].map(|mut machine| machine.save_state(&origin(), STEPS).unwrap());
    assert!(first == second, "the states are different");
}
