use psp_core::{
    device::Device, fault::Fault, memory::Memory, processor::Processor,
    system_registers::SystemRegisters, warning::Warning,
};

const DEVICE: &str = "system registers";
const RESET: u32 = 0x4C;
const CPU: u32 = 1 << 1;

struct Chip {
    registers: SystemRegisters,
    memory: Memory,
}

impl Chip {
    fn new() -> Self {
        Self {
            registers: SystemRegisters::new(0x20),
            memory: Memory::new([0; 0x1000]),
        }
    }

    fn write(&mut self, offset: u32, value: u32) -> Result<(), Fault> {
        self.registers.write(offset, value, &mut self.memory)
    }
}

#[test]
fn enable_registers_keep_their_known_bits() {
    let mut chip = Chip::new();
    for (offset, value) in [
        (0x3C, 0x0000_0001),
        (0x4C, 0x0000_0408),
        (0x50, 0x0000_608E),
        (0x54, 0x0000_0190),
        (0x58, 0x0080_0000),
        (0x5C, 0x0000_003F),
        (0x60, 0x0010_0001),
        (0x64, 0x0000_0010),
        (0x70, 0x0000_0004),
        (0x74, 0x0000_0001),
        (0x78, 0x0000_0802),
        (0x7C, 0x8000_0010),
    ] {
        assert_eq!(chip.write(offset, value), Ok(()), "{offset:#x}");
        assert_eq!(chip.registers.read(offset), Ok(value), "{offset:#x}");
    }
}

#[test]
fn a_bit_that_we_do_not_know_is_a_fault() {
    let mut chip = Chip::new();
    let fault = Fault::Unsupported {
        device: DEVICE,
        what: "the bus clock bits",
        value: 1 << 31,
    };
    assert_eq!(chip.write(0x50, 1 << 31 | 1 << 13), Err(fault));
    assert_eq!(chip.registers.read(0x50), Ok(0));
}

#[test]
fn a_cpu_reset_is_one_request() {
    let mut chip = Chip::new();
    chip.write(RESET, 0).unwrap();
    assert!(!chip.registers.take_cpu_reset());

    chip.write(RESET, CPU | 1 << 3).unwrap();
    assert_eq!(chip.registers.read(RESET), Ok(1 << 3));
    assert!(chip.registers.take_cpu_reset());
    assert!(!chip.registers.take_cpu_reset());
}

#[test]
fn the_chip_shows_its_version_and_32_mib() {
    assert_eq!(Chip::new().registers.read(0x40), Ok(0x2000_0001));
}

/// The 1.50 kernel does this. See docs/hardware/sysreg.md#memory-size-and-version
#[test]
fn a_program_can_select_32_mib_but_not_change_the_version() {
    let mut chip = Chip::new();
    for value in [0x2000_0001, 0x0000_0001] {
        assert_eq!(chip.write(0x40, value), Ok(()));
        assert_eq!(chip.registers.read(0x40), Ok(0x2000_0001));
    }
}

#[test]
fn a_different_memory_size_is_a_fault() {
    let mut chip = Chip::new();
    for value in [0x2000_0000, 0x2000_0002, 0x2000_0005, 0x2000_000A] {
        let fault = Fault::Unsupported {
            device: "system registers",
            what: "the memory size",
            value,
        };
        assert_eq!(chip.write(0x40, value), Err(fault));
    }
}

/// The IPL of 6.61 does this. See docs/hardware/sysreg.md#memory-size-and-version
#[test]
fn the_unknown_field_beside_the_memory_size_keeps_its_value() {
    let mut chip = Chip::new();
    assert_eq!(chip.write(0x40, 0x2000_0009), Ok(()));
    assert_eq!(chip.registers.read(0x40), Ok(0x2000_0009));
    let warning = Warning {
        device: DEVICE,
        what: "does not know the field beside the memory size, with the value".into(),
        value: 2,
        count: 1,
    };
    assert_eq!(chip.registers.warnings(), [warning]);

    assert_eq!(chip.write(0x40, 0x2000_0001), Ok(()));
    assert_eq!(chip.registers.read(0x40), Ok(0x2000_0001));
}

#[test]
fn a_frequency_change_is_complete_immediately() {
    let mut chip = Chip::new();
    chip.write(0x68, 0x83).unwrap();
    assert_eq!(chip.registers.read(0x68), Ok(3));
}

/// The clock of the bus stays the same. For an unknown index, also the CPU keeps its speed.
#[test]
fn a_different_pll_index_gives_a_warning() {
    let mut chip = Chip::new();
    assert_eq!(chip.registers.read(0x68), Ok(3));
    chip.write(0x68, 0x83).unwrap();
    assert_eq!(chip.registers.warnings(), []);
    chip.write(0x68, 0x85).unwrap();
    let warning = |what: &'static str, value| Warning {
        device: DEVICE,
        what: what.into(),
        value,
        count: 1,
    };
    let bus = "the emulator keeps 111 MHz for the bus at the PLL index";
    assert_eq!(chip.registers.warnings(), [warning(bus, 5)]);
    chip.write(0x68, 0x86).unwrap();
    let cpu = "the emulator keeps the old speed for the PLL index";
    let expected = [warning(bus, 5), warning(cpu, 6), warning(bus, 6)];
    assert_eq!(chip.registers.warnings(), expected);
}

#[test]
fn there_is_no_active_nmi() {
    let mut chip = Chip::new();
    chip.write(0x04, u32::MAX).unwrap();
    assert_eq!(chip.registers.read(0x00), Ok(0));
}

