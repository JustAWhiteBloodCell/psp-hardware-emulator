//! The two CPUs work at the same time, with code in the main RAM. Each program runs with
//! `Machine::run` and with single steps. See docs/design.md#two-cpus-in-step

use super::{
    busy_media_engine::compare_runs,
    program::{RAM, Task, load, program},
    speed::{CPU_RATIO, PLL},
    *,
};
use psp_core::address::VirtAddr;

pub const FAST: (u32, u32) = (PLL, 0x85);
pub const CALL: (u32, u32) = (SEND_INTERRUPT, 1);
const HALF: (u32, u32) = (CPU_RATIO, 0x0001_0002);
const CLOCK: u32 = 0xBC60_0000;
/// A function that one CPU changes while the other one runs it.
pub const SHARED: u32 = 0x8890_0000;
const SYSCALL: u32 = 0x0C;
/// `mfc0 $18, count`.
pub const READ_COUNT: u32 = 0x4012_4800;
/// `clz $13, $16`, which is not on the fast path.
const COUNT_ZEROS: u32 = 0x0200_6816;
/// These registers are free in the work.
pub const A: u32 = 10;
pub const B: u32 = 11;
const C: u32 = 12;
pub const SUM: u32 = 17;

/// Short runs end at each place of the loops. The other ones have an event in their middle.
const LENGTHS: [u64; 11] = [1, 2, 3, 1, 5, 7, 11, 13, 64, 353, 997];

/// The writes of the main CPU and of the Media Engine. The CPUs then do from 0 to 2 instructions
/// in a tick, and not always the same number.
pub const SPEEDS: [[&[(u32, u32)]; 2]; 5] = [
    [&[], &[]],
    [&[FAST], &[]],
    [&[FAST], &[HALF]],
    [&[HALF], &[]],
    [
        &[FAST, (CPU_RATIO, 0x0155_01FF)],
        &[(CPU_RATIO, 0x01FE_01FF)],
    ],
];

pub fn ram_machine(main: Task<'_>, media_engine: Task<'_>) -> Machine {
    let mut machine = machine(Task::default(), Task::default());
    let program = program(RAM, main, media_engine);
    let place = PhysAddr(RAM & 0x1FFF_FFFF);
    let place = machine.bus.memory.slice_mut(place, program.len()).unwrap();
    place.copy_from_slice(&program);
    machine.cpu.set_pc(VirtAddr(RAM));
    machine.media_engine.cpu.set_pc(VirtAddr(RAM));
    machine
}

/// Compares the runs at each speed. Gives the smallest numbers of interrupts of the two CPUs.
pub fn compare_speeds(main: Task<'_>, media_engine: Task<'_>) -> [usize; 2] {
    let mut least = [usize::MAX; 2];
    for speeds in SPEEDS {
        let start = [&[CLOCK_ON], speeds[0], main.start].concat();
        let main = Task {
            start: &start,
            ..main
        };
        let start = [speeds[1], media_engine.start].concat();
        let media_engine = Task {
            start: &start,
            ..media_engine
        };
        let mut machine = compare_runs(|| ram_machine(main, media_engine), &LENGTHS);
        for (cpu, least) in least.iter_mut().enumerate() {
            *least = record(&mut machine, cpu).len().min(*least);
        }
    }
    least
}

pub fn busy<'a>(status: u32, work: &'a [u32], handler: &'a [(u32, u32)]) -> Task<'a> {
    Task {
        status: SWITCH | status,
        is_busy: true,
        work,
        handler,
        ..Task::default()
    }
}

pub fn load_word(target: u32, base: u32) -> u32 {
    0x8C00_0000 | base << 21 | target << 16
}

pub fn store_word(source: u32, base: u32) -> u32 {
    0xAC00_0000 | base << 21 | source << 16
}

pub const fn add(target: u32, source: u32) -> u32 {
    source << 21 | target << 16 | target << 11 | 0x21
}

