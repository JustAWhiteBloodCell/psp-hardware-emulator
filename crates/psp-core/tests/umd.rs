use psp_core::{device::Device, fault::Fault, memory::Memory, umd::Umd, warning::Warning};

const RESET: u32 = 0x08;
const COMMAND: u32 = 0x10;
const MODE: u32 = 0x18;
const STATE: u32 = 0x1C;
const INTERRUPTS: u32 = 0x20;
const CLEAR: u32 = 0x24;
const ENABLE: u32 = 0x28;
const DISABLE: u32 = 0x2C;
const ERROR: u32 = 0x30;
const SETTING: u32 = 0x38;

const DRIVER_INTERRUPTS: u32 = 0xF_00F3;
const LINE: u64 = 1 << 6;

fn write(umd: &mut Umd, offset: u32, value: u32) -> Result<(), Fault> {
    umd.write(offset, value, &mut Memory::new([0; 0x1000]))
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: "UMD controller",
        what,
        value,
    }
}

/// See docs/hardware/umd.md#start
#[test]
fn the_controller_starts_with_no_error_and_no_command() {
    let mut umd = Umd::default();
    for offset in [RESET, MODE, STATE, INTERRUPTS, ENABLE, ERROR, SETTING] {
        assert_eq!(umd.read(offset), Ok(0));
    }
    assert_eq!(umd.interrupts(), 0);
}

#[test]
fn the_driver_can_set_up_the_controller() {
    let mut umd = Umd::default();
    for (offset, value) in [(RESET, 1), (SETTING, 4)] {
        write(&mut umd, offset, value).unwrap();
        assert_eq!(umd.read(offset), Ok(value));
    }
    for offset in (0x40..0x90).step_by(4) {
        write(&mut umd, offset, 0x0810_0000 + offset).unwrap();
        assert_eq!(umd.read(offset), Ok(0x0810_0000 + offset));
    }
}

#[test]
fn each_interrupt_has_a_bit_to_enable_and_a_bit_to_disable_it() {
    let mut umd = Umd::default();
    write(&mut umd, ENABLE, 0xF_0003).unwrap();
    write(&mut umd, ENABLE, 0xF0).unwrap();
    assert_eq!(umd.read(ENABLE), Ok(DRIVER_INTERRUPTS));
    assert_eq!(umd.read(DISABLE), Ok(0));
    write(&mut umd, DISABLE, 1).unwrap();
    assert_eq!(umd.read(ENABLE), Ok(0xF_00F2));
}

/// The driver waits for this interrupt with no time limit.
#[test]
fn commands_1_and_2_end_with_an_interrupt() {
    for command in [0x101, 0x102] {
        let mut umd = Umd::default();
        write(&mut umd, ENABLE, DRIVER_INTERRUPTS).unwrap();
        write(&mut umd, COMMAND, command).unwrap();
        assert_eq!(umd.interrupts(), LINE);
        assert_eq!(umd.read(INTERRUPTS), Ok(1));
        assert_eq!(umd.read(ERROR), Ok(0));
        write(&mut umd, DISABLE, 1).unwrap();
        assert_eq!(umd.interrupts(), 0);
        assert_eq!(umd.read(CLEAR), Ok(0));
        write(&mut umd, CLEAR, 1).unwrap();
        assert_eq!(umd.read(INTERRUPTS), Ok(0));
        write(&mut umd, ENABLE, 1).unwrap();
        assert_eq!(umd.interrupts(), 0);
    }
}

#[test]
fn command_11_ends_with_no_interrupt() {
    let mut umd = Umd::default();
    write(&mut umd, ENABLE, DRIVER_INTERRUPTS).unwrap();
    write(&mut umd, COMMAND, 0x10B).unwrap();
    assert_eq!(umd.interrupts(), 0);
    assert_eq!(umd.read(INTERRUPTS), Ok(0));
}

#[test]
fn each_command_with_no_known_work_gives_a_warning() {
    let mut umd = Umd::default();
    assert_eq!(umd.warnings(), []);
    let commands = [0x10B, 0x101, 0x102];
    for command in commands {
        write(&mut umd, COMMAND, command).unwrap();
    }
    let expected = commands.map(|value| Warning {
        device: "UMD controller",
        what: "did no work for command",
        value,
        count: 1,
    });
    assert_eq!(umd.warnings(), expected);
}

#[test]
fn all_other_commands_are_faults() {
    let mut umd = Umd::default();
    for command in [0, 1, 0x100, 0x103, 0x109, 0x10A, 0x10C, 0x201] {
        assert_eq!(
            write(&mut umd, COMMAND, command),
            Err(unsupported("the command", command))
        );
    }
}

#[test]
fn an_unknown_bit_is_a_fault() {
    let mut umd = Umd::default();
    for (offset, value) in [
        (RESET, 2),
        (SETTING, 1),
        (CLEAR, 4),
        (ENABLE, 0x100),
        (DISABLE, 8),
    ] {
        assert_eq!(
            write(&mut umd, offset, value),
            Err(unsupported("the register value", value))
        );
    }
}

#[test]
fn an_unknown_register_is_a_fault() {
    let mut umd = Umd::default();
    let fault = |offset| Fault::Register {
        device: "UMD controller",
        offset,
    };
    for offset in [0x00, 0x04, 0x14, 0x34, 0x3C, 0x90] {
        assert_eq!(umd.read(offset), Err(fault(offset)));
        assert_eq!(write(&mut umd, offset, 0), Err(fault(offset)));
    }
    for offset in [MODE, STATE, INTERRUPTS, ERROR] {
        assert_eq!(write(&mut umd, offset, 0), Err(fault(offset)));
    }
}
