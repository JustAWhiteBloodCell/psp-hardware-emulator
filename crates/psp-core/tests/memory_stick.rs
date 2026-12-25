use psp_core::{
    device::{Device, Narrow},
    fault::Fault,
    memory::Memory,
    memory_stick::MemoryStick,
};

const DEVICE: &str = "Memory Stick controller";
const STATUS: u32 = 0x04;
const CONTROL: u32 = 0x3C;
const TRANSFER: u32 = 0x00;
const PACKET: u32 = 0x30;
const FIFO: u32 = 0x34;
const RESULT: u32 = 0x38;
const REQUEST: u32 = 0x40;

/// The controller can start a packet.
const READY: u32 = 1 << 12 | 1 << 5;
/// The controller waits for the CPU to move data.
const MOVES_DATA: u32 = 1 << 14 | 1 << 5;
const NO_ANSWER: u32 = 1 << 8;
const LINE: u64 = 1 << 7;

fn read(controller: &mut MemoryStick, offset: u32) -> Option<Result<u32, Fault>> {
    controller.read_narrow(offset, Narrow::Bits16)
}

fn write(controller: &mut MemoryStick, offset: u32, value: u32) -> Option<Result<(), Fault>> {
    let mut memory = Memory::new([0; 0x1000]);
    controller.write_narrow(offset, Narrow::Bits16, value, &mut memory)
}

/// See docs/hardware/memory-stick.md#start
#[test]
fn each_reset_is_complete_immediately() {
    let mut controller = MemoryStick::default();
    for (offset, reset) in [(CONTROL, 0x8000), (STATUS, 0x0001)] {
        assert_eq!(write(&mut controller, offset, reset), Some(Ok(())));
        assert_eq!(read(&mut controller, offset), Some(Ok(0)));
    }
}

#[test]
fn the_registers_keep_the_values_of_the_start() {
    let mut controller = MemoryStick::default();
    for (offset, value) in [(CONTROL, 0x2007), (STATUS, 0x025C)] {
        assert_eq!(write(&mut controller, offset, value), Some(Ok(())));
        assert_eq!(read(&mut controller, offset), Some(Ok(value)));
    }
}

#[test]
fn a_reset_removes_the_old_value_of_its_register() {
    let mut controller = MemoryStick::default();
    for (offset, value, reset) in [(CONTROL, 0x2007, 0x8000), (STATUS, 0x025C, 0x0001)] {
        write(&mut controller, offset, value);
        write(&mut controller, offset, value | reset);
        assert_eq!(read(&mut controller, offset), Some(Ok(0)));
    }
}

/// See docs/hardware/memory-stick.md#restart
#[test]
fn a_program_can_stop_the_transfers_when_there_are_none() {
    let mut controller = MemoryStick::default();
    assert_eq!(read(&mut controller, TRANSFER), Some(Ok(0)));
    assert_eq!(read(&mut controller, RESULT), Some(Ok(READY)));
    let mut memory = Memory::new([0; 0x1000]);
    assert_eq!(controller.write(REQUEST, 0, &mut memory), Ok(()));
}

#[test]
fn a_program_cannot_start_a_transfer() {
    let mut controller = MemoryStick::default();
    let mut memory = Memory::new([0; 0x1000]);
    let fault = Fault::Unsupported {
        device: DEVICE,
        what: "the request for a transfer",
        value: 0x0001_0002,
    };
    let result = controller.write(REQUEST, 0x0001_0002, &mut memory);
    assert_eq!(result, Err(fault));
    for offset in [TRANSFER, RESULT] {
        let fault = Fault::Register {
            device: DEVICE,
            offset,
        };
        assert_eq!(write(&mut controller, offset, 1), Some(Err(fault)));
    }
}

#[test]
fn an_unknown_bit_is_a_fault() {
    let mut controller = MemoryStick::default();
    for (offset, value) in [(CONTROL, 0x4000), (STATUS, 0x1000)] {
        let fault = Fault::Unsupported {
            device: DEVICE,
            what: "the register bits",
            value,
        };
        assert_eq!(write(&mut controller, offset, value), Some(Err(fault)));
        assert_eq!(read(&mut controller, offset), Some(Ok(0)));
    }
}

#[test]
fn an_unknown_register_is_a_fault() {
    let mut controller = MemoryStick::default();
    for offset in [0x02, 0x08, 0x20, 0x32] {
        let fault = Fault::Register {
            device: DEVICE,
            offset,
        };
        assert_eq!(read(&mut controller, offset), Some(Err(fault)));
        assert_eq!(write(&mut controller, offset, 0), Some(Err(fault)));
    }
}

#[test]
fn an_access_with_a_different_width_is_a_fault() {
    let mut controller = MemoryStick::default();
    let mut memory = Memory::new([0; 0x1000]);
    assert_eq!(controller.read_narrow(CONTROL, Narrow::Bits8), None);
    assert_eq!(
        controller.write_narrow(CONTROL, Narrow::Bits8, 0, &mut memory),
        None
    );
    assert!(controller.read(CONTROL).is_err());
    assert!(controller.write(CONTROL, 0, &mut memory).is_err());
}

