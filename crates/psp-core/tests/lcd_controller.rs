use psp_core::{device::Device, fault::Fault, lcd_controller::LcdController, memory::Memory};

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

#[test]
fn the_raster_position_and_unknown_registers_are_faults() {
    let mut lcd = LcdController::default();
    let mut memory = Memory::new([0; 0x1000]);
    for offset in [0x0C, 0x30, 0x34, 0x70] {
        let fault = Fault::Register {
            device: "LCD controller",
            offset,
        };
        assert_eq!(lcd.read(offset), Err(fault));
        assert_eq!(lcd.write(offset, 0, &mut memory), Err(fault));
    }
}
