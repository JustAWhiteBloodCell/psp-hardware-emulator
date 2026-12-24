use psp_core::{
    address::PhysAddr,
    bus::Bus,
    fault::Fault,
    gpio::Gpio,
    memory::Memory,
    syscon::{self, Syscon},
};

const CONTROL_0: u32 = 0x1E58_0000;
const CONTROL_1: u32 = 0x1E58_0004;
const DATA: u32 = 0x1E58_0008;
const STATUS: u32 = 0x1E58_000C;
const RAW_INTERRUPTS: u32 = 0x1E58_0018;
const INTERRUPT_CLEAR: u32 = 0x1E58_0020;
const PIN_OUTPUT: u32 = 0x1E24_0000;
const PIN_READ: u32 = 0x1E24_0004;
const PIN_SET: u32 = 0x1E24_0008;
const PIN_CLEAR: u32 = 0x1E24_000C;
const PIN_RISING: u32 = 0x1E24_0018;
const PIN_INTERRUPT: u32 = 0x1E24_0020;
const PIN_ACKNOWLEDGE: u32 = 0x1E24_0024;
const PIN_INPUT: u32 = 0x1E24_0040;

const REQUEST: u32 = 1 << 3;
const READY: u32 = 1 << 4;
const PORT_ON: u32 = 6;
const PORT_OFF: u32 = 4;
const RECEIVED: u32 = 1 << 2;
const OVERRUN: u32 = 1;

struct Machine(Bus);

impl Machine {
    fn new() -> Self {
        let mut bus = Bus::new(Memory::new([0; 0x1000]));
        let chip = Syscon {
            version: 0x1234_5678,
            build_time: *b"200102030405",
        };
        syscon::attach(chip, Gpio::new(0), &mut bus);
        let mut machine = Self(bus);
        machine.write(CONTROL_0, 0xCF);
        machine.write(CONTROL_1, PORT_OFF);
        machine.write(PIN_OUTPUT, REQUEST);
        machine.write(PIN_INPUT, READY);
        machine.write(PIN_RISING, READY);
        machine
    }

    fn read(&mut self, at: u32) -> u32 {
        self.0.read32(PhysAddr(at)).unwrap()
    }

    fn write(&mut self, at: u32, value: u32) {
        self.0.write32(PhysAddr(at), value).unwrap();
    }

    fn write_fault(&mut self, at: u32, value: u32) -> Fault {
        self.0.write32(PhysAddr(at), value).unwrap_err()
    }

    fn put(&mut self, bytes: &[u8]) {
        for pair in bytes.chunks(2) {
            let low = pair.get(1).copied().unwrap_or(0xFF);
            self.write(DATA, u32::from(pair[0]) << 8 | u32::from(low));
        }
    }

    fn take(&mut self) -> Vec<u8> {
        let mut bytes = Vec::new();
        while self.read(STATUS) & RECEIVED != 0 {
            let word = self.read(DATA);
            bytes.extend([(word >> 8) as u8, word as u8]);
        }
        bytes
    }

    /// Send a command with a correct checksum and get the answer.
    fn exchange(&mut self, command: &[u8]) -> Vec<u8> {
        self.put(&with_checksum(command));
        self.write(CONTROL_1, PORT_ON);
        self.write(PIN_SET, REQUEST);
        assert_eq!(self.read(PIN_INTERRUPT), READY);
        self.write(PIN_ACKNOWLEDGE, READY);
        let answer = self.take();
        self.write(CONTROL_1, PORT_OFF);
        self.write(PIN_CLEAR, REQUEST);
        answer
    }

    fn request_fault(&mut self, bytes: &[u8]) -> Fault {
        self.put(bytes);
        self.write(CONTROL_1, PORT_ON);
        self.write_fault(PIN_SET, REQUEST)
    }
}

fn with_checksum(bytes: &[u8]) -> Vec<u8> {
    let sum = bytes.iter().fold(0u8, |sum, byte| sum.wrapping_add(*byte));
    [bytes, &[!sum]].concat()
}

/// The status byte, the length, the success code, the data, the checksum and the padding.
fn answer(data: &[u8]) -> Vec<u8> {
    let mut bytes = with_checksum(&[&[0, data.len() as u8 + 3, 0x82], data].concat());
    if bytes.len() % 2 == 1 {
        bytes.push(0xFF);
    }
    bytes
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: "syscon",
        what,
        value,
    }
}

