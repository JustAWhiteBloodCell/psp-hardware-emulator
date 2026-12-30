use psp_core::{device::Device, fault::Fault, lcd_controller::LcdController, memory::Memory};

const X: u32 = 0x30;
const Y: u32 = 0x34;
const CYCLES_PER_MICROSECOND: u32 = 222;
const CYCLES_PER_SECOND: u32 = 222_000_000;
const VERTICAL_BLANK: u64 = 1 << 30;

/// Does the same writes as the LCD driver of firmware 1.50.
fn started() -> LcdController {
    let mut lcd = LcdController::default();
    let mut memory = Memory::new([0; 0x1000]);
    let horizontal = [(0x10, 41), (0x14, 2), (0x18, 2), (0x1C, 480)];
    let vertical = [(0x20, 10), (0x24, 2), (0x28, 2), (0x2C, 272)];
    for (offset, value) in [&horizontal[..], &vertical, &[(0, 3)]].concat() {
        lcd.write(offset, value, &mut memory).unwrap();
    }
    lcd
}

#[test]
fn the_timing_registers_keep_their_values() {
    let mut lcd = LcdController::default();
    let mut memory = Memory::new([0; 0x1000]);
    let registers = [
        0x00, 0x04, 0x08, 0x10, 0x14, 0x18, 0x1C, 0x20, 0x24, 0x28, 0x2C, 0x40, 0x44, 0x48, 0x4C,
        0x50,
    ];
    for offset in registers {
        lcd.write(offset, offset + 1, &mut memory).unwrap();
    }
    for offset in registers {
        assert_eq!(lcd.read(offset), Ok(offset + 1), "{offset:#x}");
    }
}

/// The values are a guess. See docs/hardware/display.md#timing-after-a-reset
#[test]
fn a_new_controller_has_a_timing_and_gives_one_warning() {
    let mut lcd = LcdController::default();
    let timing = [41, 2, 2, 480, 2, 2, 10, 272];
    assert_eq!(lcd.warnings(), []);
    for (offset, value) in (0x10..).step_by(4).zip(timing) {
        assert_eq!(lcd.read(offset), Ok(value), "{offset:#x}");
    }
    lcd.read(0x10).unwrap();
    let warnings = lcd.warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert_eq!((warnings[0].value, warnings[0].count), (0x10, 1));
}

#[test]
fn the_timing_of_the_guest_gives_no_warning() {
    let mut lcd = started();
    lcd.read(0x10).unwrap();
    assert_eq!(lcd.warnings(), []);
}

#[test]
fn the_other_registers_give_no_warning() {
    let mut lcd = LcdController::default();
    for offset in [0x00, 0x04, 0x08, X, Y, 0x40, 0x50] {
        assert_eq!(lcd.read(offset), Ok(0), "{offset:#x}");
    }
    assert_eq!(lcd.warnings(), []);
}

#[test]
fn unknown_registers_are_faults() {
    let mut lcd = LcdController::default();
    let mut memory = Memory::new([0; 0x1000]);
    let fault = |offset| Fault::Register {
        device: "LCD controller",
        offset,
    };
    for offset in [0x0C, 0x38, 0x70] {
        assert_eq!(lcd.read(offset), Err(fault(offset)));
        assert_eq!(lcd.write(offset, 0, &mut memory), Err(fault(offset)));
    }
    for position in [X, Y] {
        assert_eq!(lcd.write(position, 0, &mut memory), Err(fault(position)));
    }
}

#[test]
fn the_raster_moves_nine_pixels_in_each_microsecond() {
    let mut lcd = started();
    lcd.advance(100 * CYCLES_PER_MICROSECOND);
    assert_eq!((lcd.read(X), lcd.read(Y)), (Ok(900 - 525), Ok(1)));
}

#[test]
fn small_steps_give_the_same_position_as_one_large_step() {
    let (mut small, mut large) = (started(), started());
    for _ in 0..100_000 {
        small.advance(1);
    }
    large.advance(100_000);
    for position in [X, Y] {
        let expected = large.read(position).unwrap();
        assert_eq!(small.read(position), Ok(expected));
    }
}

#[test]
fn the_raster_does_not_move_before_the_controller_starts() {
    let mut lcd = LcdController::default();
    lcd.advance(CYCLES_PER_SECOND);
    assert_eq!((lcd.read(X), lcd.read(Y)), (Ok(0), Ok(0)));
    assert_eq!(lcd.interrupts(), 0);
}

#[test]
fn the_interrupt_starts_after_the_last_line_of_the_picture() {
    let mut lcd = started();
    // 272 lines of 525 pixels are 15,866.67 microseconds.
    lcd.advance(15_866 * CYCLES_PER_MICROSECOND);
    assert_eq!((lcd.read(Y), lcd.interrupts()), (Ok(271), 0));
    lcd.advance(CYCLES_PER_MICROSECOND);
    assert_eq!((lcd.read(Y), lcd.interrupts()), (Ok(272), VERTICAL_BLANK));
    // 14 lines are 816.67 microseconds.
    lcd.advance(817 * CYCLES_PER_MICROSECOND);
    assert_eq!((lcd.read(Y), lcd.interrupts()), (Ok(0), 0));
}

#[test]
fn there_are_59_94_pictures_each_second() {
    let mut lcd = started();
    let mut pictures = 0;
    let mut was_blank = false;
    // 100 seconds, in steps that are shorter than a vertical blank.
    for _ in 0..1_000_000 {
        lcd.advance(CYCLES_PER_SECOND / 10_000);
        let is_blank = lcd.interrupts() != 0;
        pictures += u32::from(is_blank && !was_blank);
        was_blank = is_blank;
    }
    assert_eq!(pictures, 5994);
}
