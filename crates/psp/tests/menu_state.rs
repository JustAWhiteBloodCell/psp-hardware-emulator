//! "Save" and "Load" of the menu bar, without a window.

#[path = "program/temporary.rs"]
mod temporary;

use console_files::stick_image::StickImage;
use psp::{
    boot,
    menu::Place,
    menu_state::MenuState,
    run::Request,
    slot::{Removals, Slot, Slots},
};
use psp_core::{
    access::Access,
    address::PhysAddr,
    fault::Fault,
    graphics_engine::{
        GraphicsEngine,
        renderer::{Draw, Renderer},
        state::State,
    },
    machine::Machine,
    memory::Memory,
    memory_stick::{SECTOR_SIZE, Storage},
    nand::{ChangedPage, IMAGE_SIZE, PAGE_SIZE},
    scanout::Framebuffer,
    syscon::KeptState,
};
use std::{fs, ops::Range, time::Duration};
use temporary::Temporary;

const FRAME: u64 = 3_703_700;
const WORD: PhysAddr = PhysAddr(0x0800_0000);

struct Run {
    folder: Temporary,
    image: StickImage,
    slots: Slots,
    state: MenuState,
}

impl Run {
    /// The option keeps the stick outside in the frames 4 and 5.
    fn new(name: &str) -> Self {
        let folder = Temporary::new(name);
        fs::create_dir(folder.path()).unwrap();
        for (name, bytes) in [
            ("rom", vec![0; 16]),
            ("nand", vec![0xFF; IMAGE_SIZE]),
            ("keys", b"kirk1 = 11111111111111111111111111111111".to_vec()),
            ("stick", vec![1; 32 * SECTOR_SIZE]),
        ] {
            fs::write(folder.path().join(name), bytes).unwrap();
        }
        let image = StickImage::open(&path(&folder, "stick")).unwrap();
        let mut removals = Removals::default();
        removals.add("4", "5").unwrap();
        let slots = Slots {
            stick: Slot::new(Some(image.clone()), removals),
            disc: Slot::new(None, Removals::default()),
        };
        let state = state(&folder).unwrap();
        Self {
            folder,
            image,
            slots,
            state,
        }
    }

    fn new_machine(&self) -> Machine {
        self.machine_with(GraphicsEngine::default())
    }

    fn machine_with(&self, engine: GraphicsEngine) -> Machine {
        let files = ["rom", "nand", "keys"].map(|name| path(&self.folder, name));
        boot::load(files.each_ref().map(String::as_str), false, engine).unwrap()
    }

    /// The machine is at the end of frame 2, with the stick inside.
    fn start(&mut self) -> Machine {
        let mut machine = self.new_machine();
        self.slots.stick.start_frame(&mut machine, 1);
        machine.bus.write32(WORD, 5).unwrap();
        machine
    }

    fn write_stick(&mut self, value: u8) {
        self.image.write_sector(3, &[value; SECTOR_SIZE]).unwrap();
    }

    fn read_stick(&mut self) -> u8 {
        let mut sector = [0; SECTOR_SIZE];
        self.image.read_sector(3, &mut sector).unwrap();
        sector[0]
    }

    fn load(&mut self) -> Result<(Machine, u64), String> {
        let machine = self.new_machine();
        let loaded = self.state.load(&mut self.slots, || Ok(machine));
        loaded.map_err(|error| error.to_string())
    }
}

fn path(folder: &Temporary, name: &str) -> String {
    format!("{}/{name}", folder.text())
}

fn state(folder: &Temporary) -> Result<MenuState, String> {
    let [file, rom, nand] = ["state", "rom", "nand"].map(|name| path(folder, name));
    MenuState::new(&file, &rom, &nand, 9 * FRAME).map_err(|error| error.to_string())
}

#[test]
fn a_load_gives_the_machine_the_step_and_the_stick_of_the_save() {
    let mut run = Run::new("menu-state");
    let mut machine = run.start();
    run.write_stick(7);
    run.state.save(&mut machine, 2 * FRAME, &run.slots).unwrap();

    machine.bus.write32(WORD, 6).unwrap();
    run.write_stick(8);
    run.slots.stick.start_frame(&mut machine, 4);
    assert_eq!(run.slots.stick.place(), Some(Place::Outside));

    let (mut machine, step) = run.load().unwrap();
    assert_eq!(step, 2 * FRAME);
    assert_eq!(machine.bus.read32(WORD), Ok(5));
    assert_eq!(run.read_stick(), 7);
    assert_eq!(run.slots.stick.place(), Some(Place::Inside));
    run.slots.stick.start_frame(&mut machine, 3);
    assert_eq!(run.slots.stick.place(), Some(Place::Inside));
    run.slots.stick.start_frame(&mut machine, 4);
    assert_eq!(run.slots.stick.place(), Some(Place::Outside));
}

type Damage = fn(&str);

