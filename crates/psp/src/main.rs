use psp::{boot, ppm, test_picture, window::Window};
use psp_core::screen::{HEIGHT, PixelFormat, WIDTH, to_rgb};
use std::{
    env,
    error::Error,
    fs,
    io::{self, Write},
    process::ExitCode,
};

const USAGE: &str = "usage: psp [OPTION]
  no option       show the test picture in a window
  --image FILE    write the picture to a PPM file, with no window
  --capture FILE  open the window, write its contents to a PPM file and close it
  --boot BOOT_ROM NAND KEYS STEPS
                  start the machine, with no window";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let bars = test_picture::color_bars();
    let rgb = to_rgb(&bars, test_picture::STRIDE, PixelFormat::Rgba8888)
        .ok_or("the framebuffer is too small")?;
    let args: Vec<String> = env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => Window::open()?.run(&rgb),
        ["--image", file] => Ok(fs::write(file, ppm::encode(&rgb, WIDTH, HEIGHT))?),
        ["--capture", file] => Ok(fs::write(file, Window::open()?.capture(&rgb)?)?),
        ["--boot", boot_rom, nand, keys, steps] => {
            let steps = steps
                .parse()
                .map_err(|error| format!("STEPS is {steps}: {error}"))?;
            let mut machine = boot::load(boot_rom, nand, keys)?;
            let result = boot::run(&mut machine, steps);
            show_debug_text(&machine.take_debug_text())?;
            for warning in machine.take_warnings() {
                eprintln!("warning: {warning}");
            }
            println!("{}", result?);
            Ok(())
        }
        _ => Err(USAGE.into()),
    }
}

/// The text helps most after a stop, so show it before the reason.
fn show_debug_text(text: &[u8]) -> io::Result<()> {
    if text.is_empty() {
        return Ok(());
    }
    let mut output = io::stdout();
    output.write_all(text)?;
    writeln!(output)
}
