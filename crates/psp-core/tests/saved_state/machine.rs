use psp_core::{
    access::Access,
    address::{PhysAddr, VirtAddr},
    fault::Fault,
    graphics_engine::{
        GraphicsEngine, Stalls,
        renderer::{Draw, Renderer},
        state::State,
    },
    kirk::keys::Keys,
    machine::Machine,
    memory::Memory,
    nand::{IMAGE_SIZE, NandImage},
    saved_state::{Origin, StateError, StateFile},
    vfpu::Vfpu,
};
use std::ops::Range;

fn load(saved: &Origin, now: &Origin, is_rom_visible: bool) -> Result<bool, StateError> {
    let mut file = StateFile::save();
    saved.clone().state(&mut file).unwrap();
    let bytes = file.into_bytes().unwrap();
    let mut file = StateFile::load(&bytes).unwrap();
    let mut origin = now.clone();
    origin.state(&mut file)?;
    now.check(&origin, is_rom_visible)
}

#[test]
fn a_state_needs_its_image() {
    let saved = Origin::new(b"rom", b"image");
    let other = Origin::new(b"rom", b"other");
    for is_rom_visible in [false, true] {
        assert_eq!(load(&saved, &saved, is_rom_visible), Ok(true));
        assert_eq!(load(&saved, &other, is_rom_visible), Err(StateError::Image));
    }
}

/// We change our boot ROM sometimes. After its work, it is not important.
#[test]
fn a_state_needs_its_boot_rom_only_while_the_cpu_can_read_it() {
    let saved = Origin::new(b"rom", b"image");
    let other = Origin::new(b"new rom", b"image");
    assert_eq!(load(&saved, &other, true), Err(StateError::BootRom));
    assert_eq!(load(&saved, &other, false), Ok(false));
}

/// Each draw writes one pixel, which a GPU keeps until the engine asks for it.
struct Gpu;

const PIXEL: PhysAddr = PhysAddr(0x0400_0000);

impl Renderer for Gpu {
    fn draw(&mut self, _: &Draw<'_>, _: &State, _: &mut Memory) -> Result<(), Fault> {
        Ok(())
    }

    fn write_back(&mut self, _: &Range<u64>, memory: &mut Memory) -> Result<(), Fault> {
        memory.write(PIXEL, [1, 2, 3, 4])
    }
}

fn machine() -> Machine {
    let nand = NandImage::new(vec![0xFF; IMAGE_SIZE]).unwrap();
    let keys = Keys::parse("kirk1 = 11111111111111111111111111111111").unwrap();
    let engine = GraphicsEngine::with_renderer(Box::new(Gpu)).with_stalls(Stalls::Fast);
    Machine::new([0; 0x1000], nand, keys, engine)
}

fn origin() -> Origin {
    Origin::new(b"rom", b"image")
}

/// A list draws a point and then waits. The save puts the pixels into the memory first.
#[test]
fn a_saved_machine_has_the_pixels_of_the_gpu() {
    let list = [
        0x1008_0000,
        0x0100_2000,
        0x1280_0100,
        0x9D04_0200,
        0xD500_0000 | 271 << 10 | 479,
        0x0400_0001,
    ];
    let mut machine = machine();
    for (at, command) in (0x0800_1000..).step_by(4).zip(list) {
        machine.bus.write32(PhysAddr(at), command).unwrap();
    }
    for (offset, value) in [(0x108, 0x0800_1000), (0x10C, 0x0800_1018), (0x100, 1)] {
        let at = PhysAddr(0x1D40_0000 + offset);
        machine.bus.write32(at, value).unwrap();
    }
    let bytes = machine.save_state(&origin(), 5).unwrap();
    let mut loaded = self::machine().load_state(&origin(), &bytes).unwrap();
    assert_eq!(loaded.step, 5);
    assert_eq!(loaded.machine.bus.read32(PIXEL), Ok(0x0403_0201));
}

#[test]
fn a_machine_refuses_a_state_without_its_hash() {
    let bytes = machine().state_without_hash(&origin(), 7).unwrap();
    let error = machine().load_state(&origin(), &bytes).err();
    assert_eq!(error, Some(StateError::Damaged));
    let file = machine().save_state(&origin(), 7).unwrap();
    assert!(
        file.strip_prefix(&bytes[..])
            .is_some_and(|hash| hash.len() == 20)
    );
}

/// Each load gives a new machine or an error.
#[test]
fn a_machine_refuses_a_state_that_is_not_for_it() {
    let bytes = machine().save_state(&origin(), 0).unwrap();
    let other_rom = Origin::new(b"new rom", b"image");
    let error = machine().load_state(&other_rom, &bytes).err();
    assert_eq!(error, Some(StateError::BootRom));
    let other_image = Origin::new(b"rom", b"other");
    let error = machine().load_state(&other_image, &bytes).err();
    assert_eq!(error, Some(StateError::Image));
    let error = machine().load_state(&origin(), &bytes[1..]).err();
    assert_eq!(error, Some(StateError::Damaged));
}

/// `lui` and `mtc0` switch the VFPU on. Then come `vpfxt` with a negative `x` and
/// `vcrsp.t C200, C000, C100`.
const WITH_WARNING: [u32; 4] = [0x3C08_4000, 0x4088_6000, 0xDD01_00E4, 0xF284_8008];

#[test]
fn a_saved_machine_keeps_the_warnings_of_the_vfpu() {
    let mut machine = machine();
    for (at, instruction) in (0x0880_0000..).step_by(4).zip(WITH_WARNING) {
        machine.bus.write32(PhysAddr(at), instruction).unwrap();
    }
    machine.cpu.set_pc(VirtAddr(0x8880_0000));
    machine.run(&mut 0, 4).unwrap();
    let warnings = machine.warnings();
    assert!(warnings.iter().any(|warning| warning.device == "VFPU"));
    let bytes = machine.save_state(&origin(), 4).unwrap();
    let loaded = self::machine().load_state(&origin(), &bytes).unwrap();
    assert_eq!(loaded.machine.warnings(), warnings);
}

#[test]
fn an_old_state_has_no_warnings_of_the_vfpu() {
    let bytes = StateFile::save().into_bytes().unwrap();
    let mut file = StateFile::load(&bytes).unwrap();
    let mut vfpu = Vfpu::new();
    assert_eq!(vfpu.state_of_warnings(&mut file), Ok(()));
    assert_eq!(vfpu.warnings(), []);
}