#[test]
fn an_unknown_register_is_a_fault() {
    let mut chip = Chip::new();
    for offset in [0x84, 0x8C] {
        let fault = Fault::Register {
            device: DEVICE,
            offset,
        };
        assert_eq!(chip.registers.read(offset), Err(fault));
        assert_eq!(chip.write(offset, 0), Err(fault));
    }
}

/// No real console has this number. See docs/hardware/sysreg.md#fuse-id
#[test]
fn the_fuse_id_is_artificial_and_each_run_tells_it() {
    let mut chip = Chip::new();
    assert_eq!(chip.registers.warnings(), []);
    assert_eq!(chip.registers.read(0x90), Ok(0x5678_9ABC));
    assert_eq!(chip.registers.read(0x94), Ok(0x0000_1234));
    let warning = |value| Warning {
        device: DEVICE,
        what: "gave an artificial fuse ID for the register".into(),
        value,
        count: 1,
    };
    assert_eq!(chip.registers.warnings(), [warning(0x90), warning(0x94)]);
}

#[test]
fn the_fuse_id_is_read_only() {
    for offset in [0x90, 0x94] {
        let fault = Fault::Register {
            device: DEVICE,
            offset,
        };
        assert_eq!(Chip::new().write(offset, 0), Err(fault));
    }
}

/// The start of the driver sets bit 0, and a restart of the system also sets bit 1.
#[test]
fn the_memory_stick_connection_has_two_known_bits() {
    let mut chip = Chip::new();
    for value in [1, 3] {
        assert_eq!(chip.write(0x74, value), Ok(()));
        assert_eq!(chip.registers.read(0x74), Ok(value));
    }
    let fault = Fault::Unsupported {
        device: DEVICE,
        what: "the Memory Stick connection bits",
        value: 0x10,
    };
    assert_eq!(chip.write(0x74, 0x13), Err(fault));
}

/// See docs/hardware/sysreg.md#memory-stick-connection
#[test]
fn no_memory_stick_is_connected() {
    let mut chip = Chip::new();
    assert_eq!(chip.registers.read(0x80), Ok(0));
    for value in [0, 0x0600] {
        assert_eq!(chip.write(0x80, value), Ok(()));
        assert_eq!(chip.registers.read(0x80), Ok(0));
    }
    let fault = Fault::Unsupported {
        device: DEVICE,
        what: "the Memory Stick state bits",
        value: 7,
    };
    assert_eq!(chip.write(0x80, 0x0207), Err(fault));
}

/// See docs/hardware/sysreg.md#memory-stick-connection
#[test]
fn a_memory_stick_gives_its_state_and_its_changes() {
    const INSERTED: u64 = 1 << 60;
    const REMOVED: u64 = 1 << 61;
    let mut chip = Chip::new();
    assert_eq!(chip.registers.interrupts(), 0);
    chip.registers.insert_memory_stick();
    assert_eq!(chip.registers.read(0x80), Ok(0x0300));
    assert_eq!(chip.registers.interrupts(), INSERTED);
    chip.registers.remove_memory_stick();
    assert_eq!(chip.registers.read(0x80), Ok(0x0600));
    assert_eq!(chip.registers.interrupts(), INSERTED | REMOVED);

    chip.write(0x80, 0x0200).unwrap();
    assert_eq!(chip.registers.read(0x80), Ok(0x0400));
    assert_eq!(chip.registers.interrupts(), REMOVED);
    chip.registers.insert_memory_stick();
    chip.write(0x80, 0).unwrap();
    assert_eq!(chip.registers.read(0x80), Ok(0x0700));
    chip.write(0x80, 0x0600).unwrap();
    assert_eq!(chip.registers.read(0x80), Ok(0x0100));
    assert_eq!(chip.registers.interrupts(), 0);
}

#[test]
fn the_fuse_configuration_is_0_and_read_only() {
    let mut chip = Chip::new();
    let fault = Fault::Register {
        device: DEVICE,
        offset: 0x98,
    };
    assert_eq!(chip.registers.read(0x98), Ok(0));
    assert_eq!(chip.write(0x98, 0), Err(fault));
}

/// 37 MHz x 9 = 333 MHz. See docs/hardware/sysreg.md#pll-multiplier
#[test]
fn the_pll_multiplier_is_9() {
    let mut chip = Chip::new();
    assert_eq!(chip.registers.read(0xFC), Ok(9 << 8));
    let fault = Fault::Register {
        device: DEVICE,
        offset: 0xFC,
    };
    assert_eq!(chip.write(0xFC, 0), Err(fault));
}

/// sysreg.prx 1.50 has one bit for each audio clock. See docs/hardware/sysreg.md#clock-select
#[test]
fn the_audio_clocks_have_a_source() {
    let mut chip = Chip::new();
    for bit in [16, 17] {
        assert_eq!(chip.write(0x60, 1 << bit), Ok(()), "bit {bit}");
        assert_eq!(chip.registers.read(0x60), Ok(1 << bit), "bit {bit}");
    }
}

/// The bus is the way of the main CPU. See docs/hardware/sysreg.md#two-cpus
#[test]
fn the_main_cpu_can_use_the_interrupt_and_the_semaphore() {
    let mut chip = Chip::new();
    assert_eq!(chip.write(0x44, 1), Ok(()));
    assert!(chip.registers.link.take_interrupt(Processor::MediaEngine));
    assert_eq!(chip.write(0x48, 1), Ok(()));
    assert_eq!(chip.registers.read(0x48), Ok(1));
}
