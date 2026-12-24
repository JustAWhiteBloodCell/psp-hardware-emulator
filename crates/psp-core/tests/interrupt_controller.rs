use psp_core::{
    device::Device, fault::Fault, interrupt_controller::InterruptController, memory::Memory,
};

const ACTIVE: u32 = 0x00;
const FLAGS: u32 = 0x04;
const MASK: u32 = 0x08;
/// The second bank has interrupts 32 to 63.
const BANK_2: u32 = 0x10;

const NAND: u64 = 1 << 20;
const VERTICAL_BLANK: u64 = 1 << 30;
const MEMORY_STICK: u64 = 1 << 60;

struct Bench(InterruptController, Memory);

impl Bench {
    fn new() -> Self {
        Self(InterruptController::default(), Memory::new([0; 0x1000]))
    }

    fn write(&mut self, offset: u32, value: u32) -> Result<(), Fault> {
        self.0.write(offset, value, &mut self.1)
    }

    fn read(&mut self, offset: u32) -> u32 {
        self.0.read(offset).unwrap()
    }
}

#[test]
fn only_an_enabled_interrupt_reaches_the_cpu() {
    let mut bench = Bench::new();
    bench.0.set_lines(NAND);
    assert!(!bench.0.is_active());
    assert_eq!((bench.read(FLAGS), bench.read(ACTIVE)), (1 << 20, 0));

    bench.write(MASK, 1 << 20).unwrap();
    assert!(bench.0.is_active());
    assert_eq!(bench.read(ACTIVE), 1 << 20);
    assert_eq!(bench.read(MASK), 1 << 20);

    bench.0.set_lines(0);
    assert!(!bench.0.is_active());
}

#[test]
fn the_second_bank_has_the_interrupts_from_32() {
    let mut bench = Bench::new();
    bench.0.set_lines(MEMORY_STICK);
    bench.write(BANK_2 + MASK, 1 << 28).unwrap();
    assert!(bench.0.is_active());
    assert_eq!(bench.read(ACTIVE), 0);
    assert_eq!(bench.read(BANK_2 + ACTIVE), 1 << 28);
    assert_eq!(bench.read(BANK_2 + FLAGS), 1 << 28);
}

#[test]
fn a_held_interrupt_stays_until_the_program_clears_it() {
    let mut bench = Bench::new();
    bench.write(MASK, 1 << 30).unwrap();
    bench.0.set_lines(VERTICAL_BLANK);
    bench.0.set_lines(0);
    assert!(bench.0.is_active());
    bench.write(ACTIVE, 1 << 30).unwrap();
    assert!(!bench.0.is_active());
}

#[test]
fn a_held_interrupt_starts_again_only_when_its_line_starts_again() {
    let mut bench = Bench::new();
    bench.write(MASK, 1 << 30).unwrap();
    bench.0.set_lines(VERTICAL_BLANK);
    bench.write(ACTIVE, 1 << 30).unwrap();
    bench.0.set_lines(VERTICAL_BLANK);
    assert!(!bench.0.is_active());
    bench.0.set_lines(0);
    bench.0.set_lines(VERTICAL_BLANK);
    assert!(bench.0.is_active());
}

#[test]
fn unknown_operations_are_faults() {
    let mut bench = Bench::new();
    let clear = |value| {
        Err(Fault::Unsupported {
            device: "interrupt controller",
            what: "clear value",
            value,
        })
    };
    assert_eq!(bench.write(ACTIVE, 1 << 20), clear(1 << 20));
    assert_eq!(bench.write(BANK_2 + ACTIVE, 1), clear(1));
    for offset in [0x0C, 0x20, 0x28] {
        let fault = Fault::Register {
            device: "interrupt controller",
            offset,
        };
        assert_eq!(bench.0.read(offset), Err(fault));
        assert_eq!(bench.write(offset, 0), Err(fault));
    }
}
