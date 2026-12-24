use psp_core::{
    address::PhysAddr,
    bus::Bus,
    device::Device,
    fault::Fault,
    memory::Memory,
    saved_state::{StateError, StateFile},
    warning::{Warning, Warnings},
};
use std::{cell::RefCell, rc::Rc};

fn warning(value: u32, count: u64) -> Warning {
    Warning {
        device: "disc",
        what: "no motor for command".into(),
        value,
        count,
    }
}

fn disc(values: &[u32]) -> Warnings {
    let mut warnings = Warnings::new("disc");
    for &value in values {
        warnings.add("no motor for command", value);
    }
    warnings
}

#[test]
fn equal_warnings_use_one_entry() {
    let expected = [warning(1, 2), warning(2, 1)];
    assert_eq!(disc(&[1, 2, 1]).list(), expected);
}

#[test]
fn a_warning_tells_the_number_of_times_only_if_it_repeats() {
    let text = |count| warning(0x1D, count).to_string();
    assert_eq!(text(1), "disc: no motor for command 0x1d");
    assert_eq!(text(8), "disc: no motor for command 0x1d (8 times)");
}

struct Disc(Warnings);

impl Device for Disc {
    fn read(&mut self, _: u32) -> Result<u32, Fault> {
        Ok(0)
    }

    fn write(&mut self, _: u32, _: u32, _: &mut Memory) -> Result<(), Fault> {
        Ok(())
    }

    fn warnings(&self) -> Vec<Warning> {
        self.0.list().to_vec()
    }

    fn state(&mut self, _: &mut StateFile<'_>) -> Result<(), StateError> {
        Ok(())
    }
}

#[test]
fn the_bus_gives_the_warnings_of_all_devices() {
    let mut bus = Bus::new(Memory::new([0; 0x1000]));
    bus.attach(PhysAddr(0x1C10_0000), 4, Box::new(Disc(disc(&[1]))));
    let shared = Rc::new(RefCell::new(Disc(disc(&[2]))));
    bus.attach(PhysAddr(0x1C20_0000), 4, Box::new(shared));
    assert_eq!(bus.warnings(), [warning(1, 1), warning(2, 1)]);
}

/// A device can use an address as the value by accident.
#[test]
fn a_full_list_counts_the_other_warnings_in_one_last_entry() {
    let values: Vec<u32> = (0..100).collect();
    let mut warnings = disc(&values);
    warnings.add("no motor for command", 0);
    let list = warnings.list();
    assert_eq!(list.len(), 33);
    assert_eq!(list[0], warning(0, 2), "a known warning still counts");
    assert_eq!(list[31], warning(31, 1));
    let last = Warning {
        device: "disc",
        what: "more warnings than the list can keep, the last value is".into(),
        value: 99,
        count: 68,
    };
    assert_eq!(list[32], last);
}
