use psp::{
    console_folder::{ConsoleFolder, take_boot_rom},
    ppm,
    run::{Frames, ONE_THREAD, Request},
    service::{self, Link},
    test_picture,
    window::Window,
};
use psp_core::screen::{HEIGHT, PixelFormat, WIDTH, to_rgb};
use std::{env, error::Error, fs, path::Path, process::ExitCode, rc::Rc};

const USAGE: &str = "usage: psp [OPTION]
  no option       show the test picture in a window
  --image FILE    write the picture to a PPM file, with no window
  --capture FILE  open the window, write its picture to a PPM file and close it
  --capture-window FILE
                  the same, with the menu bar
  --console FOLDER [--boot-rom FILE] [OPTION OF --boot]...
                  start the console that has its files in FOLDER, in a window.
                  --boot-rom uses your dump of a real boot ROM in place of our
                  own one. See docs/playing.md.
  --measure-windows FOLDER
                  start this console without a change to its files, show it with
                  the two types of window, and compare their times.
                  See docs/speed.md.
  --boot BOOT_ROM NAND KEYS STEPS [--picture FILE]
         [--pictures FOLDER FRAMES] [--press BUTTON FIRST LAST]... [--window]
         [--move-stick X Y FIRST LAST]...
         [--nand-changes FILE] [--syscon-state FILE]
         [--add-closed-time] [--disc FILE] [--refuse-disc]
         [--disc-region CODE]... [--remove-disc FIRST LAST]...
         [--memory-stick FILE] [--memory-stick-changes FILE]
         [--remove-memory-stick FIRST LAST]... [--show-reads]
         [--accept-certificates] [--video-never-ready] [--interpreter]
         [--fast-stalls] [--save-state FILE STEP]... [--load-state FILE]
         [--menu-state FILE] [--watch-pixel X Y FRAME]
         [--draw-pictures FOLDER FRAME] [--sdl-window] [--one-thread]
                  start the machine and stop it after STEPS. --picture writes
                  the last picture of the firmware to a PPM file. --pictures writes one PPM file
                  for each FRAMES frames. --press presses a button from
                  the frame FIRST to the frame LAST. --window shows each picture.
                  The GPU draws the window. --sdl-window draws it with the
                  renderer of SDL. Try this if the picture is not smooth.
                  --one-thread runs the console and the window in one thread.
                  It is slower, and it is for tests.
                  --gpu-window has no effect. Old commands can have it.
                  --move-stick moves the analog stick in the same way. X and Y
                  are from 0 (left, up) to 255 (right, down).
                  --nand-changes keeps the changes to the NAND in FILE and
                  continues with them in the next run.
                  --syscon-state keeps the clock of the console in FILE and
                  continues with it in the next run. --add-closed-time also
                  adds the time that passed after the last run.
                  --disc inserts a disc image, which is an ISO file.
                  --disc-region gives the disc only this region code, for
                  example 0x0F. Without it, the disc is a game for all
                  regions.
                  --remove-disc keeps the disc outside from the frame FIRST to
                  the frame LAST, as --remove-memory-stick does.
                  --refuse-disc makes the drive refuse the disc as not genuine.
                  --memory-stick inserts the image of a Memory Stick. The file
                  does not change, and the changes are lost at the end.
                  --memory-stick-changes keeps them in a different FILE and
                  continues with them in the next run.
                  --remove-memory-stick keeps the stick outside from the frame
                  FIRST to the frame LAST. With FIRST 1, the run starts
                  without it.
                  --show-reads shows at the end which sectors of the disc and
                  of the stick the guest read. After --load-state, it shows
                  only the reads after the load.
                  --accept-certificates accepts each certificate of the console.
                  --interpreter makes no machine code for the CPU. This is
                  slower, and the result is the same.
                  --video-never-ready lets the firmware continue without its
                  videos. No console does this.
                  --fast-stalls can be faster, but a program that reads the
                  pixels of a list too early sees old pixels.
                  --save-state writes the state after STEP to FILE, and the
                  run continues. --load-state continues from the state in
                  FILE. STEPS, STEP and the numbers of the frames always
                  count from the start of the machine, and not from the load.
                  --menu-state gives the FILE for Save and Load on the
                  menu bar. It needs --window.
                  --watch-pixel shows each draw that changes the pixel X Y of
                  its color buffer in FRAME, at the end of the run. It does not
                  show a change by a copy or by the CPU. The renderer then
                  works after each draw, and not in groups. Thus a fault of the
                  groups does not occur in FRAME.
                  --draw-pictures writes the color buffer to a PPM file after
                  each draw in FRAME that changes it. It has the same limits,
                  and it writes a maximum of 500 files";

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<ExitCode, Box<dyn Error>> {
    let bars = test_picture::color_bars();
    let rgb = to_rgb(&bars, test_picture::STRIDE, PixelFormat::Rgba8888)
        .ok_or("the framebuffer is too small")?;
    let args: Vec<String> = env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => Window::open()?.hold(Some(&rgb))?,
        ["--image", file] => fs::write(file, ppm::encode(&rgb, WIDTH, HEIGHT))?,
        ["--capture", file] => fs::write(file, Window::open()?.capture_picture(&rgb)?)?,
        ["--capture-window", file] => fs::write(file, Window::open()?.capture(&rgb)?)?,
        ["--boot", boot_rom, nand, keys, steps, ref options @ ..] => {
            return in_threads(options, |link| {
                let request = Request::new([boot_rom, nand, keys], steps, options)?;
                request.with_link(link).run()
            });
        }
        ["--console", folder, ref options @ ..] => {
            return in_threads(options, |link| {
                with_console(folder, options, |request| request.with_link(link).run())
            });
        }
        ["--measure-windows", folder] => {
            return with_console(folder, &[], |request| measure(&request));
        }
        _ => return Err(USAGE.into()),
    }
    Ok(ExitCode::SUCCESS)
}

/// The run has no last step, and the options of the user come last.
fn with_console(
    folder: &str,
    options: &[&str],
    run: impl FnOnce(Request<'_>) -> Result<ExitCode, Box<dyn Error>>,
) -> Result<ExitCode, Box<dyn Error>> {
    let (boot_rom, options) = take_boot_rom(options)?;
    let console = ConsoleFolder::open(Path::new(""), folder, boot_rom)?;
    let all_options: Vec<_> = console.options().iter().map(String::as_str).collect();
    let all_options = [all_options, options].concat();
    let files = console.files().each_ref().map(String::as_str);
    run(Request::new(files, &u64::MAX.to_string(), &all_options)?)
}

/// The run gets its own thread, and the main thread has the window, the sound and the GPU.
fn in_threads(
    options: &[&str],
    run: impl FnOnce(Option<Rc<Link>>) -> Result<ExitCode, Box<dyn Error>> + Send,
) -> Result<ExitCode, Box<dyn Error>> {
    if options.contains(&ONE_THREAD) {
        return run(None);
    }
    // An error of SDL cannot go to a different thread.
    let run = |link| run(Some(link)).map_err(|error| error.to_string());
    Ok(service::run(run)??)
}

fn measure(request: &Request<'_>) -> Result<ExitCode, Box<dyn Error>> {
    println!("{}", request.measure_windows(&Frames::MENU)?);
    Ok(ExitCode::SUCCESS)
}
