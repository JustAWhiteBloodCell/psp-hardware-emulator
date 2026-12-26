use psp_core::{
    clock_ratio::ClockRatio, device::Device, fault::Fault, memory::Memory, warning::Warning,
};

const DEVICE: &str = "clock ratio";
const CPU: u32 = 0;
const BUS: u32 = 4;

fn write(clocks: &mut ClockRatio, offset: u32, value: u32) -> Result<(), Fault> {
    clocks.write(offset, value, &mut Memory::new([0; 0x1000]))
}

#[test]
fn the_clocks_start_with_the_full_frequency() {
    let mut clocks = ClockRatio::default();
    for offset in [CPU, BUS] {
        assert_eq!(clocks.read(offset), Ok(0x01FF_01FF));
    }
}

#[test]
fn a_ratio_of_one_gives_no_warning() {
    let mut clocks = ClockRatio::default();
    for offset in [CPU, BUS] {
        assert_eq!(write(&mut clocks, offset, 0x0002_0002), Ok(()));
        assert_eq!(clocks.read(offset), Ok(0x0002_0002));
    }
    assert_eq!(clocks.warnings(), []);
}

#[test]
fn a_different_bus_ratio_keeps_its_value_and_gives_a_warning() {
    let mut clocks = ClockRatio::default();
    for offset in [CPU, BUS] {
        assert_eq!(write(&mut clocks, offset, 0x0001_0002), Ok(()));
        assert_eq!(clocks.read(offset), Ok(0x0001_0002));
    }
    let warning = Warning {
        device: DEVICE,
        what: "the emulator keeps 111 MHz for the bus ratio".into(),
        value: 0x0001_0002,
        count: 1,
    };
    assert_eq!(clocks.warnings(), [warning]);
}

/// The driver refuses a ratio above 1. We do not know the speed for these values.
#[test]
fn an_unknown_cpu_ratio_keeps_its_value_and_gives_a_warning() {
    for value in [0x0000_0002, 0x0003_0002] {
        let mut clocks = ClockRatio::default();
        assert_eq!(write(&mut clocks, CPU, value), Ok(()));
        assert_eq!(clocks.read(CPU), Ok(value));
        let warning = Warning {
            device: DEVICE,
            what: "the emulator keeps the old speed for the CPU ratio".into(),
            value,
            count: 1,
        };
        assert_eq!(clocks.warnings(), [warning]);
    }
}

#[test]
fn an_unknown_bit_and_a_denominator_of_0_are_faults() {
    let mut clocks = ClockRatio::default();
    let cases = [
        (0x01FF_03FF, "the ratio bits", 0x0200),
        (0x0200_0001, "the ratio bits", 0x0200_0000),
        (0x01FF_0000, "the denominator", 0),
    ];
    for (written, what, value) in cases {
        let fault = Fault::Unsupported {
            device: DEVICE,
            what,
            value,
        };
        assert_eq!(write(&mut clocks, CPU, written), Err(fault));
        assert_eq!(clocks.read(CPU), Ok(0x01FF_01FF));
    }
}

#[test]
fn an_unknown_register_is_a_fault() {
    let mut clocks = ClockRatio::default();
    let fault = Fault::Register {
        device: DEVICE,
        offset: 8,
    };
    assert_eq!(clocks.read(8), Err(fault));
    assert_eq!(write(&mut clocks, 8, 0x01FF_01FF), Err(fault));
}
