//! The PSP hardware. See docs/design.md.

pub mod address;
pub mod bus;
pub mod clock;
pub mod clock_generator;
pub mod cpu;
pub mod crypto;
pub mod device;
pub mod display_timer;
pub mod fault;
pub mod fpu;
pub mod gpio;
pub mod graphics_memory;
pub mod i2c;
pub mod interrupt_controller;
pub mod kirk;
pub mod lcd_controller;
pub mod machine;
pub mod memory;
pub mod memory_controller;
pub mod nand;
mod raster;
mod rate;
pub mod scanout;
pub mod screen;
pub mod syscon;
pub mod system_registers;
pub mod system_timers;
