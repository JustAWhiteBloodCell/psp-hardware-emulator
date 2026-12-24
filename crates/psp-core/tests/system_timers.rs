use psp_core::{device::Device, fault::Fault, memory::Memory, system_timers::SystemTimers};

/// Timer 2 is at 0x20.
const TIMER: u32 = 0x20;
const CONTROL: u32 = TIMER;
const REMAINING: u32 = TIMER + 0x04;
const MULTIPLIER: u32 = TIMER + 0x08;
const DIVISOR: u32 = TIMER + 0x0C;
const CONTROL_COPY: u32 = TIMER + 0x100;

const INTERRUPT_ENABLE: u32 = 1 << 22;
const COUNT_ENABLE: u32 = 1 << 23;
const RESET: u32 = 1 << 31;
const ONE_EXPIRATION: u32 = 1 << 24;
const INTERRUPT: u64 = 1 << 17;

/// 222 cycles of the CPU are 48 cycles of the timer clock.
const CPU_CYCLES: u32 = 222;
const TIMER_CYCLES: u32 = 48;
const LIMIT: u32 = TIMER_CYCLES - 1;

struct Bench(SystemTimers, Memory);

impl Bench {
    fn new() -> Self {
        Self(SystemTimers::default(), Memory::new([0; 0x1000]))
    }

    fn write(&mut self, offset: u32, value: u32) {
        self.0.write(offset, value, &mut self.1).unwrap();
    }

    /// Start with a period of 48 timer cycles.
    fn start(&mut self, flags: u32) {
        self.write(CONTROL, RESET);
        self.write(CONTROL, flags | COUNT_ENABLE | LIMIT);
    }
}

#[test]
fn the_counter_goes_down_from_the_limit() {
    let mut bench = Bench::new();
    bench.start(RESET);
    assert_eq!(bench.0.read(REMAINING), Ok(LIMIT));
    bench.0.advance(CPU_CYCLES / 2);
    assert_eq!(bench.0.read(REMAINING), Ok(LIMIT - TIMER_CYCLES / 2));
}

#[test]
fn a_timer_that_is_not_enabled_does_not_count() {
    let mut bench = Bench::new();
    bench.write(CONTROL, RESET | LIMIT);
    bench.0.advance(CPU_CYCLES);
    assert_eq!(bench.0.read(REMAINING), Ok(LIMIT));
}

#[test]
fn an_expiration_is_active_until_the_program_reads_the_control_register() {
    let mut bench = Bench::new();
    bench.start(RESET | INTERRUPT_ENABLE);
    bench.0.advance(2 * CPU_CYCLES);
    assert_eq!(bench.0.interrupts(), INTERRUPT);

    let control = INTERRUPT_ENABLE | COUNT_ENABLE | LIMIT | (2 * ONE_EXPIRATION);
    assert_eq!(bench.0.read(CONTROL_COPY), Ok(control));
    assert_eq!(bench.0.interrupts(), INTERRUPT);
    assert_eq!(bench.0.read(CONTROL), Ok(control));
    assert_eq!(bench.0.interrupts(), 0);
    assert_eq!(bench.0.read(CONTROL), Ok(control - 2 * ONE_EXPIRATION));
}

#[test]
fn a_timer_without_an_enabled_interrupt_only_counts_its_expirations() {
    let mut bench = Bench::new();
    bench.start(RESET);
    bench.0.advance(CPU_CYCLES);
    assert_eq!(bench.0.interrupts(), 0);
    assert_eq!(
        bench.0.read(CONTROL),
        Ok(COUNT_ENABLE | LIMIT | ONE_EXPIRATION)
    );
}

#[test]
fn the_prescale_changes_the_rate() {
    let mut bench = Bench::new();
    bench.write(MULTIPLIER, 1);
    bench.write(DIVISOR, 12);
    bench.start(RESET);
    bench.0.advance(CPU_CYCLES);
    assert_eq!(bench.0.read(REMAINING), Ok(LIMIT - 4));
}

#[test]
fn an_unknown_register_is_a_fault() {
    let mut bench = Bench::new();
    let fault = |offset| {
        Err(Fault::Register {
            device: "system timers",
            offset,
        })
    };
    assert_eq!(bench.0.read(0x40), fault(0x40));
    assert_eq!(bench.0.read(0x104), fault(0x104));
    let copy = bench.0.write(CONTROL_COPY, 0, &mut bench.1);
    assert_eq!(copy, fault(CONTROL_COPY).map(|_: u32| ()));
}

#[test]
fn a_divisor_of_zero_is_a_fault() {
    let mut bench = Bench::new();
    let fault = Fault::Unsupported {
        device: "system timers",
        what: "divisor",
        value: 0,
    };
    let result = bench.0.write(DIVISOR, 0, &mut bench.1);
    assert_eq!(result, Err(fault));
}
