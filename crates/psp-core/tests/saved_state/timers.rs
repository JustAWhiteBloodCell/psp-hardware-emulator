use crate::device::{check, write};
use psp_core::{
    clock::Clock, clock_ratio::ClockRatio, device::Device, pwm::Pwm, system_timers::SystemTimers,
};

/// The alarm rings in one of the waits of the check.
#[test]
fn the_clock_of_the_kernel_continues() {
    let mut clock = Clock::default();
    write(&mut clock, &[(0x0C, 1), (0x08, 48), (0x00, 5), (0x04, 300)]);
    // This time leaves a remainder in the clock rate.
    clock.advance(22_201);
    check(0x14, Clock::default, clock);
}

#[test]
fn an_active_alarm_stays_active() {
    let mut clock = Clock::default();
    write(&mut clock, &[(0x0C, 1), (0x08, 48), (0x04, 3)]);
    clock.advance(2000);
    assert_ne!(clock.interrupts(), 0);
    check(0x14, Clock::default, clock);
}

/// Each timer has a different period. Two of them expired, and one is off.
#[test]
fn the_system_timers_continue() {
    const ON: u32 = 3 << 22;
    const RESET: u32 = 1 << 31;
    let mut timers = SystemTimers::default();
    for (base, limit, flags) in [(0x00, 999, ON), (0x10, 77, ON), (0x20, 5, 0)] {
        let rate = [(base + 0x08, 3), (base + 0x0C, 7)];
        write(&mut timers, &rate);
        write(&mut timers, &[(base, RESET | limit), (base, flags | limit)]);
    }
    timers.advance(1001);
    assert_ne!(timers.interrupts(), 0);
    check(0x140, SystemTimers::default, timers);
}

#[test]
fn the_clock_ratio_keeps_its_warnings() {
    let mut ratio = ClockRatio::default();
    write(
        &mut ratio,
        &[(0, 0x0003_0002), (4, 0x0001_0003), (4, 0x0001_0003)],
    );
    assert_eq!(ratio.warnings()[1].count, 2);
    check(8, ClockRatio::default, ratio);
}

/// A device can have a full list, and the last entry then counts all others.
#[test]
fn a_full_list_of_warnings_is_correct() {
    let mut ratio = ClockRatio::default();
    for denominator in 2..100 {
        write(&mut ratio, &[(4, 1 << 16 | denominator)]);
    }
    check(8, ClockRatio::default, ratio);
}

#[test]
fn the_pwm_keeps_its_channels() {
    let mut pwm = Pwm::default();
    for base in [0x00, 0x20, 0x40] {
        let value = base + 1;
        write(
            &mut pwm,
            &[
                (base, value & 0x3F),
                (base + 4, 1),
                (base + 0x10, value),
                (base + 0x14, value + 1),
            ],
        );
    }
    check(0x60, Pwm::default, pwm);
}
