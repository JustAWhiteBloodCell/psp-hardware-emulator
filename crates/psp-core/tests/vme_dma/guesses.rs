//! The operations that are a guess. The run gives a result only if all possible functions agree.
//! See docs/hardware/vme.md#what-the-uses-tell-about-the-operations

use super::{
    Chip,
    run::{BACK, FRONT, OUTPUT, TABLES, elements, field},
};
use psp_core::{fault::Fault, warning::Warning};

const LARGEST: i32 = 0x7F_FFFF;
const LOWEST: i32 = -LARGEST - 1;

/// One turn of this operation in element 0.
fn run(code: u32, front: i32, back: i32) -> (Chip, Result<(), Fault>) {
    let mut chip = Chip::new();
    chip.put(0, &[back]);
    chip.put(TABLES, &[front]);
    chip.configure(&elements(0x8000));
    chip.separate_buffers();
    for (offset, value) in [
        (0, 0x0200_0000 | code << 12),
        (FRONT, 0x8000_0000),
        (BACK, 0x8000_0000),
        (OUTPUT, 0x8006_0040),
    ] {
        chip.set(offset, value);
    }
    let result = chip.run_configuration();
    (chip, result)
}

/// Each case has a front input, a back input and the result.
fn check(code: u32, cases: &[(i32, i32, i32)]) {
    for &(front, back, expected) in cases {
        let (mut chip, result) = run(code, front, back);
        assert_eq!(result, Ok(()), "{code:#x} {front} {back}");
        assert_eq!(chip.words(0x40), [expected], "{code:#x} {front} {back}");
    }
}

fn check_faults(code: u32, reason: &'static str, cases: &[(i32, i32)]) {
    for &(front, back) in cases {
        let fault = Fault::Inputs {
            device: "VME configuration",
            operation: code,
            reason,
            front: front.cast_unsigned(),
            back: back.cast_unsigned(),
        };
        let (_, result) = run(code, front, back);
        assert_eq!(result, Err(fault), "{code:#x} {front} {back}");
    }
}

#[test]
fn a_magnitude_has_no_sign() {
    check(
        0x1C4,
        &[
            (9, 5, 5),
            (9, -5, 5),
            (9, 0, 0),
            (9, 1 - LARGEST, LARGEST - 1),
        ],
    );
    check_faults(0x1C4, "the largest result", &[(0, LOWEST)]);
}

#[test]
fn a_guess_gives_one_warning() {
    let (mut chip, _) = run(0x1C4, 0, 5);
    let warning = |count| Warning {
        device: "VME DMA",
        what: "the result is a guess for the VME operation".into(),
        value: 0x1C4,
        count,
    };
    assert_eq!(chip.engine.warnings(), [warning(1)]);
    chip.select_other();
    chip.run_configuration().unwrap();
    assert_eq!(chip.engine.warnings(), [warning(2)]);
}

/// The program uses these operations only without a constant, a shift and a limit.
#[test]
fn a_guess_has_no_other_field() {
    for (offset, value) in [(0, 0x021C_4C00), (0x20, 1), (0x24, 1)] {
        let mut chip = Chip::new();
        chip.configure(&elements(0x1C4 << 12));
        chip.set(offset, value);
        assert_eq!(chip.run_configuration(), field("a bit", offset, value));
    }
}

#[test]
fn the_fault_tells_the_inputs() {
    let fault = Fault::Inputs {
        device: "VME configuration",
        operation: 0x0A8,
        reason: "the rounding",
        front: 1,
        back: 7,
    };
    let text = "VME configuration does not know the rounding of the operation 0xa8 \
                for the front input 0x1 and the back input 0x7";
    assert_eq!(fault.to_string(), text);
}

/// With a larger front input, the front input alone is also possible.
#[test]
fn the_smaller_input_is_the_front_one() {
    check(0x148, &[(3, 22, 3), (22, 22, 22), (0, 0, 0), (-5, -3, -5)]);
    let reason = "the function";
    check_faults(0x148, reason, &[(30, 22), (-1, 22), (3, -1)]);
}

/// The highest bit that the shift removes is 0, so a rounding changes nothing.
#[test]
fn a_shift_to_the_right_uses_the_front_input() {
    check(
        0x0A8,
        &[(0, 7, 7), (1, 6, 3), (2, 5, 1), (22, 5, 0), (3, 0, 0)],
    );
    let reason = "the rounding or the sign";
    check_faults(
        0x0A8,
        reason,
        &[(1, 7), (1, -8), (22, 1 << 21), (-1, 8), (64, 8)],
    );
    // A rotation puts the lowest bit into the result.
    check_faults(0x0A8, reason, &[(48, 1)]);
}

#[test]
fn a_shift_to_the_left_uses_the_front_input() {
    check(
        0x0A0,
        &[
            (0, 7, 7),
            (1, -7, -14),
            (22, 1, 1 << 22),
            (23, -1, LOWEST),
            (22, 0, 0),
        ],
    );
    let reason = "the rule for large results";
    check_faults(0x0A0, reason, &[(2, 1 << 22), (23, 1), (-1, 8), (63, 1)]);
}

/// One input is 0 or has all bits 1 in the program.
#[test]
fn a_mask_selects_an_input() {
    check(
        0x0C0,
        &[(-1, 5, 5), (0, 5, 0), (-1, -5, -5), (-1, 1, 1), (5, 5, 5)],
    );
    check_faults(0x0C0, "the function", &[(3, 5), (-2, 1)]);
}

#[test]
fn a_front_input_moves_with_a_back_input_of_0() {
    check(0x0D0, &[(5, 0, 5), (-5, 0, -5), (0, 0, 0)]);
    check_faults(0x0D0, "the function", &[(3, 5), (0, 5), (5, 5)]);
}

#[test]
fn a_mask_inverts_an_input() {
    check(
        0x0E0,
        &[(0, 5, 5), (-1, 5, -6), (5, -1, -6), (-1, -1, 0), (7, 3, 4)],
    );
    check_faults(0x0E0, "the function", &[(3, 5), (1, 2)]);
}

#[test]
fn a_mask_can_be_inverted() {
    check(0x0FC, &[(9, 0, -1), (9, -1, 0)]);
    check_faults(0x0FC, "the function", &[(0, 5), (0, 1)]);
}
