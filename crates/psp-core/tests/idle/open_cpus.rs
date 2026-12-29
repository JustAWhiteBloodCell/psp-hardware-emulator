//! What can end the loop of the two CPUs, at each place of the loop. Each program runs with
//! `Machine::run` and with single steps. See docs/design.md#two-cpus-in-step

use super::{
    busy_media_engine::compare_runs,
    program::{RAM, Task, load},
    saved_state::origin,
    two_cpus::{
        A, B, CALL, FAST, READ_COUNT, SHARED, SPEEDS, SUM, add, add_number, busy, compare_speeds,
        load_word, ram_machine, store_word, sum_of,
    },
    *,
};
use psp_core::address::VirtAddr;

/// The next runs start and end at each distance from an event.
const LENGTHS: [u64; 5] = [1, 2, 37, 3, 400];
/// `jal` and its slot
const CALL_SHARED: [u32; 2] = [0x0C00_0000 | SHARED >> 2 & 0x03FF_FFFF, 0];
/// Free registers of the work.
const COUNT: u32 = 18;
const ADD_COUNT: u32 = add(SUM, COUNT);

fn compare_fast(main: Task<'_>, media_engine: Task<'_>) -> [usize; 2] {
    let start = [&[CLOCK_ON, FAST], main.start].concat();
    let main = Task {
        start: &start,
        ..main
    };
    let mut machine = compare_runs(|| ram_machine(main, media_engine), &LENGTHS);
    [0, 1].map(|cpu| record(&mut machine, cpu).len())
}

/// The work has 8 instructions, so the event moves over each place of the loops.
#[test]
fn an_event_at_each_tick_is_exact() {
    for cycles in 100..110 {
        let events = [
            (0x1C50_0000, 1 << 31 | cycles),
            (0x1C50_0000, 3 << 22 | cycles),
        ];
        let start = [&[(MASK, 1 << 15)], &events[..]].concat();
        let main = Task {
            start: &start,
            ..busy(CONTROLLER, &[ADD_COUNT; 4], &events)
        };
        let interrupts = compare_fast(main, busy(0, &[READ_COUNT, ADD_COUNT], &[]));
        assert!(interrupts[0] > 10, "{cycles}: {interrupts:?}");
    }
}

#[test]
fn a_timer_at_each_tick_is_exact() {
    for timer in 40..50 {
        let task = |timer| Task {
            timer,
            ..busy(TIMER, &[READ_COUNT, ADD_COUNT], &[])
        };
        let interrupts = compare_fast(task(timer), task(timer + 11));
        assert!(interrupts.iter().all(|&count| count > 50), "{interrupts:?}");
    }
}

/// The two interrupts wait, but the switch is off. Each instruction then needs a single step.
#[test]
fn an_interrupt_that_waits_starts_when_the_switch_permits_it() {
    /// `mtic $11` and `mtic $0`
    const SWITCH_ON: u32 = 0x700B_0026;
    const SWITCH_OFF: u32 = 0x7000_0026;
    let mut work = load(B, 1).to_vec();
    work.extend([READ_COUNT, ADD_COUNT, 0, 0, SWITCH_ON, 0, SWITCH_OFF]);
    let task = |timer| Task {
        timer,
        status: TIMER,
        ..busy(0, &work, &[])
    };
    let interrupts = compare_speeds(task(23), task(31));
    assert!(interrupts.iter().all(|&count| count > 50), "{interrupts:?}");
}

/// The read is the first instruction after the usual ones, at each distance from the start.
#[test]
fn the_count_register_is_exact_after_the_loop() {
    for usual in 0..6 {
        let mut work = vec![add_number(A, 1); usual];
        work.extend([READ_COUNT, ADD_COUNT]);
        compare_speeds(busy(0, &work, &[]), busy(0, &work[..usual], &[]));
        compare_speeds(busy(0, &work[..usual], &[]), busy(0, &work, &[]));
    }
}

