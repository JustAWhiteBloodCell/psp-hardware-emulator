//! The program around the emulator. See docs/design.md.

pub mod boot;
pub mod controls;
mod graphics;
mod host;
pub mod input;
pub mod iso_file;
mod kept_file;
pub mod menu;
mod menu_bar;
pub mod nand_changes;
mod next_run;
mod output;
pub mod pace;
mod power_notice;
pub mod ppm;
pub mod presses;
pub mod renderer;
pub mod run;
mod sector_file;
pub mod series;
pub mod slot;
mod states;
pub mod stick_changes;
pub mod stick_image;
pub mod syscon_state;
pub mod test_picture;
pub mod window;
