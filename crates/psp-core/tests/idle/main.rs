//! Compares a machine that jumps over idle steps with one that does each step.
//! See docs/design.md#idle-steps

mod busy_media_engine;
mod open_cpus;
mod outside;
mod program;
mod run;
mod saved_state;
mod speed;
mod two_cpus;

use program::{CONTROLLER, RECORDS, SWITCH, TIMER, Task, boot_rom};
use psp_core::{
    access::Access,
    address::PhysAddr,
    cpu::Cpu,
    graphics_engine::GraphicsEngine,
    kirk::keys::Keys,
    machine::Machine,
    nand::{IMAGE_SIZE, NandImage},
};
use run::compare_run;

const STEPS: u64 = 20_000;
const MASK: u32 = 0x1C30_0008;
/// A write clears an interrupt that the controller holds.
const ACTIVE: u32 = 0x1C30_0000;
const OTHER_CPU: u32 = 1 << 31;
const SEND_INTERRUPT: u32 = 0x1C10_0044;
const RESETS: u32 = 0x1C10_004C;
const CLOCKS: u32 = 0x1C10_0050;
const CLOCK_ON: (u32, u32) = (CLOCKS, 1);

fn machine(main: Task<'_>, media_engine: Task<'_>) -> Machine {
    let nand = NandImage::new(vec![0xFF; IMAGE_SIZE]).unwrap();
    let keys = Keys::parse("kirk1 = 11111111111111111111111111111111").unwrap();
    let rom = boot_rom(main, media_engine);
    Machine::new(rom, nand, keys, GraphicsEngine::default())
}

fn cpu(cpu: &Cpu) -> (u32, Vec<u32>) {
    let registers = (0..32).map(|number| cpu.register(number)).collect();
    (cpu.pc().0, registers)
}

type State = ((u32, Vec<u32>), (u32, Vec<u32>), u64, bool);

fn state(machine: &Machine) -> State {
    (
        cpu(&machine.cpu),
        cpu(&machine.media_engine.cpu),
        machine.bus.interrupts(),
        machine.is_interrupt_active(),
    )
}

/// The times of the interrupts of one CPU.
fn record(machine: &mut Machine, cpu: usize) -> Vec<u32> {
    (0..0x400)
        .map(|entry| PhysAddr(RECORDS[cpu] + entry * 4))
        .map(|at| machine.bus.read32(at).unwrap())
        .take_while(|&time| time != 0)
        .collect()
}

/// The numbers of interrupts of both CPUs, and the number of jumps.
struct Result {
    interrupts: [usize; 2],
    jumps: usize,
    machine: Machine,
}

/// Compares the two machines after each step that the first one does.
fn compare(main: Task<'_>, media_engine: Task<'_>) -> Result {
    compare_run(main, media_engine);
    let mut jumping = machine(main, media_engine);
    jumping.check_events(false);
    let mut slow = machine(main, media_engine);
    let (mut step, mut jumps) = (0, 0);
    while step < STEPS {
        let idle = jumping.skip_idle(STEPS - step);
        jumps += usize::from(idle > 0);
        for _ in 0..idle {
            slow.step().unwrap();
        }
        step += idle;
        assert_eq!(state(&jumping), state(&slow), "before step {step}");
        if step < STEPS {
            jumping.step().unwrap();
            slow.step().unwrap();
            step += 1;
        }
        assert_eq!(state(&jumping), state(&slow), "after step {step}");
    }
    let interrupts = [0, 1].map(|cpu| {
        let times = record(&mut jumping, cpu);
        assert_eq!(times, record(&mut slow, cpu), "CPU {cpu}");
        times.len()
    });
    Result {
        interrupts,
        jumps,
        machine: jumping,
    }
}

/// System timer 0 gives interrupt 15 each 1000 cycles of 48 MHz.
const START_TIMER: [(u32, u32); 3] = [
    (MASK, 1 << 15),
    (0x1C50_0000, 1 << 31 | 1000),
    (0x1C50_0000, 3 << 22 | 1000),
];

#[test]
fn a_device_ends_the_idle_steps() {
    let main = Task {
        status: SWITCH | CONTROLLER,
        start: &START_TIMER,
        // This removes the interrupt, and the timer starts again.
        handler: &[(0x1C50_0000, 1 << 31 | 1000), (0x1C50_0000, 3 << 22 | 1000)],
        ..Task::default()
    };
    let result = compare(main, Task::default());
    assert_eq!(result.interrupts, [4, 0]);
    assert!(result.jumps < 20, "{} jumps", result.jumps);
}

#[test]
fn the_timer_of_the_cpu_ends_the_idle_steps() {
    let main = Task {
        status: SWITCH | TIMER,
        timer: 3000,
        ..Task::default()
    };
    let result = compare(main, Task::default());
    assert_eq!(result.interrupts, [6, 0]);
    assert!(result.jumps < 20, "{} jumps", result.jumps);
}

/// The interrupt is active at the controller, but the CPU masks it.
#[test]
fn a_masked_interrupt_does_not_end_the_idle_steps() {
    let main = Task {
        status: SWITCH | TIMER,
        timer: 9000,
        start: &START_TIMER,
        ..Task::default()
    };
    let mut result = compare(main, Task::default());
    assert_eq!(result.interrupts, [2, 0]);
    assert!(result.machine.is_interrupt_active());
    assert!(result.jumps < 20, "{} jumps", result.jumps);
    assert_ne!(result.machine.skip_idle(1), 0);
}

