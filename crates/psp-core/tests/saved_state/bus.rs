use psp_core::{
    access::Access,
    address::PhysAddr,
    bus::Bus,
    device::Device,
    fault::Fault,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
};

const TIMER: PhysAddr = PhysAddr(0x1C60_0000);
const MAIN_RAM: PhysAddr = PhysAddr(0x0800_0000);
const RESET_VECTOR: PhysAddr = PhysAddr(0x1FC0_0000);
const LINE: u64 = 1 << 5;
const PERIOD: u32 = 1000;

/// Gives an interrupt when its time is over. A read shows the remaining time.
struct Timer(u32);

impl Device for Timer {
    fn read(&mut self, _: u32) -> Result<u32, Fault> {
        Ok(self.0)
    }

    fn write(&mut self, _: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        self.0 = value;
        Ok(())
    }

    fn interrupts(&self) -> u64 {
        if self.0 == 0 { LINE } else { 0 }
    }

    fn advance(&mut self, cycles: u32) {
        self.0 = self.0.saturating_sub(cycles);
    }

    fn cycles_to_event(&self) -> Option<u64> {
        (self.0 != 0).then_some(self.0.into())
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: "timer",
            version: 1,
        };
        let Self(remaining) = self;
        file.section(id, |section| section.value(remaining))
    }
}

/// The small memory of the Media Engine, because a debug build needs 1 s for a complete memory.
fn bus() -> Bus {
    bus_with(Memory::local_ram())
}

fn complete_bus() -> Bus {
    bus_with(Memory::new([7; 0x1000]))
}

fn bus_with(memory: Memory) -> Bus {
    let mut bus = Bus::new(memory);
    bus.check_events(false);
    bus.attach(TIMER, 4, Box::new(Timer(PERIOD)));
    bus
}

fn save(bus: &mut Bus) -> Vec<u8> {
    let mut file = StateFile::save();
    bus.state(&mut file).unwrap();
    file.into_bytes().unwrap()
}

fn load(bytes: &[u8]) -> Result<Bus, StateError> {
    load_into(bus(), bytes)
}

fn load_into(mut bus: Bus, bytes: &[u8]) -> Result<Bus, StateError> {
    let mut file = StateFile::load(bytes)?;
    bus.state(&mut file)?;
    file.end()?;
    Ok(bus)
}

/// The devices get their cycles later, so the bus must keep the waiting ones.
#[test]
fn the_time_continues_in_the_same_cycle() {
    for elapsed in [0, 1, PERIOD - 1, PERIOD, PERIOD + 1] {
        let mut bus = bus();
        bus.advance(elapsed);
        let mut loaded = load(&save(&mut bus)).unwrap();
        for more in 0..3 {
            let line = if elapsed + more < PERIOD { 0 } else { LINE };
            assert_eq!(bus.interrupts(), line, "{elapsed} cycles and {more}");
            assert_eq!(loaded.interrupts(), line, "{elapsed} cycles and {more}");
            bus.advance(1);
            loaded.advance(1);
        }
        let time = [&mut bus, &mut loaded].map(|bus| bus.read32(TIMER).unwrap());
        assert_eq!(time[0], time[1], "{elapsed} cycles");
    }
}

/// The machine moves a word for the audio only after a change.
#[test]
fn a_change_stays_a_change() {
    let mut bus = bus();
    for has_change in [true, false] {
        let mut loaded = load(&save(&mut bus)).unwrap();
        assert_eq!(loaded.take_change(), has_change);
        assert_eq!(bus.take_change(), has_change);
    }
}

#[test]
fn a_debug_build_can_load_the_state_of_a_release_build() {
    let mut bus = bus();
    bus.advance(10);
    let mut loaded = load(&save(&mut bus)).unwrap();
    loaded.check_events(true);
    loaded.advance(1);
    assert_eq!(loaded.interrupts(), 0);
    assert_eq!(loaded.read32(TIMER), Ok(PERIOD - 11));
}

#[test]
fn each_memory_keeps_its_bytes() {
    // The first and the last word of the main RAM, the scratchpad, the graphics memory and
    // the shared RAM.
    let places = [
        0x0800_0000,
        0x09FF_FFFC,
        0x0001_0000,
        0x0001_3FFC,
        0x0400_0000,
        0x041F_FFFC,
        0x1FD0_0000,
        0x1FD0_1FFC,
    ];
    let mut bus = complete_bus();
    for (at, value) in places.into_iter().zip(1..) {
        bus.write32(PhysAddr(at), value).unwrap();
    }
    let mut loaded = load_into(complete_bus(), &save(&mut bus)).unwrap();
    for (at, value) in places.into_iter().zip(1..) {
        assert_eq!(loaded.read32(PhysAddr(at)), Ok(value), "{at:#x}");
    }
    assert_eq!(loaded.read32(RESET_VECTOR), Ok(0x0707_0707), "the ROM");
}

/// A CPU reset puts the shared RAM at the address of the boot ROM.
#[test]
fn a_hidden_boot_rom_stays_hidden() {
    let mut bus = complete_bus();
    bus.write32(PhysAddr(0x1FD0_0000), 5).unwrap();
    bus.memory.hide_boot_rom();
    let mut loaded = load_into(complete_bus(), &save(&mut bus)).unwrap();
    assert_eq!(loaded.read32(RESET_VECTOR), Ok(5));
    assert!(!loaded.contains(PhysAddr(0x1FD0_0000)));
}

#[test]
fn a_memory_without_a_boot_rom_cannot_get_one() {
    let mut bus = complete_bus();
    let bytes = save(&mut bus);
    bus.memory.hide_boot_rom();
    let error = load_into(bus, &bytes).err().unwrap();
    assert!(error.to_string().contains("memory map"), "{error}");
}

/// A device without its state must not get lost without a message.
#[test]
fn a_device_without_a_state_is_an_error() {
    struct Forgetful;
    impl Device for Forgetful {
        fn read(&mut self, _: u32) -> Result<u32, Fault> {
            Ok(0)
        }

        fn write(&mut self, _: u32, _: u32, _: &mut Memory) -> Result<(), Fault> {
            Ok(())
        }
    }
    let mut bus = bus();
    bus.attach(PhysAddr(0x1C70_0000), 4, Box::new(Forgetful));
    let error = bus.state(&mut StateFile::save()).unwrap_err();
    assert!(error.to_string().contains("Forgetful"), "{error}");
}

/// The state never contains the boot ROM, because a user can have a real dump.
#[test]
fn the_boot_rom_is_not_in_the_state() {
    const SIGN: [u8; 8] = *b"BOOT ROM";
    let mut rom = [0; 0x1000];
    rom[0x100..0x108].copy_from_slice(&SIGN);
    let mut bus = Bus::new(Memory::new(rom));
    let bytes = save(&mut bus);
    assert!(!bytes.windows(8).any(|window| window == SIGN));
    bus.memory
        .slice_mut(MAIN_RAM, 8)
        .unwrap()
        .copy_from_slice(&SIGN);
    assert!(save(&mut bus).windows(8).any(|window| window == SIGN));
}
