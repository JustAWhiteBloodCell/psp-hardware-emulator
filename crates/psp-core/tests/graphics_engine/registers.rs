use super::*;

const RESET: u32 = 0x000;
const COMMANDS: u32 = 0x800;
const BONES: u32 = 0xC00;
const PROJECTION: u32 = 0xDE0;
const GE_INTERRUPT: u64 = 1 << 25;

const SIGNAL_CAUSE: u32 = 1;
const END_CAUSE: u32 = 2;
const FINISH_CAUSE: u32 = 4;

#[test]
fn an_enabled_cause_makes_the_interrupt() {
    let mut bench = Bench::new();
    bench.run(&[FINISH, END]).unwrap();
    assert_eq!(bench.read(CAUSES), FINISH_CAUSE | END_CAUSE);
    assert_eq!(bench.engine.interrupts(), 0);
    bench.write(ENABLE, FINISH_CAUSE).unwrap();
    assert_eq!(bench.engine.interrupts(), GE_INTERRUPT);
}

#[test]
fn an_acknowledged_cause_is_not_active() {
    let mut bench = Bench::new();
    bench.write(ENABLE, 0xE).unwrap();
    bench.run(&[FINISH, END]).unwrap();
    bench.write(ACKNOWLEDGE, FINISH_CAUSE).unwrap();
    assert_eq!(bench.read(CAUSES), END_CAUSE);
    assert_eq!(bench.engine.interrupts(), GE_INTERRUPT);
    bench.write(ACKNOWLEDGE, END_CAUSE).unwrap();
    assert_eq!(bench.engine.interrupts(), 0);
}

#[test]
fn one_register_enables_causes_and_one_disables_them() {
    let mut bench = Bench::new();
    bench.write(ENABLE, SIGNAL_CAUSE | END_CAUSE).unwrap();
    bench.write(ENABLE, FINISH_CAUSE).unwrap();
    assert_eq!(bench.read(ENABLE), 7);
    bench.write(DISABLE, SIGNAL_CAUSE).unwrap();
    assert_eq!(bench.read(ENABLE), 6);
}

#[test]
fn an_unknown_cause_is_a_fault() {
    let mut bench = Bench::new();
    for register in [ENABLE, DISABLE, ACKNOWLEDGE] {
        assert!(bench.write(register, 0x10).is_err(), "{register:#x}");
    }
}

#[test]
fn a_signal_is_a_cause() {
    let mut bench = Bench::new();
    bench.run(&[0x0E12_3456, END]).unwrap();
    assert_eq!(bench.read(CAUSES), SIGNAL_CAUSE | END_CAUSE);
}

#[test]
fn a_reset_stops_the_list_and_keeps_the_commands() {
    let mut bench = Bench::new();
    bench.write(ENABLE, 0xE).unwrap();
    bench.run(&[0x9B00_0001, FINISH, END]).unwrap();
    bench.write(RESET, 1).unwrap();
    assert_eq!(bench.read(RESET), 0);
    assert_eq!((bench.read(CAUSES), bench.read(ENABLE)), (0, 0));
    assert_eq!(bench.read(COMMANDS + 0x9B * 4), 0x9B00_0001);
}

#[test]
fn each_command_has_a_register() {
    let mut bench = Bench::new();
    assert_eq!(bench.read(COMMANDS + 0xFF * 4), 0xFF00_0000);
    bench.run(&[0x9C12_3456, END | 0x77]).unwrap();
    assert_eq!(bench.read(COMMANDS + 0x9C * 4), 0x9C12_3456);
    assert_eq!(bench.read(COMMANDS + 0x0C * 4), 0x0C00_0077);
}

#[test]
fn a_matrix_command_moves_to_the_next_value() {
    let mut bench = Bench::new();
    let list = [
        0x2A00_005F,
        0x2B12_3456,
        0x3E00_0002,
        0x3F00_0001,
        0x3F00_0002,
        END,
    ];
    bench.run(&list).unwrap();
    assert_eq!(bench.read(BONES + 95 * 4), 0x12_3456);
    assert_eq!(bench.read(PROJECTION + 2 * 4), 1);
    assert_eq!(bench.read(PROJECTION + 3 * 4), 2);
    assert_eq!(bench.read(COMMANDS + 0x3E * 4), 0x3E00_0004);
}

#[test]
fn a_matrix_value_after_the_last_one_is_a_fault() {
    for (number, last) in [(0x2A, 95), (0x3A, 11), (0x3C, 11), (0x3E, 15), (0x40, 11)] {
        let mut bench = Bench::new();
        let (select, value) = (number << 24 | last, (number + 1) << 24);
        bench.run(&[select, value, END]).unwrap();
        assert!(bench.run(&[select, value, value, END]).is_err());
    }
}

#[test]
fn the_graphics_memory_has_2_mib() {
    let mut bench = Bench::new();
    assert_eq!(bench.read(0x008), 2048);
    bench.write(0x400, 4).unwrap();
    assert_eq!(bench.read(0x400), 4);
    assert!(bench.write(0x400, 2).is_err());
}

#[test]
fn the_geometry_clock_has_one_bit() {
    let mut bench = Bench::new();
    bench.write(0x200, 1).unwrap();
    assert_eq!(bench.read(0x200), 1);
    assert!(bench.write(0x200, 2).is_err());
}

#[test]
fn an_unknown_register_is_a_fault() {
    let mut bench = Bench::new();
    for offset in [0x00C, 0x104, 0x12C, 0x314, 0x7FC, 0xE50, 0xFFC] {
        assert!(bench.engine.read(offset).is_err(), "read {offset:#x}");
        assert!(bench.write(offset, 0).is_err(), "write {offset:#x}");
    }
    for read_only in [0x008, 0x300, CAUSES, COMMANDS, BONES] {
        assert!(bench.write(read_only, 0).is_err(), "write {read_only:#x}");
    }
}
