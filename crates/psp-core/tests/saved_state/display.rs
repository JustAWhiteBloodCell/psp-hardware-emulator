use crate::device::{check, write};
use psp_core::{
    color_conversion::ColorConversion,
    device::Device,
    display_timer::DisplayTimer,
    dma_copy,
    fault::Fault,
    lcd_controller::LcdController,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
    scanout::Scanout,
};
use std::{cell::RefCell, rc::Rc};

const LCD_SIZE: u32 = 0x54;

fn lcd() -> LcdController {
    let mut lcd = LcdController::default();
    let horizontal = [(0x10, 41), (0x14, 2), (0x18, 2), (0x1C, 480)];
    let vertical = [(0x20, 10), (0x24, 2), (0x28, 2), (0x2C, 272)];
    write(&mut lcd, &horizontal);
    write(&mut lcd, &vertical);
    write(&mut lcd, &[(0x00, 3), (0x04, 5), (0x50, 6)]);
    lcd
}

/// The time is in the middle of a pixel, of a line and of a picture.
#[test]
fn the_raster_continues() {
    let mut lcd = lcd();
    lcd.advance(12_345_678);
    check(LCD_SIZE, LcdController::default, lcd);
}

#[test]
fn the_vertical_blank_stays_active() {
    let mut lcd = lcd();
    lcd.advance(3_600_000);
    assert_ne!(lcd.interrupts(), 0);
    check(LCD_SIZE, LcdController::default, lcd);
}

/// The timer reads the lines of the LCD controller, and each of the two has its own slot.
struct Display {
    lcd: Rc<RefCell<LcdController>>,
    timer: DisplayTimer,
}

impl Display {
    fn new() -> Self {
        let lcd = Rc::new(RefCell::new(LcdController::default()));
        Self {
            timer: DisplayTimer::new(lcd.clone()),
            lcd,
        }
    }
}

impl Device for Display {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset.checked_sub(LCD_SIZE) {
            Some(offset) => self.timer.read(offset),
            None => self.lcd.read(offset),
        }
    }

    fn write(&mut self, offset: u32, value: u32, memory: &mut Memory) -> Result<(), Fault> {
        match offset.checked_sub(LCD_SIZE) {
            Some(offset) => self.timer.write(offset, value, memory),
            None => self.lcd.write(offset, value, memory),
        }
    }

    fn advance(&mut self, cycles: u32) {
        self.lcd.advance(cycles);
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        self.lcd.state(file)?;
        self.timer.state(file)
    }
}

#[test]
fn the_display_timer_continues() {
    for control in [0x0002_0201, 0] {
        let mut display = Display::new();
        display.lcd.replace(lcd());
        display.advance(5_000_000);
        let timer = [(0x04, 1000), (0x00, 0x0002_0201), (0x00, control)];
        write(&mut display.timer, &timer);
        check(LCD_SIZE + 0x28, Display::new, display);
    }
}

/// The lines are lost if the LCD controller does not save them.
#[test]
fn the_display_timer_needs_the_lcd_controller() {
    let mut file = StateFile::save();
    Display::new().timer.state(&mut file).unwrap();
    let error = StateError::Absent("LCD controller".to_owned());
    assert_eq!(file.into_bytes(), Err(error));
}

/// Version 1 has the count from the last line of the sync. The state is in line 5 of the
/// third picture, so the last 4th line of a vertical blank was line 275 of the second one.
#[test]
fn an_old_state_gets_the_copy_of_the_correct_line() {
    for (back_porch, front_porch, copied_lines) in [(10, 2, 561_u32), (2, 10, 569)] {
        let mut registers = [0_u32; 0x54 / 4];
        registers[8..12].copy_from_slice(&[back_porch, 2, front_porch, 272]);
        let id = SectionId {
            name: "LCD controller",
            version: 1,
        };
        let mut old = StateFile::save();
        old.section(id, |section| {
            section.value(&mut registers)?;
            for mut value in [0, 5, 2 * 286 + 5, copied_lines] {
                section.value(&mut value)?;
            }
            // The pixel clock: a multiplier, a divisor and a remainder.
            section.value(&mut 3_u32)?;
            section.value(&mut 16_u32)?;
            section.value(&mut 0_u128)
        })
        .unwrap();
        let bytes = old.into_bytes().unwrap();
        let mut file = StateFile::load(&bytes).unwrap();
        let mut lcd = LcdController::default();
        lcd.state(&mut file).unwrap();
        file.end().unwrap();
        let mut timer = DisplayTimer::new(Rc::new(RefCell::new(lcd)));
        assert_eq!(timer.read(0x08), Ok(561), "front porch {front_porch}");
    }
}

#[test]
fn the_scanout_keeps_its_picture() {
    let mut scanout = Scanout::default();
    let picture = [
        (0x00, 0x0400_0000),
        (0x04, 3),
        (0x08, 480),
        (0x0C, 512),
        (0x10, 3),
    ];
    write(&mut scanout, &picture);
    check(0x14, Scanout::default, scanout);
}

#[test]
fn the_color_conversion_keeps_its_matrix() {
    let new = || ColorConversion::new(&mut dma_copy::new().1);
    let mut conversion = new();
    write(&mut conversion, &[(0, 1), (0x20, 2), (0x24, 3), (0x2C, 4)]);
    write(
        &mut conversion,
        &[(0x30, 1), (0x34, 2), (0x38, 3), (0x3C, 4)],
    );
    check(0x44, new, conversion);
}