fn send_word(controller: &mut MemoryStick, value: u32) -> Result<(), Fault> {
    controller.write(FIFO, value, &mut Memory::new([0; 0x1000]))
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}

/// See docs/hardware/memory-stick.md#packets
#[test]
fn a_read_packet_without_a_stick_gets_no_answer() {
    let mut controller = MemoryStick::default();
    assert_eq!(write(&mut controller, PACKET, 0x4004), Some(Ok(())));
    assert_eq!(read(&mut controller, RESULT), Some(Ok(READY | NO_ANSWER)));
}

#[test]
fn a_write_packet_without_a_stick_gets_no_answer_after_its_data() {
    for (packet, words) in [(0x8001, 2), (0x8008, 2), (0x8009, 4), (0xD200, 128)] {
        let mut controller = MemoryStick::default();
        assert_eq!(write(&mut controller, PACKET, packet), Some(Ok(())));
        for word in 0..words {
            let status = read(&mut controller, RESULT);
            assert_eq!(status, Some(Ok(MOVES_DATA)), "{packet:#x}, word {word}");
            assert_eq!(send_word(&mut controller, word), Ok(()));
        }
        let status = read(&mut controller, RESULT);
        assert_eq!(status, Some(Ok(READY | NO_ANSWER)), "{packet:#x}");
    }
}

#[test]
fn a_new_packet_removes_the_error_of_the_last_one() {
    let mut controller = MemoryStick::default();
    write(&mut controller, PACKET, 0x4004);
    write(&mut controller, PACKET, 0x8004);
    assert_eq!(read(&mut controller, RESULT), Some(Ok(MOVES_DATA)));
}

#[test]
fn the_end_of_a_packet_gives_an_interrupt_until_a_program_clears_it() {
    let mut controller = MemoryStick::default();
    write(&mut controller, CONTROL, 0x2007);
    assert_eq!(controller.interrupts(), 0);
    write(&mut controller, PACKET, 0x8004);
    send_word(&mut controller, 0).unwrap();
    assert_eq!(controller.interrupts(), 0);
    send_word(&mut controller, 0).unwrap();
    assert_eq!(controller.interrupts(), LINE);
    assert_eq!(write(&mut controller, CONTROL, 0x2807), Some(Ok(())));
    assert_eq!(controller.interrupts(), 0);
    assert_eq!(read(&mut controller, CONTROL), Some(Ok(0x2007)));
}

#[test]
fn an_interrupt_waits_until_a_program_enables_it() {
    let mut controller = MemoryStick::default();
    write(&mut controller, CONTROL, 0x0007);
    write(&mut controller, PACKET, 0x4004);
    assert_eq!(controller.interrupts(), 0);
    write(&mut controller, CONTROL, 0x2007);
    assert_eq!(controller.interrupts(), LINE);
}

#[test]
fn a_reset_ends_the_packet_and_its_interrupt() {
    let mut controller = MemoryStick::default();
    write(&mut controller, PACKET, 0x4004);
    write(&mut controller, PACKET, 0x8004);
    write(&mut controller, CONTROL, 0x8000);
    write(&mut controller, CONTROL, 0x2007);
    assert_eq!(read(&mut controller, RESULT), Some(Ok(READY)));
    assert_eq!(controller.interrupts(), 0);
}

#[test]
fn an_unknown_packet_is_a_fault() {
    let mut controller = MemoryStick::default();
    for value in [0x0001, 0x5001, 0x6001, 0xA001, 0xF001] {
        let fault = unsupported("the packet code", value >> 12);
        assert_eq!(write(&mut controller, PACKET, value), Some(Err(fault)));
    }
    for value in [0x4000, 0x4401, 0x4801] {
        let fault = unsupported("the packet", value);
        assert_eq!(write(&mut controller, PACKET, value), Some(Err(fault)));
    }
    assert_eq!(read(&mut controller, RESULT), Some(Ok(READY)));
}

#[test]
fn a_packet_during_a_different_one_is_a_fault() {
    let mut controller = MemoryStick::default();
    write(&mut controller, PACKET, 0x8004);
    let fault = unsupported("a packet during the packet", 0x4004);
    assert_eq!(write(&mut controller, PACKET, 0x4004), Some(Err(fault)));
}

#[test]
fn an_access_to_the_data_without_a_packet_is_a_fault() {
    let mut controller = MemoryStick::default();
    let mut memory = Memory::new([0; 0x1000]);
    let no_space = unsupported("data without a packet", 5);
    assert_eq!(send_word(&mut controller, 5), Err(no_space));
    let no_data = Fault::Register {
        device: DEVICE,
        offset: FIFO,
    };
    assert_eq!(controller.read(FIFO), Err(no_data));
    controller
        .write_narrow(PACKET, Narrow::Bits16, 0x8004, &mut memory)
        .unwrap()
        .unwrap();
    assert_eq!(controller.read(FIFO), Err(no_data));
}
