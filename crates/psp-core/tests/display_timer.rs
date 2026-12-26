use psp_core::{
    device::Device, display_timer::DisplayTimer, fault::Fault, lcd_controller::LcdController,
    memory::Memory,
};
use std::{cell::RefCell, rc::Rc};

const CONTROL: u32 = 0x00;
const COUNT: u32 = 0x04;
const COUNT_AT_SYNC: u32 = 0x08;
const LIMIT: u32 = 0x0C;
const STATUS: u32 = 0x20;
const START: u32 = 0x24;
const RUN: u32 = 0x20201;

/// The LCD of the PSP-1000 has 286 lines, and 14 of them are the vertical blank.
const LINES: u32 = 286;
const PICTURE_LINES: u32 = 272;
/// Three lines of 525 pixels are 175 microseconds.
const CYCLES_PER_LINE: u32 = 175 * 222 / 3;

struct Bench {
    lcd: Rc<RefCell<LcdController>>,
    timer: DisplayTimer,
    memory: Memory,
}

impl Bench {
    fn new() -> Self {
        let lcd = Rc::new(RefCell::new(LcdController::default()));
        let mut bench = Self {
            timer: DisplayTimer::new(lcd.clone()),
            lcd,
            memory: Memory::new([0; 0x1000]),
        };
        let horizontal = [(0x10, 41), (0x14, 2), (0x18, 2), (0x1C, 480)];
        let vertical = [(0x20, 10), (0x24, 2), (0x28, 2), (0x2C, 272)];
        for (offset, value) in [&horizontal[..], &vertical, &[(0, 3)]].concat() {
            bench.lcd.write(offset, value, &mut bench.memory).unwrap();
        }
        bench
    }

    /// Does the same writes as the display driver of firmware 1.50.
    fn started() -> Self {
        let mut bench = Self::new();
        let writes = [
            (CONTROL, 0),
            (COUNT, 0),
            (LIMIT, 0xFFFF_FFFF),
            (0x10, 0),
            (0x14, 0),
            (CONTROL, RUN),
            (START, 1),
        ];
        for (offset, value) in writes {
            assert_eq!(bench.timer.read(STATUS), Ok(0));
            bench.write(offset, value).unwrap();
        }
        bench
    }

    fn write(&mut self, offset: u32, value: u32) -> Result<(), Fault> {
        self.timer.write(offset, value, &mut self.memory)
    }

    fn read(&mut self, offset: u32) -> u32 {
        self.timer.read(offset).unwrap()
    }

    /// Goes to the middle of a line that is this number of lines after the start.
    fn go_to(&mut self, line: u32) {
        self.lcd
            .advance(line * CYCLES_PER_LINE + CYCLES_PER_LINE / 2);
    }

    /// The same calculation as the display driver of firmware 1.50.
    fn lines_after_the_picture(&mut self) -> u32 {
        let after_sync = self.read(COUNT).wrapping_sub(self.read(COUNT_AT_SYNC));
        let line = (after_sync.wrapping_sub(1) & 0x07FF_FFFF) + 4;
        if line < LINES { line } else { line - LINES }
    }
}

#[test]
fn it_counts_the_lines_of_the_lcd() {
    let mut bench = Bench::started();
    bench.go_to(1000);
    assert_eq!(bench.read(COUNT), 1000);
}

#[test]
fn it_counts_from_the_value_that_the_program_writes() {
    let mut bench = Bench::started();
    bench.go_to(10);
    bench.write(COUNT, 0xFFFF_FFFF).unwrap();
    assert_eq!(bench.read(COUNT), 0xFFFF_FFFF);
    bench.lcd.advance(3 * CYCLES_PER_LINE);
    assert_eq!(bench.read(COUNT), 2);
}

#[test]
fn it_does_not_count_before_it_starts() {
    let mut bench = Bench::new();
    bench.write(COUNT, 5).unwrap();
    bench.go_to(100);
    assert_eq!(bench.read(COUNT), 5);
    bench.write(CONTROL, RUN).unwrap();
    bench.lcd.advance(3 * CYCLES_PER_LINE);
    assert_eq!(bench.read(COUNT), 8);
    bench.write(CONTROL, 0).unwrap();
    bench.lcd.advance(3 * CYCLES_PER_LINE);
    assert_eq!(bench.read(COUNT), 8);
}

#[test]
fn the_driver_gets_the_correct_line() {
    for line in PICTURE_LINES + 4..PICTURE_LINES + 3 * LINES {
        let mut bench = Bench::started();
        bench.go_to(line);
        let expected = (line - PICTURE_LINES) % LINES;
        assert_eq!(bench.lines_after_the_picture(), expected, "line {line}");
    }
}

/// The driver of 6.61 does the same calculation, but it sets a front porch of 10 lines.
#[test]
fn the_driver_gets_the_correct_line_with_other_porches() {
    for line in [PICTURE_LINES + LINES, PICTURE_LINES + LINES + 8, 2 * LINES] {
        let mut bench = Bench::started();
        for (offset, value) in [(0x20, 2), (0x28, 10)] {
            bench.lcd.write(offset, value, &mut bench.memory).unwrap();
        }
        bench.go_to(line);
        let expected = (line - PICTURE_LINES) % LINES;
        assert_eq!(bench.lines_after_the_picture(), expected, "line {line}");
    }
}

#[test]
fn small_steps_give_the_same_line_as_one_large_step() {
    let mut bench = Bench::started();
    bench.go_to(0);
    for _ in 0..7 * 3 * LINES {
        bench.lcd.advance(CYCLES_PER_LINE / 7);
    }
    assert_eq!(bench.read(COUNT), 3 * LINES);
    assert_eq!(bench.lines_after_the_picture(), LINES - PICTURE_LINES);
}

#[test]
fn unknown_operations_are_faults() {
    let mut bench = Bench::new();
    let values = [
        (CONTROL, 1, "the control value"),
        (LIMIT, 0, "the limit"),
        (0x10, 1, "the value for 0x10"),
        (0x14, 1, "the value for 0x14"),
        (START, 0, "the value for 0x24"),
    ];
    for (offset, value, what) in values {
        let fault = Fault::Unsupported {
            device: "display timer",
            what,
            value,
        };
        assert_eq!(bench.write(offset, value), Err(fault));
    }
    for offset in [COUNT_AT_SYNC, 0x18, STATUS, 0x28] {
        let fault = Fault::Register {
            device: "display timer",
            offset,
        };
        assert_eq!(bench.write(offset, 0), Err(fault), "{offset:#x}");
    }
}