pub fn add_number(target: u32, value: u32) -> u32 {
    0x2400_0000 | target << 21 | target << 16 | value
}

/// The sum shows the value of each read.
pub fn sum_of(address: u32) -> Vec<u32> {
    let mut code = load(A, address).to_vec();
    code.extend([load_word(B, A), add(SUM, B)]);
    code
}

#[test]
fn each_cpu_reads_a_device_at_the_same_time() {
    let clock = sum_of(CLOCK);
    for (main, media_engine) in [(&clock[..], &[][..]), (&[], &clock), (&clock, &clock)] {
        compare_speeds(busy(0, main, &[]), busy(0, media_engine, &[]));
    }
}

/// The memory of the VME is a private device.
#[test]
fn the_media_engine_uses_a_private_device() {
    const VME: u32 = 0xA400_0000;
    let mut work = load(A, VME).to_vec();
    work.extend([store_word(16, A), load_word(B, A), add(SUM, B)]);
    compare_speeds(busy(0, &sum_of(CLOCK), &[]), busy(0, &work, &[]));
}

#[test]
fn the_timers_of_the_two_cpus_are_exact() {
    for [main_timer, media_engine_timer] in [[701, 0], [0, 701], [61, 67], [401, 1301]] {
        let task = |timer| Task {
            timer,
            ..busy(if timer == 0 { 0 } else { TIMER }, &[READ_COUNT], &[])
        };
        let interrupts = compare_speeds(task(main_timer), task(media_engine_timer));
        for (count, timer) in interrupts.into_iter().zip([main_timer, media_engine_timer]) {
            assert_eq!(count > 5, timer != 0, "{interrupts:?}");
        }
    }
}

#[test]
fn the_two_cpus_call_each_other_during_their_work() {
    let mask = [(MASK, OTHER_CPU)];
    let main = Task {
        timer: 301,
        start: &mask,
        ..busy(CONTROLLER | TIMER, &[], &[(ACTIVE, OTHER_CPU), CALL])
    };
    let media_engine = Task {
        start: &mask,
        ..busy(CONTROLLER, &[], &[(ACTIVE, OTHER_CPU)])
    };
    let interrupts = compare_speeds(main, media_engine);
    assert!(interrupts.iter().all(|&count| count > 10), "{interrupts:?}");
    let answers = Task {
        handler: &[(ACTIVE, OTHER_CPU), CALL],
        ..media_engine
    };
    let interrupts = compare_speeds(main, answers);
    assert!(interrupts.iter().all(|&count| count > 50), "{interrupts:?}");
}

/// Each loop permits an interrupt that waits, and the handler masks it again. If a tick has two
/// instructions, the second one can thus be the start of the interrupt.
#[test]
fn an_access_has_its_effect_in_the_same_tick() {
    let permit = |interrupt: u32| {
        let mut code = load(A, 0xA000_0000 | MASK).to_vec();
        code.extend(load(B, 1 << interrupt));
        code.extend([store_word(B, A), READ_COUNT, add(SUM, 18)]);
        code
    };
    let main = permit(15);
    let main = Task {
        start: &[START_TIMER[1], START_TIMER[2], CALL],
        ..busy(CONTROLLER, &main, &[(MASK, 0)])
    };
    let media_engine = permit(31);
    let interrupts = compare_speeds(main, busy(CONTROLLER, &media_engine, &[(MASK, 0)]));
    assert!(interrupts.iter().all(|&count| count > 50), "{interrupts:?}");
}

/// The line of a call is active for only one tick, and nobody takes this interrupt.
#[test]
fn a_masked_call_gives_the_same_state() {
    let caller = |timer| Task {
        timer,
        ..busy(TIMER, &[], &[CALL])
    };
    compare_speeds(caller(97), caller(89));
}

