//! The main CPU is halted, and the Media Engine works. See docs/design.md#quiet-steps

use super::{
    program::Task,
    saved_state::origin,
    speed::{CPU_RATIO, PLL},
    *,
};

const FAST: (u32, u32) = (PLL, 0x85);
const CALL: (u32, u32) = (SEND_INTERRUPT, 1);
const HALF: u32 = 0x0001_0002;

/// Prime numbers, so the runs end at different places of the programs.
const LENGTHS: [u64; 4] = [1, 997, 2, 353];

/// Gives the numbers of interrupts.
fn compare_states(main: Task<'_>, media_engine: Task<'_>) -> [usize; 2] {
    let mut fast = compare_runs(|| machine(main, media_engine), &LENGTHS);
    [0, 1].map(|cpu| record(&mut fast, cpu).len())
}

/// Compares also all parts that the programs do not read, and gives the machine that did the runs.
pub fn compare_runs(new: impl Fn() -> Machine, lengths: &[u64]) -> Machine {
    let [mut fast, mut slow] = [(); 2].map(|()| new());
    fast.check_events(false);
    slow.check_events(false);
    let mut step = 0;
    let mut next_save = STEPS / 2;
    for length in lengths.iter().cycle() {
        let start = step;
        fast.run(&mut step, (start + length).min(STEPS)).unwrap();
        (start..step).for_each(|_| slow.step().unwrap());
        assert_eq!(state(&fast), state(&slow), "a run to step {step}");
        if step >= next_save {
            next_save = STEPS;
            let [fast, slow] = [&mut fast, &mut slow].map(|machine| {
                let state = machine.save_state(&origin(), step);
                state.unwrap()
            });
            assert!(fast == slow, "the states at step {step} are different");
        }
        if step == STEPS {
            break;
        }
    }
    fast
}

fn busy<'a>(status: u32, start: &'a [(u32, u32)], handler: &'a [(u32, u32)]) -> Task<'a> {
    Task {
        status: SWITCH | status,
        is_busy: true,
        start,
        handler,
        ..Task::default()
    }
}

/// The speeds give one instruction in each tick, two in some ticks, and none in some ticks.
const SPEEDS: [(&[(u32, u32)], u32); 4] =
    [(&[], 0), (&[FAST], 0), (&[], HALF), (&[FAST], 0x01FE_01FF)];

#[test]
fn the_two_cpus_call_each_other() {
    for (pll, ratio) in SPEEDS {
        let start = [pll, &[CLOCK_ON, (MASK, OTHER_CPU)]].concat();
        let main = Task {
            status: SWITCH | CONTROLLER | TIMER,
            timer: 1301,
            start: &start,
            handler: &[(ACTIVE, OTHER_CPU), CALL],
            ..Task::default()
        };
        let start = [(MASK, OTHER_CPU), (CPU_RATIO, ratio)];
        let interrupts = compare_states(main, busy(CONTROLLER, &start, &[(ACTIVE, OTHER_CPU)]));
        assert!(interrupts.iter().all(|&count| count > 10), "{interrupts:?}");
        let answers = [(ACTIVE, OTHER_CPU), CALL];
        let interrupts = compare_states(main, busy(CONTROLLER, &start, &answers));
        assert!(interrupts.iter().all(|&count| count > 50), "{interrupts:?}");
    }
}

#[test]
fn the_timer_of_each_cpu_is_exact() {
    for (pll, ratio) in SPEEDS {
        let start = [pll, &[CLOCK_ON]].concat();
        for main_timer in [0, 1301, 7] {
            let main = Task {
                status: SWITCH | TIMER,
                timer: main_timer,
                start: &start,
                ..Task::default()
            };
            let start = [(CPU_RATIO, ratio)];
            let media_engine = Task {
                timer: 701,
                ..busy(TIMER, &start, &[])
            };
            let [main, media_engine] = compare_states(main, media_engine);
            assert_eq!(main > 0, main_timer != 0);
            assert!(media_engine > 10, "{media_engine}");
        }
    }
}

/// The system timer of the main CPU ends while the Media Engine works.
#[test]
fn an_event_of_a_device_is_not_late() {
    for (pll, ratio) in SPEEDS {
        let start = [pll, &[CLOCK_ON], &START_TIMER].concat();
        let main = Task {
            status: SWITCH | CONTROLLER,
            start: &start,
            handler: &[(0x1C50_0000, 1 << 31 | 1000), (0x1C50_0000, 3 << 22 | 1000)],
            ..Task::default()
        };
        let start = [(CPU_RATIO, ratio)];
        let interrupts = compare_states(main, busy(0, &start, &[]));
        assert_eq!(interrupts, [4, 0]);
    }
}

