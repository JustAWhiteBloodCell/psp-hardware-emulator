//! Starts the machine with the files of the user.

use psp_core::{
    graphics_engine::GraphicsEngine,
    kirk::keys::Keys,
    machine::Machine,
    memory::BOOT_ROM_SIZE,
    nand::{IMAGE_SIZE, NandImage},
};
use std::{
    error::Error,
    fs,
    ops::{ControlFlow, Range},
};

/// The files are the boot ROM, the NAND and the keys.
pub fn load(
    [boot_rom, nand, keys]: [&str; 3],
    accepts_each_certificate: bool,
    graphics_engine: GraphicsEngine,
) -> Result<Machine, Box<dyn Error>> {
    let rom = read_boot_rom(boot_rom)?;
    let nand_image = NandImage::new(read(nand)?)
        .ok_or_else(|| format!("{nand}: a NAND image must have {IMAGE_SIZE} bytes"))?;
    let text = String::from_utf8(read(keys)?).map_err(|_| format!("{keys}: this is not text"))?;
    let mut keys = Keys::parse(&text).map_err(|error| format!("{keys}: {error}"))?;
    if accepts_each_certificate {
        keys.accept_each_certificate();
    }
    Ok(Machine::new(rom, nand_image, keys, graphics_engine))
}

/// Runs from the first to the last step and tells where the CPU is. A stop is an error.
///
/// `next_pause` gives the next step at which the run calls `pause`. The last step is always a
/// pause. This function can change the buttons, save the state or end the run.
pub fn run(
    machine: &mut Machine,
    steps: Range<u64>,
    next_pause: impl Fn(u64) -> u64,
    mut pause: impl FnMut(&mut Machine, u64) -> Result<ControlFlow<()>, Box<dyn Error>>,
) -> Result<String, Box<dyn Error>> {
    let mut step = steps.start;
    while step < steps.end {
        let end = next_pause(step).min(steps.end);
        run_until(machine, &mut step, end)?;
        if pause(machine, step)?.is_break() {
            break;
        }
    }
    Ok(format!("{step} steps, the CPU is at {}", machine.cpu.pc()))
}

fn run_until(machine: &mut Machine, step: &mut u64, end: u64) -> Result<(), Box<dyn Error>> {
    while *step < end {
        *step += machine.skip_idle(end - *step);
        if *step < end {
            machine
                .step()
                .map_err(|stop| format!("after {step} steps, {stop}"))?;
            *step += 1;
        }
    }
    Ok(())
}

/// Our boot ROM is smaller than the memory. The other bytes are 0.
fn read_boot_rom(path: &str) -> Result<[u8; BOOT_ROM_SIZE], Box<dyn Error>> {
    let bytes = read(path)?;
    let mut rom = [0; BOOT_ROM_SIZE];
    rom.get_mut(..bytes.len())
        .ok_or_else(|| format!("{path}: a boot ROM has a maximum of {BOOT_ROM_SIZE} bytes"))?
        .copy_from_slice(&bytes);
    Ok(rom)
}

fn read(path: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    Ok(fs::read(path).map_err(|error| format!("{path}: {error}"))?)
}