#[test]
fn an_event_of_the_bus_is_not_late() {
    let main = Task {
        start: &START_TIMER,
        ..busy(
            CONTROLLER,
            &[],
            &[(0x1C50_0000, 1 << 31 | 100), (0x1C50_0000, 3 << 22 | 100)],
        )
    };
    let interrupts = compare_speeds(main, busy(0, &[], &[]));
    assert!(interrupts[0] > 5, "{interrupts:?}");
}

/// The queue of the audio has 24 words, so the DMA ends while the two CPUs work.
#[test]
fn a_dma_that_ends_during_the_work_is_not_late() {
    let main = Task {
        start: &[
            (MASK, 1 << 22),
            (0x1E00_0038, 0x80),
            (0x1E00_0008, 7),
            (0x1E00_0004, 1),
            (0x1C90_0030, 1),
            (0x1C90_0100, 0x0800_0000),
            (0x1C90_0104, 0x1E00_0060),
            (0x1C90_010C, 0x8448_9000 | 26),
            (0x1C90_0110, 0x0100_C941),
        ],
        ..busy(CONTROLLER, &[], &[(0x1C90_0008, 1)])
    };
    assert_eq!(compare_speeds(main, busy(0, &[], &[])), [1, 0]);
}

/// The handler returns to `syscall`, so this exception occurs again and again.
#[test]
fn an_exception_of_each_cpu() {
    let exception = busy(0, &[SYSCALL], &[]);
    let other = busy(0, &[], &[]);
    for (main, media_engine) in [
        (exception, other),
        (other, exception),
        (exception, exception),
    ] {
        compare_speeds(main, media_engine);
    }
}

/// The timer wakes the CPU, which then works for some instructions.
#[test]
fn one_cpu_halts_while_the_other_one_works() {
    let halts = |timer| Task {
        timer,
        is_busy: false,
        ..busy(TIMER, &[0; 9], &[])
    };
    let works = busy(0, &[], &[]);
    for (main, media_engine) in [
        (halts(83), works),
        (works, halts(83)),
        (halts(83), halts(61)),
    ] {
        let interrupts = compare_speeds(main, media_engine);
        assert!(interrupts.iter().any(|&count| count > 20), "{interrupts:?}");
    }
}

/// The loops have different lengths, so the store and the instruction meet at each distance.
#[test]
fn a_store_changes_the_next_instruction_of_the_other_cpu() {
    let mut stores = load(A, SHARED).to_vec();
    stores.extend(load(B, add_number(SUM, 1)));
    stores.extend(load(C, add_number(SUM, 0x100)));
    stores.extend([store_word(B, A), store_word(C, A)]);
    // `jal`, and the function is the changed instruction, `jr $31` and `nop`.
    let calls = [0x0C00_0000 | SHARED >> 2 & 0x03FF_FFFF, 0];
    let start = [((SHARED & 0x1FFF_FFFF) + 4, 0x03E0_0008)];
    for is_main in [true, false] {
        let stores = Task {
            start: &start,
            ..busy(0, &stores, &[])
        };
        let calls = Task {
            start: &start,
            ..busy(0, &calls, &[])
        };
        if is_main {
            compare_speeds(stores, calls);
        } else {
            compare_speeds(calls, stores);
        }
    }
}

/// The value after the two stores tells which CPU was the last one.
#[test]
fn the_two_cpus_write_the_same_word() {
    let work = |filler: usize| {
        let mut code = load(A, 0x8890_1000).to_vec();
        code.extend([store_word(16, A), load_word(B, A), add(SUM, B)]);
        code.resize(code.len() + filler, 0);
        code
    };
    for (main, media_engine) in [(0, 0), (0, 2), (1, 0)] {
        let [main, media_engine] = [main, media_engine].map(work);
        compare_speeds(busy(0, &main, &[]), busy(0, &media_engine, &[]));
    }
}

