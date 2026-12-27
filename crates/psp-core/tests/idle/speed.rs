//! Compares the two machines at different speeds of the main CPU. See docs/design.md#ticks

use super::{program::Task, saved_state::origin, *};
use psp_core::saved_state::StateFile;

pub const PLL: u32 = 0x1C10_0068;
pub const CPU_RATIO: u32 = 0x1C20_0000;
/// The PLL has 333 MHz.
const FAST: (u32, u32) = (PLL, 0x85);
const START_AGAIN: [(u32, u32); 2] = [(0x1C50_0000, 1 << 31 | 1000), (0x1C50_0000, 3 << 22 | 1000)];

/// The main CPU counts its loops of 4 instructions. The start needs some instructions.
fn loops(start: &[(u32, u32)]) -> u32 {
    let main = Task {
        is_busy: true,
        start,
        ..Task::default()
    };
    compare(main, Task::default()).machine.cpu.register(16)
}

#[test]
fn the_pll_and_the_ratio_change_the_number_of_instructions() {
    let quarter = STEPS as u32 / 4;
    let cases: [(&[(u32, u32)], u32); 5] = [
        (&[], quarter),
        (&[FAST], quarter * 3 / 2),
        (&[(CPU_RATIO, 0x0001_0002)], quarter / 2),
        (&[FAST, (CPU_RATIO, 0x0155_01FF)], quarter * 341 * 3 / 1022),
        (&[(PLL, 0x82)], quarter * 6 / 7),
    ];
    for (start, expected) in cases {
        let loops = loops(start);
        let range = expected - 12..=expected;
        assert!(range.contains(&loops), "{start:x?}: {loops}, {expected}");
    }
}

/// The idle code of 6.61 uses this ratio. `STEPS` has 117 instructions of it.
#[test]
fn a_small_ratio_makes_the_cpu_slow() {
    let loops = loops(&[FAST, (CPU_RATIO, 0x0001_0100)]);
    assert!((20..30).contains(&loops), "{loops} loops");
}

#[test]
fn an_unknown_speed_changes_nothing() {
    let slow = loops(&[(CPU_RATIO, 0x0001_0002)]);
    for unknown in [
        (CPU_RATIO, 0x0000_0002),
        (CPU_RATIO, 0x0003_0002),
        (PLL, 0x86),
    ] {
        let loops = loops(&[(CPU_RATIO, 0x0001_0002), unknown]);
        assert!((slow - 3..=slow).contains(&loops), "{unknown:x?}: {loops}");
    }
}

/// The timer of the CPU counts its clock. The system timer has its own clock.
#[test]
fn only_the_timer_of_the_cpu_changes_with_the_speed() {
    let cpu_timer = |start| Task {
        status: SWITCH | TIMER,
        timer: 3000,
        start,
        ..Task::default()
    };
    assert_eq!(compare(cpu_timer(&[]), Task::default()).interrupts, [6, 0]);
    let fast = compare(cpu_timer(&[FAST]), Task::default());
    assert_eq!(fast.interrupts, [9, 0]);
    assert!(fast.jumps < 30, "{} jumps", fast.jumps);
    for start in [&[][..], &[FAST], &[(CPU_RATIO, 0x0001_0003)]] {
        let start = [start, &START_TIMER].concat();
        let main = Task {
            status: SWITCH | CONTROLLER,
            start: &start,
            handler: &START_AGAIN,
            ..Task::default()
        };
        let result = compare(main, Task::default());
        assert_eq!(result.interrupts, [4, 0], "{start:x?}");
    }
}

/// At this speed, 99 of 100 ticks have no instruction. The CPU must still see a new interrupt in
/// its next instruction.
#[test]
fn a_tick_without_an_instruction_does_not_lose_an_interrupt() {
    let start = [&START_TIMER[..], &[(CPU_RATIO, 0x0001_0064)]].concat();
    for is_busy in [false, true] {
        let main = Task {
            status: SWITCH | CONTROLLER,
            is_busy,
            start: &start,
            ..Task::default()
        };
        let mut machine = machine(main, Task::default());
        machine.check_events(false);
        for _ in 0..STEPS {
            machine.step().unwrap();
        }
        let times = record(&mut machine, 0);
        // The start has 20 to 30 instructions, and the timer ends after 4625 ticks.
        let first = times.first().copied().unwrap_or(0);
        assert!((60..80).contains(&first), "busy: {is_busy}, {times:?}");
    }
}