/// The VME writes only the number of the first instruction, because its words have 24 bits.
#[test]
fn the_vme_changes_the_code_of_the_two_cpus() {
    const VME: u32 = 0x040F_F000;
    const WORDS: u32 = 0x0400_0000;
    let code = SHARED & 0x1FFF_FFFF;
    // `jr $31` is the second instruction.
    let start = [
        (WORDS, 1),
        (WORDS + 4, 0x100),
        (code, add_number(SUM, 0x1000)),
        (code + 4, 0x03E0_0008),
        (VME + 0x10, 0x4000_0000 | code),
        (VME + 0x14, 0),
        (VME + 0x20, 0),
        (VME + 0x24, 0),
        (VME + 0x28, 0),
    ];
    // The address in the VME, and the command that copies halves to the RAM
    let copy = |word: u32| [(VME + 0x18, word), (VME + 0x08, 0x5A)];
    let handler = [copy(0), copy(1)].concat();
    let copies = Task {
        timer: 211,
        start: &start,
        ..busy(TIMER, &CALL_SHARED, &handler)
    };
    let interrupts = compare_speeds(busy(0, &CALL_SHARED, &[]), copies);
    assert!(interrupts[1] > 5, "{interrupts:?}");
}

/// The channel copies one word, which is the first instruction of a function.
#[test]
fn a_dma_changes_the_code_of_the_other_cpu() {
    const DMA: u32 = 0x1C80_01C0;
    const WORDS: u32 = 0x0890_2000;
    let copy = |word: u32| {
        [
            (DMA, WORDS + word * 4),
            (DMA + 4, SHARED & 0x1FFF_FFFF),
            (DMA + 8, 0),
            (DMA + 12, 0x0C00_0000 | 2 << 21 | 2 << 18 | 1),
            (DMA + 16, 0xC001),
        ]
    };
    let handler = [copy(0), copy(1)].concat();
    let start = [
        (WORDS, add_number(SUM, 1)),
        (WORDS + 4, add_number(SUM, 0x100)),
        // `jr $31`
        ((SHARED & 0x1FFF_FFFF) + 4, 0x03E0_0008),
    ];
    let copies = Task {
        timer: 211,
        start: &start,
        ..busy(TIMER, &CALL_SHARED, &handler)
    };
    let interrupts = compare_speeds(copies, busy(0, &CALL_SHARED, &[]));
    assert!(interrupts[0] > 5, "{interrupts:?}");
    let copies = Task {
        start: &[],
        ..copies
    };
    let main = Task {
        start: &start,
        ..busy(0, &CALL_SHARED, &[])
    };
    let interrupts = compare_speeds(main, copies);
    assert!(interrupts[1] > 5, "{interrupts:?}");
}

/// One CPU writes a word in the page of code that the other one runs.
fn work_with_a_store() -> Vec<u32> {
    let mut work = load(A, SHARED + 0x800).to_vec();
    work.extend([store_word(16, A), load_word(B, A), add(SUM, B), 0]);
    work
}

#[test]
fn a_state_between_two_ticks_of_the_loop() {
    let work = work_with_a_store();
    let task = |timer| Task {
        timer,
        ..busy(TIMER, &work, &[CALL])
    };
    for speeds in SPEEDS {
        let start = [&[CLOCK_ON], speeds[0]].concat();
        let main = Task {
            start: &start,
            ..task(701)
        };
        let media_engine = Task {
            start: speeds[1],
            ..task(907)
        };
        let new = || {
            let mut machine = ram_machine(main, media_engine);
            machine.check_events(false);
            machine
        };
        let mut slow = new();
        (0..STEPS).for_each(|_| slow.step().unwrap());
        let expected = slow.save_state(&origin(), STEPS).unwrap();
        for save in 5000..5008 {
            let mut first = new();
            let mut step = 0;
            first.run(&mut step, save).unwrap();
            let bytes = first.save_state(&origin(), save).unwrap();
            let mut loaded = new().load_state(&origin(), &bytes).unwrap().machine;
            loaded.run(&mut step, STEPS).unwrap();
            let found = loaded.save_state(&origin(), STEPS).unwrap();
            assert!(found == expected, "a save at step {save}");
        }
    }
}