#[test]
fn syscon_gives_its_version_with_the_low_byte_first() {
    let expected = answer(&[0x78, 0x56, 0x34, 0x12]);
    assert_eq!(Machine::new().exchange(&[0x01, 2]), expected);
}

#[test]
fn syscon_gives_the_time_of_its_build_as_text() {
    let expected = answer(b"200102030405");
    assert_eq!(Machine::new().exchange(&[0x11, 2]), expected);
}

#[test]
fn no_button_is_pressed() {
    let expected = answer(&[0xFF, 0x7F, 0x0F, 0x02]);
    assert_eq!(Machine::new().exchange(&[0x07, 2]), expected);
}

#[test]
fn a_cold_start_has_no_power_state_and_no_resume() {
    let mut machine = Machine::new();
    assert_eq!(machine.exchange(&[0x46, 2]), answer(&[0; 4]));
    assert_eq!(machine.exchange(&[0x0E, 2]), answer(&[0; 2]));
}

#[test]
fn syscon_accepts_a_voltage_and_sends_no_data() {
    let mut machine = Machine::new();
    assert_eq!(machine.exchange(&[0x42, 5, 1, 0, 0x0B]), answer(&[]));
}

#[test]
fn the_ready_pin_follows_the_request_pin() {
    let mut machine = Machine::new();
    machine.put(&with_checksum(&[0x01, 2]));
    machine.write(CONTROL_1, PORT_ON);
    assert_eq!(machine.read(PIN_READ) & READY, 0);
    machine.write(PIN_SET, REQUEST);
    assert_eq!(machine.read(PIN_READ) & READY, READY);
    machine.write(PIN_CLEAR, REQUEST);
    assert_eq!(machine.read(PIN_READ) & READY, 0);
}

#[test]
fn an_unknown_command_is_a_fault() {
    let fault = Machine::new().request_fault(&with_checksum(&[0x99, 2]));
    assert_eq!(fault, unsupported("the command", 0x99));
}

#[test]
fn a_known_command_with_an_incorrect_length_is_a_fault() {
    let fault = Machine::new().request_fault(&with_checksum(&[0x01, 3, 0]));
    assert_eq!(fault, unsupported("this data length for command", 0x01));
}

#[test]
fn an_incorrect_checksum_is_a_fault() {
    let fault = Machine::new().request_fault(&[0x01, 2, 0]);
    assert_eq!(fault, unsupported("the damaged command", 0x01));
}

#[test]
fn a_request_with_no_command_is_a_fault() {
    let fault = Machine::new().request_fault(&[]);
    assert_eq!(
        fault,
        unsupported("a request with this number of bytes:", 0)
    );
}

#[test]
fn a_request_while_the_port_is_off_is_a_fault() {
    let mut machine = Machine::new();
    machine.put(&with_checksum(&[0x01, 2]));
    let fault = Fault::Unsupported {
        device: "syscon port",
        what: "a request with control value",
        value: PORT_OFF,
    };
    assert_eq!(machine.write_fault(PIN_SET, REQUEST), fault);
}

#[test]
fn the_port_status_shows_the_two_queues() {
    let mut machine = Machine::new();
    assert_eq!(machine.read(STATUS), 0b0011);
    machine.write(DATA, 0);
    assert_eq!(machine.read(STATUS), 0b0010);
    for _ in 1..8 {
        machine.write(DATA, 0);
    }
    assert_eq!(machine.read(STATUS), 0b0000);
    let fault = Fault::Unsupported {
        device: "syscon port",
        what: "data for a full queue:",
        value: 7,
    };
    assert_eq!(machine.write_fault(DATA, 7), fault);
}

#[test]
fn old_data_in_the_port_makes_an_overrun() {
    let mut machine = Machine::new();
    for _ in 0..2 {
        machine.put(&with_checksum(&[0x11, 2]));
        machine.write(CONTROL_1, PORT_ON);
        machine.write(PIN_SET, REQUEST);
        machine.write(PIN_CLEAR, REQUEST);
    }
    assert_eq!(machine.read(RAW_INTERRUPTS) & OVERRUN, OVERRUN);
    assert_eq!(machine.take().len(), 16);
    machine.write(INTERRUPT_CLEAR, 3);
    assert_eq!(machine.read(RAW_INTERRUPTS) & OVERRUN, 0);
}

#[test]
fn a_different_port_mode_is_a_fault() {
    let fault = Fault::Unsupported {
        device: "syscon port",
        what: "the control 0 value",
        value: 0xC7,
    };
    assert_eq!(Machine::new().write_fault(CONTROL_0, 0xC7), fault);
}