/// The same sequence as the idle code of 6.61, with a change in each interrupt.
#[test]
fn many_changes_give_the_same_result_in_the_two_machines() {
    let handler = [
        (CPU_RATIO, 0x01FF_01FF),
        START_AGAIN[0],
        START_AGAIN[1],
        (SEND_INTERRUPT, 1),
        (PLL, 0x85),
        (CPU_RATIO, 0x0001_0100),
    ];
    let main = Task {
        status: SWITCH | CONTROLLER,
        start: &START_TIMER,
        handler: &handler,
        ..Task::default()
    };
    let media_engine = Task {
        status: SWITCH | CONTROLLER,
        start: &[(MASK, OTHER_CPU)],
        handler: &[(ACTIVE, OTHER_CPU)],
        ..Task::default()
    };
    let start = [&[CLOCK_ON][..], &START_TIMER].concat();
    for is_busy in [false, true] {
        let main = Task {
            is_busy,
            start: &start,
            ..main
        };
        let result = compare(main, media_engine);
        assert!(result.interrupts[0] >= 1 && result.interrupts[1] >= 1);
    }
}

/// An access in the first instruction of a tick, and a second instruction in the same tick.
#[test]
fn a_call_in_a_tick_of_two_instructions_is_not_late() {
    let main = Task {
        status: SWITCH | TIMER,
        timer: 301,
        is_busy: true,
        start: &[CLOCK_ON, FAST],
        handler: &[(SEND_INTERRUPT, 1), (CPU_RATIO, 0x01FE_01FF)],
        ..Task::default()
    };
    let media_engine = Task {
        status: SWITCH | CONTROLLER,
        start: &[(MASK, OTHER_CPU)],
        handler: &[(ACTIVE, OTHER_CPU)],
        ..Task::default()
    };
    let result = compare(main, media_engine);
    assert!(result.interrupts[0] > 50, "{:?}", result.interrupts);
    assert!(result.interrupts[1] > 50, "{:?}", result.interrupts);
}

fn fast_machine() -> Machine {
    let main = Task {
        is_busy: true,
        start: &[FAST, (CPU_RATIO, 0x0155_01FF)],
        ..Task::default()
    };
    let mut machine = machine(main, Task::default());
    machine.check_events(false);
    machine
}

#[test]
fn a_saved_state_keeps_the_part_of_the_instruction() {
    let mut expected = fast_machine();
    let mut step = 0;
    expected.run(&mut step, STEPS).unwrap();
    let mut first = fast_machine();
    let mut step = 0;
    first.run(&mut step, 5001).unwrap();
    let bytes = first.save_state(&origin(), step).unwrap();
    let mut loaded = fast_machine().load_state(&origin(), &bytes).unwrap();
    loaded.machine.run(&mut step, STEPS).unwrap();
    assert_eq!(state(&loaded.machine), state(&expected));
}

/// Counts the loops of the Media Engine, which does not halt.
fn media_engine_loops(main: &[(u32, u32)], media_engine: &[(u32, u32)]) -> u32 {
    let start = [&[CLOCK_ON], main].concat();
    let busy = |start| Task {
        is_busy: true,
        start,
        ..Task::default()
    };
    let result = compare(busy(&start), busy(media_engine));
    result.machine.media_engine.cpu.register(16)
}