/// The other CPU does only usual instructions in the same ticks.
#[test]
fn a_slow_instruction_of_one_cpu() {
    let slow = [
        COUNT_ZEROS,
        0,
        READ_COUNT,
        COUNT_ZEROS,
        COUNT_ZEROS,
        add(SUM, 18),
        0,
    ];
    let usual = [add(SUM, 16), 0, 0];
    for (main, media_engine) in [
        (&usual[..], &slow[..]),
        (&slow, &usual),
        (&slow, &slow[..5]),
    ] {
        compare_speeds(busy(0, main, &[]), busy(0, media_engine, &[]));
    }
}

/// The handlers change the clocks of the two CPUs.
#[test]
fn a_change_of_the_speed_during_the_work() {
    let handler = [
        HALF,
        FAST,
        (CPU_RATIO, 0x0001_0003),
        (PLL, 0x83),
        (CPU_RATIO, 0x01FF_01FF),
    ];
    let task = |timer| Task {
        timer,
        ..busy(TIMER, &[], &handler)
    };
    let interrupts = compare_speeds(task(211), task(173));
    assert!(interrupts.iter().all(|&count| count > 10), "{interrupts:?}");
}

/// No memory and no device is at the address in the handler.
#[test]
fn a_stop_of_each_cpu_has_the_correct_step() {
    let bad = [(0x0030_0000, 1)];
    for speeds in SPEEDS {
        for stops_main in [true, false] {
            let task = |start, stops: bool| Task {
                start,
                timer: 501,
                ..busy(TIMER, &[], if stops { &bad } else { &[] })
            };
            let start = [&[CLOCK_ON], speeds[0]].concat();
            let main = task(&start, stops_main);
            let media_engine = task(speeds[1], !stops_main);
            let [mut fast, mut slow] = [(); 2].map(|()| ram_machine(main, media_engine));
            fast.check_events(false);
            let mut step = 0;
            let stop = fast.run(&mut step, STEPS).unwrap_err();
            (0..step).for_each(|_| slow.step().unwrap());
            assert_eq!(slow.step().unwrap_err(), stop);
            assert_eq!(state(&fast), state(&slow));
        }
    }
}

/// One CPU runs its loop from one page, and the other one goes through many pages of code. In an
/// earlier version, the first page then lost its place in the decoded code, and came back.
#[test]
fn one_cpu_takes_the_place_of_the_code_of_the_other_one() {
    const MANY: u32 = 0x8940_0000;
    const PAGES: u32 = 600;
    let mut through_the_pages = load(A, MANY).to_vec();
    // `jalr $10` and its slot
    through_the_pages.extend([A << 21 | 31 << 11 | 0x09, 0]);
    let new = |main: &[u32], media_engine: &[u32]| {
        let main = Task {
            start: &[CLOCK_ON],
            ..busy(0, main, &[])
        };
        let mut machine = ram_machine(main, busy(0, media_engine, &[]));
        for page in 0..PAGES {
            let at = MANY + page * 0x1000;
            let next = 2 << 26 | (at + 0x1000) >> 2 & 0x03FF_FFFF;
            let last = 31 << 21 | 0x08;
            let jump = if page + 1 == PAGES { last } else { next };
            for (place, word) in (at..).step_by(4).zip([add_number(SUM, page), jump, 0]) {
                machine
                    .bus
                    .write32(PhysAddr(place & 0x1FFF_FFFF), word)
                    .unwrap();
            }
        }
        machine
    };
    let small = [add_number(SUM, 1), add(SUM, 16)];
    for (main, media_engine) in [
        (&through_the_pages[..], &small[..]),
        (&small, &through_the_pages),
        (&through_the_pages, &through_the_pages),
    ] {
        let machine = compare_runs(|| new(main, media_engine), &[1, 2, 3, 353, 997, 5000]);
        let loops = [&machine.cpu, &machine.media_engine.cpu].map(|cpu| cpu.register(16));
        assert!(loops.iter().all(|&count| count > 2), "{loops:?}");
    }
}