/// `halt` ends immediately if the switch is off and an interrupt waits.
#[test]
fn a_waiting_interrupt_permits_no_idle_step() {
    let main = Task {
        status: CONTROLLER,
        start: &START_TIMER,
        ..Task::default()
    };
    let mut result = compare(main, Task::default());
    assert!(result.machine.is_interrupt_active());
    let loops = result.machine.cpu.register(16);
    assert!(loops > 1000, "{loops} loops");
    assert_eq!(result.machine.skip_idle(100), 0);
}

#[test]
fn the_two_cpus_can_wake_each_other() {
    let main = Task {
        status: SWITCH | CONTROLLER | TIMER,
        timer: 3000,
        start: &[CLOCK_ON, (MASK, OTHER_CPU)],
        handler: &[(ACTIVE, OTHER_CPU), (SEND_INTERRUPT, 1)],
        ..Task::default()
    };
    let media_engine = Task {
        status: SWITCH | CONTROLLER,
        start: &[(MASK, OTHER_CPU)],
        handler: &[(ACTIVE, OTHER_CPU)],
        ..Task::default()
    };
    let result = compare(main, media_engine);
    assert_eq!(result.interrupts, [6, 6]);
    assert!(result.jumps > 6);
    let answers = Task {
        handler: &[(ACTIVE, OTHER_CPU), (SEND_INTERRUPT, 1)],
        ..media_engine
    };
    let result = compare(main, answers);
    // After the first interrupt, each CPU always answers the other one.
    assert!(result.interrupts.iter().all(|&count| count > 100));
}

#[test]
fn the_timer_of_the_media_engine_ends_the_idle_steps() {
    let main = Task {
        start: &[CLOCK_ON],
        ..Task::default()
    };
    let media_engine = Task {
        status: SWITCH | TIMER,
        timer: 7000,
        ..Task::default()
    };
    let result = compare(main, media_engine);
    assert_eq!(result.interrupts, [0, 2]);
    assert!(result.jumps < 20, "{} jumps", result.jumps);
}

/// Each interrupt of the main CPU starts the Media Engine again.
#[test]
fn a_reset_of_the_media_engine_is_not_late() {
    const IN_RESET: u32 = 1 << 2;
    let main = Task {
        status: SWITCH | TIMER,
        timer: 4000,
        start: &[CLOCK_ON],
        handler: &[(RESETS, IN_RESET), (RESETS, 0)],
        ..Task::default()
    };
    let media_engine = Task {
        status: SWITCH | TIMER,
        timer: 1500,
        ..Task::default()
    };
    let result = compare(main, media_engine);
    assert_eq!(result.interrupts[0], 4);
    let stays = Task {
        handler: &[(RESETS, IN_RESET)],
        ..main
    };
    let result = compare(stays, media_engine);
    assert_eq!(result.interrupts, [4, 2]);
}

/// The main CPU does not halt, so there are no jumps and only the Media Engine waits.
#[test]
fn each_source_wakes_the_media_engine_during_work_of_the_main_cpu() {
    const IN_RESET: u32 = 1 << 2;
    let main = Task {
        status: SWITCH | TIMER,
        is_busy: true,
        timer: 4000,
        start: &[CLOCK_ON],
        ..Task::default()
    };
    let media_engine = Task {
        status: SWITCH | CONTROLLER,
        start: &[(MASK, OTHER_CPU)],
        handler: &[(ACTIVE, OTHER_CPU)],
        ..Task::default()
    };
    let with_timer = Task {
        status: SWITCH | TIMER,
        timer: 1500,
        ..Task::default()
    };
    let test = |source: &str, handler: &[(u32, u32)], media_engine, count| {
        let result = compare(Task { handler, ..main }, media_engine);
        assert_eq!(result.interrupts, [4, count], "{source}");
        assert_eq!(result.jumps, 0, "{source}");
    };
    test("a call", &[(SEND_INTERRUPT, 1)], media_engine, 4);
    test("its timer", &[], with_timer, 13);
    let reset = [(RESETS, IN_RESET), (RESETS, 0)];
    test("a reset", &reset, with_timer, 2);
    test("no clock", &[(CLOCKS, 0)], with_timer, 2);
    test("a pause", &[(CLOCKS, 0), (CLOCKS, 1)], with_timer, 13);
}

/// The queue of the audio has 24 words, so the other words move at events.
#[test]
fn the_words_for_the_audio_are_not_late() {
    const DMA_COUNT: PhysAddr = PhysAddr(0x1C90_010C);
    let main = Task {
        start: &[
            (0x1E00_0038, 0x80),
            (0x1E00_0008, 7),
            (0x1E00_0004, 1),
            (0x1C90_0030, 1),
            (0x1C90_0100, 0x0800_0000),
            (0x1C90_0104, 0x1E00_0060),
            (0x1C90_010C, 0x8448_9000 | 200),
            (0x1C90_0110, 0x0100_C941),
        ],
        ..Task::default()
    };
    let mut result = compare(main, Task::default());
    let words = result.machine.bus.read32(DMA_COUNT).unwrap() & 0xFFF;
    assert!((150..176).contains(&words), "{words} words wait");
    assert!(result.jumps > 0);
}

#[test]
fn only_halt_permits_idle_steps() {
    let mut machine = machine(Task::default(), Task::default());
    machine.check_events(false);
    assert_eq!(machine.skip_idle(5), 0);
}

/// The check compares the devices after each cycle.
#[test]
fn a_machine_that_checks_its_events_does_each_step() {
    let mut machine = machine(Task::default(), Task::default());
    machine.check_events(true);
    for _ in 0..100 {
        machine.step().unwrap();
    }
    assert_eq!(machine.skip_idle(5), 0);
}
