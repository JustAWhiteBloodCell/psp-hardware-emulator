//! The PSP hardware. See docs/design.md.

#![warn(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    clippy::print_stderr
)]

pub mod access;
pub mod address;
pub mod ata;
pub mod ata_drive;
mod ata_packet;
pub mod audio;
mod audio_codec;
pub mod bus;
pub mod buttons;
pub mod clock;
pub mod clock_generator;
pub mod clock_ratio;
pub mod closed_memory;
pub mod color_conversion;
pub mod cpu;
pub mod cpu_clock;
pub mod cpu_link;
pub mod crypto;
pub mod debug_chip;
mod decoded_code;
pub mod device;
pub mod disc;
pub mod display_timer;
pub mod dma_controller;
pub mod dma_copy;
mod dma_descriptor;
pub mod dma_idle;
pub mod dma_to_media_engine;
pub mod fault;
pub mod fpu;
pub mod gpio;
pub mod graphics_engine;
pub mod graphics_memory;
pub mod i2c;
pub mod interrupt_controller;
pub mod kirk;
pub mod lcd_controller;
pub mod machine;
pub mod media_engine;
pub mod memory;
pub mod memory_controller;
pub mod memory_protection;
pub mod memory_stick;
pub mod nand;
pub mod processor;
pub mod pwm;
mod quiet_ticks;
mod raster;
mod rate;
pub mod saved_state;
pub mod scanout;
pub mod screen;
pub mod syscon;
pub mod system_registers;
pub mod system_timers;
pub mod uart;
pub mod umd;
pub mod vfpu;
pub mod video_decoder;
pub mod warning;