/// The main CPU masks the interrupt, so it stays halted. Each run has one tick, thus one of them
/// ends directly after the call.
#[test]
fn a_masked_interrupt_gives_the_same_state() {
    let start = [&[CLOCK_ON][..], &START_TIMER].concat();
    let main = Task {
        status: SWITCH,
        start: &start,
        ..Task::default()
    };
    // The line of a call is active for only one tick.
    for (source, handler) in [("the timer", &[][..]), ("a call", &[CALL])] {
        let media_engine = Task {
            timer: 5000,
            ..busy(TIMER, &[], handler)
        };
        let states = [true, false].map(|is_fast| {
            let mut machine = machine(main, media_engine);
            machine.check_events(false);
            if is_fast {
                (0..8000).for_each(|_| machine.run(&mut 0, 1).unwrap());
            } else {
                (0..8000).for_each(|_| machine.step().unwrap());
            }
            assert!(machine.is_interrupt_active());
            machine.save_state(&origin(), 8000).unwrap()
        });
        assert!(states[0] == states[1], "{source}");
    }
}

/// The Media Engine starts the system timer, which gives its interrupt to the main CPU.
#[test]
fn a_write_to_a_shared_device_has_its_effect_at_once() {
    for (pll, ratio) in SPEEDS {
        let start = [pll, &[CLOCK_ON, (MASK, 1 << 15)]].concat();
        let main = Task {
            status: SWITCH | CONTROLLER,
            start: &start,
            handler: &[(0x1C50_0000, 1 << 31 | 100)],
            ..Task::default()
        };
        let start = [(CPU_RATIO, ratio)];
        let handler = [(0x1C50_0000, 1 << 31 | 100), (0x1C50_0000, 3 << 22 | 100)];
        let media_engine = Task {
            timer: 1501,
            ..busy(TIMER, &start, &handler)
        };
        let interrupts = compare_states(main, media_engine);
        assert!(interrupts.iter().all(|&count| count > 5), "{interrupts:?}");
    }
}

/// The Media Engine changes its own speed, its mask and the PLL of the two CPUs.
#[test]
fn a_change_of_the_speed_starts_at_the_same_tick() {
    let main = Task {
        start: &[CLOCK_ON],
        ..Task::default()
    };
    let handler = [
        (CPU_RATIO, HALF),
        FAST,
        (CPU_RATIO, 0),
        (MASK, OTHER_CPU),
        (PLL, 0x83),
        (CPU_RATIO, 0x0001_0003),
    ];
    let media_engine = Task {
        timer: 401,
        ..busy(TIMER, &[], &handler)
    };
    assert!(compare_states(main, media_engine)[1] > 10);
}

/// The queue of the audio has 24 words, so the last 2 words move while the Media Engine works.
/// The end of the DMA then gives the interrupt.
#[test]
fn a_dma_that_ends_in_the_loop_is_not_late() {
    for (pll, ratio) in SPEEDS {
        let audio = [
            (0x1E00_0038, 0x80),
            (0x1E00_0008, 7),
            (0x1E00_0004, 1),
            (0x1C90_0030, 1),
            (0x1C90_0100, 0x0800_0000),
            (0x1C90_0104, 0x1E00_0060),
            (0x1C90_010C, 0x8448_9000 | 26),
            (0x1C90_0110, 0x0100_C941),
        ];
        let start = [pll, &[CLOCK_ON, (MASK, 1 << 22)], &audio].concat();
        let main = Task {
            status: SWITCH | CONTROLLER,
            start: &start,
            handler: &[(0x1C90_0008, 1)],
            ..Task::default()
        };
        let start = [(CPU_RATIO, ratio)];
        let interrupts = compare_states(main, busy(0, &start, &[]));
        assert_eq!(interrupts, [1, 0]);
    }
}

/// The Media Engine works for a short time after each call, and halts again.
#[test]
fn a_media_engine_that_halts_and_wakes() {
    let main = Task {
        status: SWITCH | TIMER,
        timer: 301,
        start: &[CLOCK_ON, FAST],
        handler: &[CALL],
        ..Task::default()
    };
    let media_engine = Task {
        is_busy: false,
        ..busy(CONTROLLER, &[(MASK, OTHER_CPU)], &[(ACTIVE, OTHER_CPU)])
    };
    let interrupts = compare_states(main, media_engine);
    assert!(interrupts.iter().all(|&count| count > 50), "{interrupts:?}");
}

/// No memory and no device is at this address.
#[test]
fn a_stop_of_the_media_engine_has_the_correct_step() {
    let main = Task {
        start: &[CLOCK_ON, FAST],
        ..Task::default()
    };
    let bad = busy(0, &[(0x0010_0000, 1), (0x0030_0000, 1)], &[]);
    let [mut fast, mut slow] = [(); 2].map(|()| machine(main, bad));
    fast.check_events(false);
    let mut step = 0;
    let stop = fast.run(&mut step, STEPS).unwrap_err();
    (0..step).for_each(|_| slow.step().unwrap());
    assert_eq!(slow.step().unwrap_err(), stop);
    assert_eq!(state(&fast), state(&slow));
}