/// The running machine uses the same stick, so nothing can change.
#[test]
fn a_load_that_fails_changes_nothing() {
    let damage: [(&str, Damage); 3] = [
        ("cut off", |file| {
            let mut bytes = fs::read(file).unwrap();
            bytes.pop();
            fs::write(file, bytes).unwrap();
        }),
        ("not a state", |file| fs::write(file, "text").unwrap()),
        ("absent", |file| fs::remove_file(file).unwrap()),
    ];
    for (name, damage) in damage {
        let mut run = run_with_a_later_change("menu-state-error");
        let file = path(&run.folder, "state");
        damage(&file);
        let error = run.load().err().expect("an error");
        assert!(error.contains(&file), "{name}: {error}");
        assert_eq!(run.read_stick(), 8, "{name}");
        assert_eq!(run.slots.stick.place(), Some(Place::Outside), "{name}");
    }
}

/// For example, the GPU can refuse a second renderer.
#[test]
fn a_new_machine_that_nobody_can_make_changes_nothing() {
    let mut run = run_with_a_later_change("menu-state-machine");
    let make = || Err("no renderer".into());
    let error = run.state.load(&mut run.slots, make).err().unwrap();
    assert_eq!(error.to_string(), "no renderer");
    assert_eq!(run.read_stick(), 8);
    assert_eq!(run.slots.stick.place(), Some(Place::Outside));
}

/// The state has a stick with the value 7. Now it is outside and has the value 8.
fn run_with_a_later_change(name: &str) -> Run {
    let mut run = Run::new(name);
    let mut machine = run.start();
    run.write_stick(7);
    run.state.save(&mut machine, 2 * FRAME, &run.slots).unwrap();
    run.write_stick(8);
    run.slots.stick.start_frame(&mut machine, 4);
    run
}

#[test]
fn a_load_before_the_first_save_tells_that_the_file_is_absent() {
    let mut run = Run::new("menu-state-absent");
    run.start();
    let error = run.load().err().expect("an error");
    assert!(error.contains(&path(&run.folder, "state")), "{error}");
}

/// The bar cuts a long text, so the useful part must be the first one.
fn bar_text(run: &mut Run) -> String {
    let error = run.load().err().expect("an error");
    run.state.reason(&error).to_owned()
}

/// The file does not have the changes of the stick.
#[test]
fn a_later_run_needs_the_same_stick_in_the_same_place() {
    let mut run = Run::new("menu-state-later");
    let mut machine = run.start();
    run.write_stick(7);
    run.state.save(&mut machine, 2 * FRAME, &run.slots).unwrap();
    run.state = state(&run.folder).unwrap();
    assert_eq!(run.load().unwrap().1, 2 * FRAME);

    run.write_stick(8);
    assert!(bar_text(&mut run).starts_with("the stick has different data"));
    assert_eq!(run.read_stick(), 8);
    run.write_stick(7);
    run.slots.stick.change(&mut machine);
    assert!(bar_text(&mut run).starts_with("the stick is not in the same place"));
    run.slots.stick.change(&mut machine);
    run.load().unwrap();
}

#[test]
fn a_save_never_replaces_a_file_that_is_not_a_state() {
    let run = Run::new("menu-state-other");
    let file = path(&run.folder, "state");
    fs::write(&file, "my text").unwrap();
    let error = state(&run.folder).err().expect("an error");
    assert!(error.contains(&file), "{error}");
}

/// What the program writes for the next run at its end.
fn kept(machine: &mut Machine) -> (Vec<ChangedPage>, KeptState) {
    (machine.nand.changes(), machine.syscon_state())
}

fn page(byte: u8) -> ChangedPage {
    ChangedPage::new(3, [byte; PAGE_SIZE]).unwrap()
}

/// The state has the page with 1 and the clock at 10 s. The machine then has 2 and 30 s.
fn run_with_later_files(name: &str) -> (Run, Machine) {
    let mut run = Run::new(name);
    let mut machine = run.start();
    let mut clock = machine.syscon_state();
    machine.nand.apply(&[page(1)]);
    clock.add_time(Duration::from_secs(10));
    machine.set_syscon_state(&clock);
    run.state.save(&mut machine, 2 * FRAME, &run.slots).unwrap();
    machine.nand.apply(&[page(2)]);
    clock.add_time(Duration::from_secs(20));
    machine.set_syscon_state(&clock);
    (run, machine)
}

#[test]
fn the_nand_and_the_clock_for_the_next_run_are_those_of_the_loaded_machine() {
    let (mut run, mut machine) = run_with_later_files("menu-state-kept");
    let later = kept(&mut machine);
    let mut new = run.new_machine();
    let mut expected = new.syscon_state();
    expected.add_time(Duration::from_secs(10));
    let (mut old, step) = run
        .state
        .replace(&mut machine, &mut run.slots, || Ok(new))
        .unwrap();
    assert_eq!(step, 2 * FRAME);
    assert_eq!(kept(&mut machine), (vec![page(1)], expected));
    assert_eq!(kept(&mut old), later);
}

