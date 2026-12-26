//! The number of instructions in each tick. See docs/design.md#ticks

use psp_core::cpu_clock::{CpuClock, Pace, Ratio, UsualClock};

/// 333 MHz, 190 MHz, the idle speed of 6.61, and two other fractions.
const SPEEDS: [Ratio; 6] = [
    Ratio::ONE,
    Ratio::new(3, 2),
    Ratio::new(6, 7),
    Ratio::new(3, 512),
    Ratio::new(3 * 341, 2 * 511),
    Ratio::new(7, 2),
];

fn clock(speed: Ratio) -> CpuClock {
    let mut clock = CpuClock::default();
    clock.set_speed(speed);
    clock
}

/// The slow reference: the instructions of each tick.
fn ticks(speed: Ratio, count: usize) -> Vec<u32> {
    let mut clock = clock(speed);
    (0..count).map(|_| clock.skip_ticks(1)).collect()
}

#[test]
fn no_time_is_lost_in_many_ticks() {
    for speed in SPEEDS {
        let count = 10 * speed.denominator;
        let total: u32 = ticks(speed, count as usize).iter().sum();
        assert_eq!(total, 10 * speed.numerator, "{speed:?}");
        assert_eq!(clock(speed).skip_ticks(count), total, "{speed:?}");
    }
}

#[test]
fn the_instructions_end_in_the_same_ticks_as_with_single_ticks() {
    for speed in SPEEDS {
        let expected = ticks(speed, 20_000);
        for part in [1, 2, 3, 5, 100] {
            let mut clock = clock(speed);
            let (mut tick, mut done) = (0, 0);
            while tick < 1500 {
                tick += clock.count(part) as usize;
                done += part;
                let complete: u32 = expected[..tick].iter().sum();
                let is_open = clock.is_in_tick();
                assert!(complete <= done, "{speed:?}, {part}");
                assert_eq!(is_open, complete != done, "{speed:?}, {part}");
                assert!(done <= complete + expected[tick], "{speed:?}, {part}");
            }
        }
    }
}

#[test]
fn the_limits_agree_with_the_ticks() {
    for speed in SPEEDS {
        for start in 0..20 {
            let mut clock = clock(speed);
            clock.skip_ticks(start);
            for instructions in [0, 1, 2, 9] {
                let ticks = clock.ticks_with(instructions);
                assert!(clock.instructions_in(ticks) <= instructions);
                assert!(clock.instructions_in(ticks + 1) > instructions);
            }
            let empty = clock.ticks_with(0);
            assert_eq!(clock.go_to_instruction(), empty, "{speed:?}");
            assert!(clock.is_in_tick());
        }
    }
}

#[test]
fn large_numbers_have_a_limit() {
    let fast = clock(Ratio::new(3, 2));
    assert_eq!(fast.instructions_in(u32::MAX), u32::MAX);
    let slow = clock(Ratio::new(3, 512));
    assert_eq!(slow.ticks_with(u32::MAX), u32::MAX);
}

/// The time to the next instruction stays almost the same.
#[test]
fn a_change_of_the_speed_keeps_the_part_of_the_instruction() {
    let mut clock = clock(Ratio::new(1, 256));
    assert_eq!(clock.skip_ticks(128), 0);
    clock.set_speed(Ratio::new(1, 100));
    assert_eq!(clock.ticks_with(0), 49, "half of the instruction");
}

/// Each change rounds the remainder down, so it can lose less than one unit of the new speed.
#[test]
fn many_changes_lose_less_than_one_unit_each() {
    const CHANGES: u64 = 10_000;
    const TICKS: u32 = 7;
    let speeds = [Ratio::new(3, 512), Ratio::new(1533, 1022)];
    let mut clock = CpuClock::default();
    let mut total = 0;
    for speed in speeds.iter().cycle().take(CHANGES as usize) {
        clock.set_speed(*speed);
        total += u64::from(clock.skip_ticks(TICKS));
    }
    let units = 512 * 1022;
    let pair = u64::from(TICKS) * (3 * 1022 + 1533 * 512);
    let exact = CHANGES / 2 * pair;
    assert!(total * units <= exact, "no time is invented");
    let lost = exact - total * units;
    let limit = CHANGES / 2 * (1022 + 512) + units;
    assert!(lost < limit, "{lost} of {units}, and the limit is {limit}");
}

/// The machine uses `UsualClock` for a clock with this speed.
#[test]
fn the_usual_clock_agrees_with_a_ratio_of_one() {
    let mut clock = clock(Ratio::new(511, 511));
    assert!(clock.is_usual());
    let usual = &mut UsualClock;
    for number in [1, 2, 7, 1000, u32::MAX] {
        assert_eq!(clock.instructions_in(number), usual.instructions_in(number));
        assert_eq!(clock.count(number), usual.count(number));
        assert_eq!(clock.go_to_instruction(), usual.go_to_instruction());
        assert_eq!(clock.count(1), usual.count(1));
        assert!(!clock.is_in_tick());
    }
}
