//! The evidence for each value is in docs/hardware/fpu.md.

mod fpu_program;
use fpu_program::*;
use psp_core::fpu::{Action, Fpu, Stop};

const ONE: u32 = 0x3F80_0000;
const LARGEST: u32 = 0x7F7F_FFFF;
const QUIET_NAN: u32 = 0x7FC0_0000;
const SIGNALING_NAN: u32 = 0x7FBF_FFFF;
const CONDITION: u32 = 1 << 23;
const DIVIDE_BY_ZERO_ENABLE: u32 = 1 << 10;

#[test]
fn control_register_values() {
    let mut fpu = Fpu::new();
    assert_eq!(read_control(&mut fpu, 0), 0x3351);
    assert_eq!(
        fpu.execute(transfer(6, 0), 0xDEAD_BEEF),
        Ok(Action::Continue)
    );
    assert_eq!(read_control(&mut fpu, 0), 0x3351);
    for register in [25, 26, 27, 28] {
        assert_eq!(read_control(&mut fpu, register), 0);
    }
}

#[test]
fn status_register_keeps_only_the_bits_that_exist() {
    for (written, read) in [
        (0x0000_0003, 0x0000_0003),
        (0x0000_007C, 0x0000_007C),
        (0x0000_0F80, 0x0000_0F80),
        (0x0001_F000, 0x0001_F000),
        (0x0100_0000, 0x0100_0000),
        (0x0080_0000, 0x0080_0000),
        (0xFE7C_0000, 0),
    ] {
        assert_eq!(read_control(&mut with_control(written), 31), read);
    }
}

fn status_after(function: u32, a: u32, b: u32) -> u32 {
    let mut fpu = Fpu::new();
    fpu.set_register(0, a);
    fpu.set_register(1, b);
    fpu.execute(single(function), 0).unwrap();
    read_control(&mut fpu, 31)
}

#[test]
fn arithmetic_records_its_exceptions() {
    assert_eq!(status_after(SQRT, 0xBF80_0000, 0), 0x0001_0040);
    assert_eq!(status_after(DIV, 0, 0), 0x0001_0040);
    assert_eq!(status_after(MUL, SIGNALING_NAN, SIGNALING_NAN), 0x0001_0040);
    assert_eq!(status_after(MUL, LARGEST, LARGEST), 0x0000_5014);
    assert_eq!(status_after(DIV, ONE, LARGEST), 0x0000_300C);
    assert_eq!(status_after(DIV, ONE, 0x4040_0000), 0x0000_1004);
    // 24 bits round this product to a normal number, so it is not an underflow.
    assert_eq!(status_after(MUL, 0x3F80_0001, 0x007F_FFFF), 0x0000_1004);
    assert_eq!(status_after(DIV, ONE, 0), 0x0000_8020);
    assert_eq!(status_after(TRUNC_W, 0x3FC0_0000, 0), 0x0000_1004);
    assert_eq!(status_after(TRUNC_W, QUIET_NAN, 0), 0x0001_0040);
}

#[test]
fn an_exact_result_clears_the_cause_and_keeps_the_flags() {
    let mut fpu = with_control(0x0001_F07C);
    fpu.execute(single(ADD), 0).unwrap();
    assert_eq!(read_control(&mut fpu, 31), 0x0000_007C);
}

#[test]
fn an_enabled_exception_keeps_the_destination_and_the_flags() {
    let mut fpu = with_control(DIVIDE_BY_ZERO_ENABLE);
    fpu.set_register(0, ONE);
    fpu.set_register(2, 7);
    assert_eq!(fpu.execute(single(DIV), 0), Err(Stop::Exception));
    assert_eq!(fpu.register(2), 7);
    assert_eq!(
        read_control(&mut fpu, 31),
        0x0000_8000 | DIVIDE_BY_ZERO_ENABLE
    );
}

/// The fast path of the CPU uses this, and then `Cpu::step` does the instruction again.
#[test]
fn an_attempt_that_is_not_complete_changes_nothing() {
    let status = 0x0000_1004 | DIVIDE_BY_ZERO_ENABLE;
    let mut fpu = with_control(status);
    fpu.set_register(0, ONE);
    fpu.set_register(2, 7);
    for instruction in [single(DIV), single(0x3F & !0x10)] {
        assert_eq!(fpu.try_execute(instruction, 0), None);
        assert_eq!(fpu.register(2), 7);
        assert_eq!(read_control(&mut fpu, 31), status);
    }
    assert_eq!(fpu.try_execute(single(ADD), 0), Some(Action::Continue));
    assert_eq!(fpu.register(2), ONE);
}

#[test]
fn a_write_can_start_an_exception() {
    let mut fpu = Fpu::new();
    let divide_by_zero = 0x8000 | DIVIDE_BY_ZERO_ENABLE;
    assert_eq!(
        write_control(&mut fpu, divide_by_zero),
        Err(Stop::Exception)
    );
    assert_eq!(read_control(&mut fpu, 31), divide_by_zero);
    assert_eq!(write_control(&mut fpu, 1 << 17), Err(Stop::Exception));
}

