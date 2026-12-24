use psp_core::{
    graphics_engine::GraphicsEngine,
    kirk::keys::Keys,
    machine::Machine,
    nand::{IMAGE_SIZE, NandImage},
    saved_state::{Origin, StateError, StateFile},
};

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

/// Not all devices have their state yet. The error names the first one of them.
#[test]
fn a_machine_does_not_save_an_incomplete_state() {
    let nand = NandImage::new(vec![0xFF; IMAGE_SIZE]).unwrap();
    let keys = Keys::parse("kirk1 = 11111111111111111111111111111111").unwrap();
    let mut machine = Machine::new([0; 0x1000], nand, keys, GraphicsEngine::default());
    let error = machine.save_state(&Origin::new(b"rom", b"image"), 0);
    let StateError::NotWritten(name) = error.unwrap_err() else {
        panic!("a different error");
    };
    assert!(name.contains("psp_core"), "{name}");
}