#[test]
fn the_nand_and_the_clock_stay_after_a_load_that_fails() {
    let (mut run, mut machine) = run_with_later_files("menu-state-kept-error");
    let later = kept(&mut machine);
    assert_eq!(later.0, [page(2)]);
    fs::write(path(&run.folder, "state"), "text").unwrap();
    let new = run.new_machine();
    let result = run.state.replace(&mut machine, &mut run.slots, || Ok(new));
    assert!(result.is_err());
    assert_eq!(kept(&mut machine), later);
}

/// The user can use the file of a longer run.
#[test]
fn a_state_after_the_last_step_of_the_run_is_an_error() {
    let mut run = Run::new("menu-state-end");
    let mut machine = run.start();
    run.state.save(&mut machine, 9 * FRAME, &run.slots).unwrap();
    let error = run.load().err().expect("an error");
    assert!(error.contains("33333300"), "{error}");
}

/// The state is from the first image, so the new machine has the incorrect pages.
#[test]
fn a_nand_image_that_changed_during_the_run_is_an_error() {
    let mut run = Run::new("menu-state-image");
    let mut machine = run.start();
    run.state.save(&mut machine, 2 * FRAME, &run.slots).unwrap();
    fs::write(path(&run.folder, "nand"), vec![0xFE; IMAGE_SIZE]).unwrap();
    run.load().err().expect("a different image");
}

#[test]
fn the_reason_for_the_bar_has_no_path() {
    let mut run = Run::new("menu-state-reason");
    fs::write(path(&run.folder, "state"), "text").unwrap();
    let error = run.load().err().expect("an error");
    let file = path(&run.folder, "state");
    assert!(error.contains(&file), "{error}");
    let reason = run.state.reason(&error);
    assert!(!reason.contains(file.as_str()), "{reason}");
    assert!(error.ends_with(reason) && !reason.is_empty(), "{reason}");
}

/// The program gives this function to each load from the menu bar.
#[test]
#[cfg(target_arch = "x86_64")]
fn a_loaded_machine_uses_machine_code() {
    let mut run = Run::new("menu-state-jit");
    let mut machine = run.start();
    run.state.save(&mut machine, 2 * FRAME, &run.slots).unwrap();
    let files = ["rom", "nand", "keys"].map(|name| path(&run.folder, name));
    for (options, has_machine_code) in [(&[][..], true), (&["--interpreter"], false)] {
        let files = files.each_ref().map(String::as_str);
        let request = Request::new(files, "1000", options).unwrap();
        let make = || request.new_machine(GraphicsEngine::default());
        let (loaded, _) = run.state.load(&mut run.slots, make).unwrap();
        assert_eq!(loaded.cpu.has_translator(), has_machine_code);
    }
}

/// The GPU lost the pixels.
struct NoAnswer;

impl Renderer for NoAnswer {
    fn draw(&mut self, _: &Draw<'_>, _: &State, _: &mut Memory) -> Result<(), Fault> {
        Ok(())
    }

    fn write_back(&mut self, _: &Range<u64>, _: &mut Memory) -> Result<(), Fault> {
        Err(Fault::Renderer)
    }

    fn show(&mut self, _: &Framebuffer) -> Result<bool, Fault> {
        Ok(true)
    }
}

/// An invented list with one point.
const DRAW: [u32; 8] = [
    0x1008_0000, // the high bits of the addresses
    0x1280_0100, // through mode, positions of 16 bits
    0x0100_2000, // the vertices
    0x9C00_0000, // the color buffer
    0x9D04_0200, // its stride
    0xD500_0000 | 271 << 10 | 479,
    0x0400_0001, // draw
    0x0C00_0000, // end
];

/// The memory has old pixels, so the good state must stay in the file.
#[test]
fn only_a_load_permits_a_save_after_lost_pixels() {
    let mut run = Run::new("menu-state-pixels");
    let mut machine = run.start();
    run.state.save(&mut machine, 2 * FRAME, &run.slots).unwrap();
    let file = path(&run.folder, "state");
    let good = fs::read(&file).unwrap();

    let mut machine = run.machine_with(GraphicsEngine::with_renderer(Box::new(NoAnswer)));
    for (at, word) in (0x0810_0000..).step_by(4).zip(DRAW) {
        machine.bus.write32(PhysAddr(at), word).unwrap();
    }
    for (register, value) in [(0x108, 0x0810_0000), (0x100, 1)] {
        let at = PhysAddr(0x1D40_0000 + register);
        machine.bus.write32(at, value).unwrap();
    }
    for number in 1..=3 {
        let result = run.state.save(&mut machine, 3 * FRAME, &run.slots);
        assert!(result.is_err(), "save {number}");
        assert!(fs::read(&file).unwrap() == good, "save {number}");
    }

    let new = run.new_machine();
    let make = || Ok(new);
    run.state
        .replace(&mut machine, &mut run.slots, make)
        .unwrap();
    run.state.save(&mut machine, 3 * FRAME, &run.slots).unwrap();
}
