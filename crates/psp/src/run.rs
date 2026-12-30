//! Runs the machine and shows what it did.

mod window_measurement;

use crate::{
    boot, disc_options,
    draw_pictures::DrawPictures,
    graphics,
    host::Connection,
    menu_state::MenuState,
    next_run,
    pixel_watch::PixelWatch,
    power_notice::PowerNotice,
    ppm,
    presses::Presses,
    series::Series,
    service::Link,
    session::{STEPS_PER_FRAME, Session, frame, show_texts},
    slot::{Removals, Slots},
    states::{self, States},
    stick_moves::StickMoves,
    video_library::HostDecoder,
    window_options,
};
use jit::Runner;
use psp_core::{
    graphics_engine::{GraphicsEngine, Stalls},
    machine::Machine,
    screen::{HEIGHT, WIDTH},
};
use std::{error::Error, fs, num::NonZeroU64, process::ExitCode, rc::Rc, slice::Iter};

pub use window_measurement::Frames;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// The run and the window are in one thread. This is for tests and to find an error.
pub const ONE_THREAD: &str = "--one-thread";

/// They have approximately 200 MB.
const MOST_DRAW_PICTURES: usize = 500;

/// The arguments after `--boot`.
pub struct Request<'a> {
    files: [&'a str; 3],
    steps: u64,
    picture: Option<&'a str>,
    /// The folder and the number of frames for each picture.
    pictures: Option<(&'a str, NonZeroU64)>,
    next_run: next_run::Options<'a>,
    states: states::Options<'a>,
    /// The file of "Save" and "Load" on the menu bar.
    menu_state: Option<&'a str>,
    presses: Presses,
    stick_moves: StickMoves,
    disc: disc_options::Options<'a>,
    shows_reads: bool,
    window: window_options::Options,
    accepts_each_certificate: bool,
    has_busy_video_unit: bool,
    uses_interpreter: bool,
    graphics: graphics::Options,
}

impl<'a> Request<'a> {
    /// `files` are the boot ROM, the NAND and the keys.
    pub fn new(files: [&'a str; 3], steps: &str, options: &[&'a str]) -> Result<Self> {
        let steps = steps
            .parse()
            .map_err(|error| format!("STEPS is {steps}: {error}"))?;
        let mut request = Self {
            files,
            steps,
            picture: None,
            pictures: None,
            next_run: next_run::Options::default(),
            states: states::Options::default(),
            menu_state: None,
            presses: Presses::default(),
            stick_moves: StickMoves::default(),
            disc: disc_options::Options::default(),
            shows_reads: false,
            window: window_options::Options::default(),
            accepts_each_certificate: false,
            has_busy_video_unit: false,
            uses_interpreter: false,
            graphics: graphics::Options::default(),
        };
        let mut options = options.iter();
        while let Some(&option) = options.next() {
            request.add_option(option, &mut options)?;
        }
        request.next_run.examine()?;
        request.disc.examine()?;
        request.window.examine()?;
        if request.menu_state.is_some() && !request.window.is_open {
            return Err("--menu-state needs --window".into());
        }
        if request.shows_reads
            && request.disc.file.is_none()
            && request.next_run.memory_stick.is_none()
        {
            return Err("--show-reads needs --disc or --memory-stick".into());
        }
        Ok(request)
    }

    /// Takes the values of the option from `values`.
    fn add_option(&mut self, option: &str, values: &mut Iter<'_, &'a str>) -> Result<()> {
        match option {
            "--picture" => {
                let file = values.next().ok_or("--picture needs a file")?;
                self.picture = Some(file);
            }
            "--pictures" => {
                let (Some(folder), Some(frames)) = (values.next(), values.next()) else {
                    return Err("--pictures needs a folder and a number of frames".into());
                };
                let interval = frames
                    .parse()
                    .map_err(|error| format!("FRAMES is {frames}: {error}"))?;
                self.pictures = Some((folder, interval));
            }
            "--nand-changes" => {
                let file = values.next().ok_or("--nand-changes needs a file")?;
                self.next_run.nand_changes = Some(file);
            }
            "--syscon-state" => {
                let file = values.next().ok_or("--syscon-state needs a file")?;
                self.next_run.syscon_state = Some(file);
            }
            "--memory-stick" => {
                let file = values.next().ok_or("--memory-stick needs a file")?;
                self.next_run.memory_stick = Some(file);
            }
            "--memory-stick-changes" => {
                let file = values.next().ok_or("--memory-stick-changes needs a file")?;
                self.next_run.memory_stick_changes = Some(file);
            }
            "--remove-memory-stick" => add_removal(&mut self.next_run.removals, option, values)?,
            "--remove-disc" => add_removal(&mut self.disc.removals, option, values)?,
            "--save-state" => {
                let (Some(file), Some(step)) = (values.next(), values.next()) else {
                    return Err("--save-state needs a file and a step".into());
                };
                self.states.add_save(file, step)?;
            }
            "--load-state" => {
                let file = values.next().ok_or("--load-state needs a file")?;
                self.states.set_load(file);
            }
            "--menu-state" => {
                let file = values.next().ok_or("--menu-state needs a file")?;
                self.menu_state = Some(file);
            }
            "--press" => {
                let (Some(button), Some(first), Some(last)) =
                    (values.next(), values.next(), values.next())
                else {
                    return Err("--press needs a button, a first frame and a last frame".into());
                };
                self.presses.add(button, first, last)?;
            }
            "--move-stick" => {
                let (Some(x), Some(y), Some(first), Some(last)) =
                    (values.next(), values.next(), values.next(), values.next())
                else {
                    return Err("--move-stick needs X, Y, a first frame and a last frame".into());
                };
                self.stick_moves.add([x, y, first, last])?;
            }
            "--disc" => {
                let file = values.next().ok_or("--disc needs a file")?;
                self.disc.file = Some(file);
            }
            "--add-closed-time" => self.next_run.adds_closed_time = true,
            "--disc-region" => {
                let code = values.next().ok_or("--disc-region needs a code")?;
                self.disc.add_region_code(code)?;
            }
            "--refuse-disc" => self.disc.refuses = true,
            "--video-never-ready" => self.has_busy_video_unit = true,
            "--interpreter" => self.uses_interpreter = true,
            "--accept-certificates" => self.accepts_each_certificate = true,
            "--show-reads" => self.shows_reads = true,
            "--window" => self.window.is_open = true,
            // `main.rs` already used it.
            ONE_THREAD => {}
            "--gpu-window" => self.window.names_gpu = true,
            "--sdl-window" => self.window.names_sdl = true,
            "--fast-stalls" => self.graphics.stalls = Stalls::Fast,
            "--draw-pictures" => {
                let (Some(folder), Some(frame)) = (values.next(), values.next()) else {
                    return Err("--draw-pictures needs a folder and a frame".into());
                };
                let pictures = DrawPictures::new(folder.into(), frame, MOST_DRAW_PICTURES)?;
                self.graphics.watches.push(Rc::new(pictures));
            }
            "--watch-pixel" => {
                let (Some(x), Some(y), Some(frame)) = (values.next(), values.next(), values.next())
                else {
                    return Err("--watch-pixel needs X, Y and a frame".into());
                };
                let watch = PixelWatch::new(x, y, frame)?;
                self.graphics.watches.push(Rc::new(watch));
            }
            _ => return Err(format!("unknown option of --boot: {option}").into()),
        }
        Ok(())
    }

    /// Shows each error of the run itself, because the window can stay open after it.
    pub fn run(&self) -> Result<ExitCode> {
        let states = States::new(&self.states, self.files[0], self.files[1])?;
        if self.states.has_load() {
            self.next_run.examine_with_state()?;
        }
        let [boot_rom, nand, _] = self.files;
        let menu_state = self
            .menu_state
            .map(|file| MenuState::new(file, boot_rom, nand, self.steps))
            .transpose()?;
        let mut machine = self.new_machine(graphics::engine(&self.graphics))?;
        let (next_run, stick) = self
            .next_run
            .continue_last_run(self.files[1], &mut machine)?;
        let mut slots = Slots {
            stick,
            disc: self.disc.slot()?,
        };
        // The state is from the end of a frame, before the slots started the next one.
        let last_frame = frame(states.first_step()?.saturating_sub(1));
        slots.start_frame(&mut machine, last_frame);
        let (mut machine, first) = states.load(machine)?;
        let steps = first..self.steps;
        states.examine_steps(&steps)?;
        let mut session = Session {
            states: &states,
            presses: &self.presses,
            stick_moves: &self.stick_moves,
            slots,
            host: self.open_host()?,
            series: self.series_after(first / STEPS_PER_FRAME),
            power_notice: PowerNotice::default(),
            menu_state,
            next_run,
            watches: &self.graphics.watches,
            new_machine: &|| self.new_machine(graphics::engine_with_renderer(&self.graphics)?),
            loaded_step: None,
        };
        let result = session.run(&mut machine, steps);
        // Do this first, because the report can fail and the window can stay open.
        let kept = session.next_run.save(&mut machine);
        let code = self.report(&mut machine, result, kept)?;
        if self.shows_reads {
            session.slots.show_reads();
        }
        session.end(&machine)?;
        Ok(code)
    }

    fn open_host(&self) -> Result<Box<dyn Connection>> {
        Ok(match &self.graphics.link {
            Some(link) => Box::new(link.open_host(self.window)?),
            None => Box::new(self.window.open_host(&self.graphics.gpu)?),
        })
    }

    /// The window, the sound and the GPU are at the other end of the link.
    #[must_use]
    pub fn with_link(mut self, link: Option<Rc<Link>>) -> Self {
        self.graphics.link = link;
        self
    }

    /// The machine has all options that are not a file for the next run and not a medium. Also a
    /// load from the menu bar uses it.
    pub fn new_machine(&self, engine: GraphicsEngine) -> Result<Machine> {
        let mut machine = boot::load(self.files, self.accepts_each_certificate, engine)?;
        if self.disc.refuses {
            machine.refuse_discs();
        }
        if self.has_busy_video_unit {
            machine.keep_video_unit_busy();
        }
        machine.connect_video_decoder(<HostDecoder>::default());
        if !self.uses_interpreter {
            use_machine_code(&mut machine);
        }
        Ok(machine)
    }

    fn series_after(&self, frames: u64) -> Option<Series> {
        self.pictures
            .map(|(folder, interval)| Series::new(folder.into(), interval).after(frames))
    }

    fn report(
        &self,
        machine: &mut Machine,
        result: Result<String>,
        kept: Vec<Result<()>>,
    ) -> Result<ExitCode> {
        show_texts(machine)?;
        for watch in &self.graphics.watches {
            println!("{watch}");
        }
        let saved = match self.picture {
            Some(file) => save_picture(machine, file),
            None => Ok(()),
        };
        let mut code = ExitCode::SUCCESS;
        let result = result.map(|text| println!("{text}"));
        for part in [result, saved].into_iter().chain(kept) {
            if let Err(error) = part {
                eprintln!("{error}");
                code = ExitCode::FAILURE;
            }
        }
        Ok(code)
    }
}

fn add_removal(removals: &mut Removals, option: &str, values: &mut Iter<'_, &str>) -> Result<()> {
    let (Some(first), Some(last)) = (values.next(), values.next()) else {
        return Err(format!("{option} needs a first frame and a last frame").into());
    };
    Ok(removals.add(first, last)?)
}

fn save_picture(machine: &Machine, file: &str) -> Result<()> {
    let rgb = machine
        .picture()?
        .ok_or_else(|| format!("{file}: there is no picture, because the scanout is off"))?;
    fs::write(file, ppm::encode(&rgb, WIDTH, HEIGHT))
        .map_err(|error| format!("{file}: {error}"))?;
    Ok(())
}

/// The result is the same as with only the interpreter. See docs/jit.md
fn use_machine_code(machine: &mut Machine) {
    match Runner::new(Runner::USUAL_RUNS) {
        Ok(runner) => {
            let runner = runner.with_warning(|text| eprintln!("warning: {text}"));
            machine.cpu.set_translator(Box::new(runner));
        }
        Err(reason) => eprintln!("warning: {reason}, so the emulator uses the interpreter"),
    }
}
