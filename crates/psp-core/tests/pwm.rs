use psp_core::{device::Device, fault::Fault, memory::Memory, pwm::Pwm};

const DEVICE: &str = "PWM";
const CHANNEL_SIZE: u32 = 0x20;

fn write(pwm: &mut Pwm, offset: u32, value: u32) -> Result<(), Fault> {
    pwm.write(offset, value, &mut Memory::new([0; 0x1000]))
}

/// The sequence of pwm.prx 1.50. See docs/hardware/pwm.md
#[test]
fn each_channel_keeps_its_settings() {
    let mut pwm = Pwm::default();
    for channel in 0..3 {
        let base = channel * CHANNEL_SIZE;
        assert_eq!(pwm.read(base + 0x04), Ok(0));
        let settings = [(0x00, 0x3F - channel), (0x10, 0xFFFF), (0x14, channel)];
        for (offset, value) in settings {
            write(&mut pwm, base + offset, value).unwrap();
        }
        write(&mut pwm, base + 0x08, 1).unwrap();
        write(&mut pwm, base + 0x04, 1).unwrap();
        for (offset, value) in settings {
            assert_eq!(pwm.read(base + offset), Ok(value));
        }
        assert_eq!(pwm.read(base + 0x04), Ok(1));
    }
}

#[test]
fn an_update_is_complete_immediately() {
    let mut pwm = Pwm::default();
    write(&mut pwm, 0x08, 1).unwrap();
    assert_eq!(pwm.read(0x08), Ok(0));
}

#[test]
fn unknown_bits_and_registers_are_faults() {
    let mut pwm = Pwm::default();
    for (offset, value) in [(0x00, 0x40), (0x04, 2), (0x08, 2), (0x10, 1 << 16)] {
        let fault = Fault::Unsupported {
            device: DEVICE,
            what: "the value of a channel register",
            value,
        };
        assert_eq!(write(&mut pwm, offset, value), Err(fault));
    }
    for offset in [0x0C, 3 * CHANNEL_SIZE] {
        let fault = Fault::Register {
            device: DEVICE,
            offset,
        };
        assert_eq!(pwm.read(offset), Err(fault));
        assert_eq!(write(&mut pwm, offset, 0), Err(fault));
    }
}