/// Bit N of the result is the condition after the comparison N.
fn comparisons(a: u32, b: u32) -> u32 {
    (0..16).fold(0, |results, number| {
        let mut fpu = Fpu::new();
        fpu.set_register(0, a);
        fpu.set_register(1, b);
        fpu.execute(single(COMPARE + number), 0).unwrap();
        results | (read_control(&mut fpu, 31) & CONDITION) >> 23 << number
    })
}

#[test]
fn comparisons_for_each_relation() {
    assert_eq!(comparisons(0x0000_0001, 0x007F_FFFF), 0xF0F0, "less");
    assert_eq!(
        comparisons(0x8000_0001, 0),
        0xF0F0,
        "a negative denormal is less than zero"
    );
    assert_eq!(comparisons(ONE, ONE), 0xCCCC, "equal");
    assert_eq!(
        comparisons(0, 0x8000_0000),
        0xCCCC,
        "the two zeros are equal"
    );
    assert_eq!(comparisons(ONE, 0xC000_0000), 0, "greater");
    assert_eq!(
        comparisons(0xC000_0000, 0xBF80_0000),
        0xF0F0,
        "two negative values"
    );
    assert_eq!(comparisons(QUIET_NAN, ONE), 0xAAAA, "NaN first");
    assert_eq!(comparisons(ONE, QUIET_NAN), 0xAAAA, "NaN second");
}

/// Regression: `c.eq.s` started an exception that a console does not start.
#[test]
fn only_the_last_8_comparisons_report_a_quiet_nan() {
    const INVALID_ENABLE: u32 = 1 << 11;
    for number in 0..8 {
        let mut fpu = with_control(INVALID_ENABLE);
        fpu.set_register(0, QUIET_NAN);
        fpu.set_register(1, QUIET_NAN);
        assert_eq!(
            fpu.execute(single(COMPARE + number), 0),
            Ok(Action::Continue)
        );
        let status = read_control(&mut fpu, 31);
        assert_eq!(status & !CONDITION, INVALID_ENABLE);
    }
    for number in 8..16 {
        let status = status_after(COMPARE + number, QUIET_NAN, ONE);
        assert_eq!(status & !CONDITION, 0x0001_0040);
    }
}

#[test]
fn all_comparisons_report_a_signaling_nan() {
    for number in 0..16 {
        let status = status_after(COMPARE + number, ONE, SIGNALING_NAN);
        assert_eq!(status & !CONDITION, 0x0001_0040);
    }
}

#[test]
fn arithmetic_does_not_report_a_quiet_nan() {
    for function in [ADD, SUB, MUL, DIV, SQRT, ABS, NEG] {
        assert_eq!(status_after(function, QUIET_NAN, ONE), 0, "{function}");
    }
}

#[test]
fn abs_and_neg_are_arithmetic_and_mov_is_not() {
    for function in [ABS, NEG] {
        assert_eq!(status_after(function, SIGNALING_NAN, 0), 0x0001_0040);
    }
    assert_eq!(status_after(MOV, SIGNALING_NAN, 0), 0);
}

#[test]
fn an_exact_denormal_result_is_an_underflow_only_with_the_enable_bit() {
    const SMALLEST_NORMAL: u32 = 0x0080_0000;
    const HALF: u32 = 0x3F00_0000;
    assert_eq!(status_after(MUL, SMALLEST_NORMAL, HALF), 0);

    let mut fpu = with_control(1 << 8);
    fpu.set_register(0, SMALLEST_NORMAL);
    fpu.set_register(1, HALF);
    assert_eq!(fpu.execute(single(MUL), 0), Err(Stop::Exception));
}

#[test]
fn branches_use_the_condition() {
    for (control, taken) in [
        (0, [true, false, true, false]),
        (CONDITION, [false, true, false, true]),
    ] {
        let mut fpu = with_control(control);
        for (branch_type, taken) in (0..4).zip(taken) {
            let likely = branch_type >= 2;
            let action = Action::Branch { taken, likely };
            assert_eq!(fpu.execute(branch(branch_type), 0), Ok(action));
        }
    }
}

#[test]
fn moves_between_the_cpu_and_the_fpu_do_not_change_the_bits() {
    let mut fpu = Fpu::new();
    assert_eq!(
        fpu.execute(transfer(4, 31), 0x7F80_0001),
        Ok(Action::Continue)
    );
    assert_eq!(fpu.register(31), 0x7F80_0001);
    assert_eq!(
        fpu.execute(transfer(0, 31), 0),
        Ok(Action::WriteCpuRegister(0x7F80_0001))
    );
}

#[test]
fn unknown_instructions_stop() {
    let mut fpu = Fpu::new();
    let double_add = single(ADD) + (1 << 21);
    for instruction in [
        single(0x08),
        double_add,
        branch(4),
        transfer(1, 0),
        transfer(2, 1),
        transfer(6, 25),
    ] {
        assert_eq!(
            fpu.execute(instruction, 0),
            Err(Stop::Unknown),
            "{instruction:08x}"
        );
    }
}