/// Each CPU halts and wakes at a different time, and it changes its speed when it wakes.
#[test]
fn halt_and_a_new_speed_of_each_cpu() {
    let clock = sum_of(0xBC60_0000);
    let handler = [FAST, (speed::CPU_RATIO, 0x0001_0002), (speed::PLL, 0x83)];
    let halts = |timer| Task {
        timer,
        is_busy: false,
        ..busy(TIMER, &clock, &handler)
    };
    let works = Task {
        timer: 307,
        ..busy(TIMER, &[0, READ_COUNT, ADD_COUNT], &[CALL])
    };
    for (main, media_engine) in [
        (halts(101), works),
        (works, halts(103)),
        (halts(101), halts(83)),
    ] {
        let interrupts = compare_speeds(main, media_engine);
        assert!(interrupts.iter().all(|&count| count > 10), "{interrupts:?}");
    }
}

/// One CPU stays in one page. The other one goes through more pages than there are places, and
/// its instructions have the same offsets. An old entry thus gives an instruction of the other CPU.
#[test]
fn the_other_cpu_replaces_the_page_of_an_open_cpu() {
    const ONE: u32 = 0x8930_0000;
    const MANY: u32 = 0x8940_0000;
    const PAGES: u32 = 600;
    let put = |machine: &mut Machine, at: u32, next: u32, value: u32| {
        // `j` and its slot
        let jump = 2 << 26 | next >> 2 & 0x03FF_FFFF;
        for (place, word) in (at..).step_by(4).zip([add_number(SUM, value), jump, 0]) {
            let place = PhysAddr(place & 0x1FFF_FFFF);
            machine.bus.write32(place, word).unwrap();
        }
    };
    // `jr $10` and its slot
    let [one, many] = [ONE, MANY].map(|at| [&load(A, at)[..], &[A << 21 | 0x08, 0]].concat());
    for (main, media_engine) in [(&one, &many), (&many, &one), (&many, &many)] {
        let new = || {
            let main = Task {
                start: &[CLOCK_ON],
                ..busy(0, main, &[])
            };
            let mut machine = ram_machine(main, busy(0, media_engine, &[]));
            put(&mut machine, ONE, ONE, 1);
            for page in 0..PAGES {
                let at = |page: u32| MANY + page % PAGES * 0x1000;
                put(&mut machine, at(page), at(page + 1), page);
            }
            machine
        };
        let machine = compare_runs(new, &[1, 2, 3, 353, 5000]);
        let sums = [&machine.cpu, &machine.media_engine.cpu].map(|cpu| cpu.register(SUM as usize));
        assert!(sums.iter().all(|&sum| sum > 1000), "{sums:?}");
    }
}

/// The load gives an exception only in user mode. The handler goes back to the same load.
#[test]
fn each_cpu_keeps_the_limits_of_user_mode() {
    const USER_MODE: u32 = 2 << 3;
    let mut work = load(A, SHARED).to_vec();
    work.extend([add_number(SUM, 1), load_word(B, A), add_number(SUM, 1)]);
    let user = busy(USER_MODE, &work, &[]);
    for (main, media_engine) in [(user, busy(0, &work, &[])), (busy(0, &work, &[]), user)] {
        let new = || {
            let mut machine = ram_machine(main, media_engine);
            machine
                .bus
                .write32(PhysAddr(CLOCK_ON.0), CLOCK_ON.1)
                .unwrap();
            for cpu in [&mut machine.cpu, &mut machine.media_engine.cpu] {
                cpu.set_pc(VirtAddr(RAM & 0x1FFF_FFFF));
            }
            machine
        };
        let machine = compare_runs(new, &LENGTHS);
        let loops = [
            (main, &machine.cpu),
            (media_engine, &machine.media_engine.cpu),
        ];
        for (task, cpu) in loops {
            let sum = cpu.register(SUM as usize);
            let is_user = task.status & USER_MODE != 0;
            assert!(
                if is_user { sum == 1 } else { sum > 1000 },
                "{is_user}: {sum}"
            );
        }
    }
}