/// The register at this address is private, but the two CPUs have one PLL.
#[test]
fn the_media_engine_has_its_own_ratio() {
    const HALF: (u32, u32) = (CPU_RATIO, 0x0001_0002);
    let quarter = STEPS as u32 / 4;
    let cases: [(&[_], &[_], u32); 5] = [
        (&[], &[], quarter),
        (&[HALF], &[], quarter),
        (&[], &[HALF], quarter / 2),
        (&[FAST], &[], quarter * 3 / 2),
        (&[FAST], &[HALF], quarter * 3 / 4),
    ];
    for (main, media_engine, expected) in cases {
        let loops = media_engine_loops(main, media_engine);
        let range = expected - 15..=expected;
        let text = format!("{main:x?}, {media_engine:x?}: {loops}, {expected}");
        assert!(range.contains(&loops), "{text}");
    }
}

/// The start value 0 has no known meaning. The program of the firmware writes it back after a wait.
#[test]
fn the_start_value_gives_the_full_speed_of_the_media_engine() {
    let changes = [(CPU_RATIO, 0x0001_0002), (CPU_RATIO, 0)];
    let loops = media_engine_loops(&[], &changes);
    assert!((4980..=5000).contains(&loops), "{loops} loops");
}

#[test]
fn an_unknown_ratio_of_the_media_engine_gives_a_warning() {
    let busy = |start| Task {
        is_busy: true,
        start,
        ..Task::default()
    };
    let result = compare(busy(&[CLOCK_ON]), busy(&[(CPU_RATIO, 0x0003_0002)]));
    let warnings = result.machine.warnings();
    let warning = warnings.iter().find(|warning| warning.value == 0x0003_0002);
    assert_eq!(warning.unwrap().device, "Media Engine");
    let loops = result.machine.media_engine.cpu.register(16);
    assert!((4980..=5000).contains(&loops), "{loops} loops");
}

/// The Media Engine waits with half of the speed, as the program of the firmware does.
#[test]
fn a_slow_media_engine_wakes_at_the_same_time_in_the_two_machines() {
    let main = Task {
        status: SWITCH | TIMER,
        timer: 1501,
        start: &[CLOCK_ON, FAST],
        handler: &[(SEND_INTERRUPT, 1), (PLL, 0x83), (PLL, 0x85)],
        ..Task::default()
    };
    let media_engine = Task {
        status: SWITCH | CONTROLLER | TIMER,
        timer: 700,
        start: &[(MASK, OTHER_CPU), (CPU_RATIO, 0x0001_0002)],
        handler: &[
            (CPU_RATIO, 0),
            (ACTIVE, OTHER_CPU),
            (CPU_RATIO, 0x0001_0003),
        ],
        ..Task::default()
    };
    for is_busy in [false, true] {
        let result = compare(Task { is_busy, ..main }, media_engine);
        assert!(result.interrupts.iter().all(|&count| count > 8));
    }
}

/// A state from before the change has the registers, but no speed.
#[test]
fn an_old_state_gets_its_speed_from_the_registers() {
    let mut first = fast_machine();
    let mut step = 0;
    first.run(&mut step, 5000).unwrap();
    let bytes = first.save_state(&origin(), step).unwrap();
    let old = without_section(&bytes, "CPU clock");
    let old = without_section(&old, "Media Engine CPU clock");
    let old = without_section(&old, "Media Engine clock ratio");
    assert!(StateFile::load(&old).is_ok());
    let mut machine = fast_machine().load_state(&origin(), &old).unwrap().machine;
    let before = machine.cpu.register(16);
    machine.run(&mut step, 5000 + 10_220).unwrap();
    let loops = machine.cpu.register(16) - before;
    assert!((2556..=2558).contains(&loops), "{loops} loops");
}

/// Makes a file without this section. See docs/formats/saved-state.md
fn without_section(bytes: &[u8], name: &str) -> Vec<u8> {
    let number = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    let end = bytes.len() - 20;
    let mut result = bytes[..12].to_vec();
    let mut at = 12;
    while at < end {
        let name_end = at + 4 + number(at);
        let next = name_end + 8 + number(name_end + 4);
        if &bytes[at + 4..name_end] != name.as_bytes() {
            result.extend(&bytes[at..next]);
        }
        at = next;
    }
    assert!(result.len() + 20 < bytes.len(), "no section {name}");
    let hash = psp_core::crypto::sha1::sha1(&result);
    result.extend(hash);
    result
}
