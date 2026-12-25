//! "Save" and "Load" of the menu bar, without a window.

#[path = "program/temporary.rs"]
mod temporary;

use psp::{
    boot,
    menu::Place,
    menu_state::MenuState,
    slot::{Removals, Slot, Slots},
    stick_image::StickImage,
};
use psp_core::{
    access::Access,
    address::PhysAddr,
    graphics_engine::GraphicsEngine,
    machine::Machine,
    memory_stick::{SECTOR_SIZE, Storage},
    nand::IMAGE_SIZE,
};
use std::fs;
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
        let files = ["rom", "nand", "keys"].map(|name| path(&self.folder, name));
        let engine = GraphicsEngine::default();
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
    MenuState::new(&file, &rom, &nand).map_err(|error| error.to_string())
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
    run.load().err().expect("a different stick");
    assert_eq!(run.read_stick(), 8);
    run.write_stick(7);
    run.slots.stick.change(&mut machine);
    run.load().err().expect("the stick is outside");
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
