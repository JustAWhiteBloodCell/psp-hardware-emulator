use psp_core::{clock::Clock, device::Device, fault::Fault, memory::Memory};

const COUNT: u32 = 0x00;
const ALARM: u32 = 0x04;
const DIVISOR: u32 = 0x08;
const MULTIPLIER: u32 = 0x0C;
const UNKNOWN: u32 = 0x10;

const CYCLES_PER_MICROSECOND: u32 = 222;
const INTERRUPT: u64 = 1 << 19;

struct Bench(Clock, Memory);

impl Bench {
    /// Does the same writes as the thread manager of firmware 1.50.
    fn started() -> Self {
        let mut bench = Self(Clock::default(), Memory::new([0; 0x1000]));
        for (offset, value) in [(MULTIPLIER, 1), (DIVISOR, 48), (UNKNOWN, 0)] {
            bench.write(offset, value).unwrap();
        }
        bench
    }

    fn write(&mut self, offset: u32, value: u32) -> Result<(), Fault> {
        self.0.write(offset, value, &mut self.1)
    }

    fn wait(&mut self, microseconds: u32) {
        self.0.advance(microseconds * CYCLES_PER_MICROSECOND);
    }
}

#[test]
fn it_counts_microseconds() {
    let mut bench = Bench::started();
    bench.wait(1000);
    assert_eq!(bench.0.read(COUNT), Ok(1000));
}

#[test]
fn small_steps_give_the_same_time_as_one_large_step() {
    let mut bench = Bench::started();
    for _ in 0..1000 * CYCLES_PER_MICROSECOND {
        bench.0.advance(1);
    }
    assert_eq!(bench.0.read(COUNT), Ok(1000));
}

#[test]
fn it_does_not_count_before_the_program_sets_the_rate() {
    let mut clock = Clock::default();
    clock.advance(1000 * CYCLES_PER_MICROSECOND);
    assert_eq!(clock.read(COUNT), Ok(0));
}

#[test]
fn the_alarm_is_active_until_the_program_sets_a_new_one() {
    let mut bench = Bench::started();
    bench.write(ALARM, 100).unwrap();
    bench.wait(99);
    assert_eq!(bench.0.interrupts(), 0);
    bench.wait(5);
    assert_eq!(bench.0.interrupts(), INTERRUPT);
    bench.write(ALARM, 200).unwrap();
    assert_eq!(bench.0.interrupts(), 0);
    assert_eq!(bench.0.read(ALARM), Ok(200));
}

#[test]
fn the_alarm_operates_when_the_count_starts_again_at_zero() {
    let mut bench = Bench::started();
    bench.write(COUNT, u32::MAX - 4).unwrap();
    bench.write(ALARM, 5).unwrap();
    bench.wait(9);
    assert_eq!(bench.0.interrupts(), 0);
    bench.wait(1);
    assert_eq!(bench.0.read(COUNT), Ok(5));
    assert_eq!(bench.0.interrupts(), INTERRUPT);
}

#[test]
fn unknown_operations_are_faults() {
    let mut bench = Bench::started();
    let unsupported = |what, value| {
        Err(Fault::Unsupported {
            device: "clock",
            what,
            value,
        })
    };
    assert_eq!(bench.write(UNKNOWN, 1), unsupported("value for 0x10", 1));
    assert_eq!(bench.write(DIVISOR, 0), unsupported("divisor", 0));
    let register = Fault::Register {
        device: "clock",
        offset: 0x14,
    };
    assert_eq!(bench.0.read(0x14), Err(register));
}
